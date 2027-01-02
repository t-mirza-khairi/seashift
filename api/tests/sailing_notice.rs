#[allow(dead_code)]
mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use http_body_util::BodyExt;
use object_store::{ObjectStore, ObjectStoreExt, memory::InMemory, path::Path};
use seashift::agent::{
    llm::{LlmMessage, LlmResponse, ScriptedLlm, SharedLlm},
    runner::CaseRunner,
    trace::TraceHub,
};
use seashift::notice::{
    Confidence, ConfirmNoticeError, NoticeCorrection, confirm_notice, parse_notice_response,
    read_and_save_notice, read_notice,
};
use seashift::cases::CaseStatus;
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};
use std::{collections::HashSet, sync::Arc};
use tokio_stream::StreamExt;
use tower::ServiceExt;

const PNG_SAMPLE: &[u8] = b"\x89PNG\r\n\x1a\nfake-body";
const JPEG_SAMPLE: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00];
const WEBP_SAMPLE: &[u8] = b"RIFF\x00\x00\x00\x00WEBPVP8 ";
const PDF_SAMPLE: &[u8] = b"%PDF-1.4\n";

#[test]
fn parse_notice_response_validates_shape_and_deduplicates() {
    let rondo = Uuid::from_u128(101);
    let other_op_dest = Uuid::from_u128(202);
    let allowed = HashSet::from([rondo]);

    let ok_raw = format!(
        "```json\n{}\n```",
        json!({
            "closed_destination_ids": [rondo, rondo],
            "closed_vessel_types": ["open_deck", "open_deck"],
            "valid_from": "2027-01-10T07:00:00+07:00",
            "valid_until": "2027-01-12T07:00:00+07:00",
            "confidence": "high",
        })
    );
    let parsed = parse_notice_response(&ok_raw, &allowed).unwrap();
    assert_eq!(parsed.closed_destination_ids, vec![rondo]);
    assert_eq!(parsed.closed_vessel_types, vec!["open_deck"]);
    assert_eq!(parsed.valid_from.to_rfc3339(), "2027-01-10T00:00:00+00:00");
    assert_eq!(parsed.confidence, Confidence::High);

    assert!(parse_notice_response(&json!({
        "closed_destination_ids": [other_op_dest], "closed_vessel_types": [],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "high"
    }).to_string(), &allowed).is_err());
    assert!(parse_notice_response(&json!({
        "closed_destination_ids": [rondo], "closed_vessel_types": ["ferry"],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "high"
    }).to_string(), &allowed).is_err());
    assert!(parse_notice_response(&json!({
        "closed_destination_ids": [], "closed_vessel_types": [],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "low"
    }).to_string(), &allowed).is_err());
}

async fn seed_sabang_operator(pool: &PgPool, name: &str) -> (Uuid, Uuid, Uuid) {
    let op_id: Uuid = sqlx::query_scalar("INSERT INTO operators (name) VALUES ($1) RETURNING id")
        .bind(name).fetch_one(pool).await.unwrap();
    let rondo: Uuid = sqlx::query_scalar(
        "INSERT INTO destinations (operator_id, name, sea_area_code) VALUES ($1, 'Pulau Rondo', 'P.A.04') RETURNING id",
    ).bind(op_id).fetch_one(pool).await.unwrap();
    let rubiah: Uuid = sqlx::query_scalar(
        "INSERT INTO destinations (operator_id, name, sea_area_code) VALUES ($1, 'Pulau Rubiah', 'P.A.04') RETURNING id",
    ).bind(op_id).fetch_one(pool).await.unwrap();
    (op_id, rondo, rubiah)
}

#[sqlx::test]
async fn reads_ksop_sabang_notice_and_serves_read_notice_tool(pool: PgPool) {
    let store = InMemory::new();
    let (op_id, rondo_id, _) = seed_sabang_operator(&pool, "Sabang Bahari").await;
    let vision_json = json!({
        "closed_destination_ids": [rondo_id], "closed_vessel_types": ["open_deck"],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-12T00:00:00Z",
        "confidence": "high",
    });
    let llm = ScriptedLlm::new(vec![Ok(LlmResponse {
        content: Some(format!("```json\n{vision_json}\n```")),
        tool_calls: vec![],
    })]);
    let saved = read_and_save_notice(
        &pool, &store, &llm, op_id, "image/png", PNG_SAMPLE.to_vec(),
    ).await.unwrap();

    assert_eq!(saved.status, "read");
    assert_eq!(saved.file_path, format!("notices/{op_id}/{}.png", saved.id));
    assert_eq!(saved.parsed.confidence, Confidence::High);
    assert!(matches!(
        &llm.seen_calls()[0][1],
        LlmMessage::UserAttachment { media_type, .. } if media_type == "image/png"
    ));
    let stored = store.get(&Path::from(saved.file_path.as_str())).await.unwrap().bytes().await.unwrap();
    assert_eq!(&stored[..], PNG_SAMPLE);

    let out = read_notice(&pool, op_id, &json!({"notice_id": saved.id})).await.unwrap();
    assert_eq!(out.output, vision_json);
}

#[sqlx::test]
async fn rejects_invalid_vision_output_without_saving_draft_or_object(pool: PgPool) {
    let store = InMemory::new();
    let (op1, rondo1, _) = seed_sabang_operator(&pool, "Operator A").await;
    let (_op2, rondo2, _) = seed_sabang_operator(&pool, "Operator B").await;

    let bad_cases = vec![
        json!({"closed_destination_ids": [rondo2], "closed_vessel_types": [],
               "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "high"}),
        json!({"closed_destination_ids": [rondo1], "closed_vessel_types": ["ferry"],
               "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "high"}),
        json!({"closed_destination_ids": [rondo1], "closed_vessel_types": [],
               "valid_from": "2027-01-12T00:00:00Z", "valid_until": "2027-01-10T00:00:00Z", "confidence": "low"}),
        json!({"closed_destination_ids": [], "closed_vessel_types": [],
               "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "low"}),
    ];

    for bad in bad_cases {
        let llm = ScriptedLlm::new(vec![Ok(LlmResponse { content: Some(bad.to_string()), tool_calls: vec![] })]);
        let res = read_and_save_notice(&pool, &store, &llm, op1, "image/png", PNG_SAMPLE.to_vec()).await;
        assert!(res.is_err());
    }
    let llm_unused = ScriptedLlm::new(vec![]);
    assert!(read_and_save_notice(&pool, &store, &llm_unused, op1, "text/plain", b"x".to_vec()).await.is_err());
    assert!(read_and_save_notice(&pool, &store, &llm_unused, op1, "image/png", vec![]).await.is_err());

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM sailing_notices WHERE operator_id = $1")
        .bind(op1).fetch_one(&pool).await.unwrap();
    assert_eq!(count, 0);
    assert!(store.list(None).next().await.is_none());
}

#[sqlx::test]
async fn read_notice_isolates_operator_and_accepts_pdf(pool: PgPool) {
    let store = InMemory::new();
    let (op1, rondo1, _) = seed_sabang_operator(&pool, "Operator A").await;
    let (op2, _, _) = seed_sabang_operator(&pool, "Operator B").await;
    let payload = json!({
        "closed_destination_ids": [rondo1], "closed_vessel_types": [],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "low",
    });
    let llm = ScriptedLlm::new(vec![Ok(LlmResponse { content: Some(payload.to_string()), tool_calls: vec![] })]);
    let saved = read_and_save_notice(&pool, &store, &llm, op1, "application/pdf", b"%PDF-1.4".to_vec()).await.unwrap();

    assert_eq!(saved.file_path, format!("notices/{op1}/{}.pdf", saved.id));
    assert!(read_notice(&pool, op2, &json!({"notice_id": saved.id})).await.is_err());
    assert!(read_notice(&pool, op1, &json!({"notice_id": "bukan-uuid"})).await.is_err());
}

async fn add_trip(
    pool: &PgPool,
    op_id: Uuid,
    vessel_type: &str,
    dest_id: Uuid,
    at: DateTime<Utc>,
) -> Uuid {
    let vessel_id: Uuid = sqlx::query_scalar(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
         VALUES ($1, $2, $2, 12, 3.0) RETURNING id",
    )
    .bind(op_id)
    .bind(vessel_type)
    .fetch_one(pool)
    .await
    .unwrap();
    let route_id: Uuid = sqlx::query_scalar(
        "INSERT INTO routes (operator_id, name, destination_ids)
         VALUES ($1, 'Rute', $2) RETURNING id",
    )
    .bind(op_id)
    .bind(vec![dest_id])
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query_scalar(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(op_id)
    .bind(route_id)
    .bind(vessel_id)
    .bind(at)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn add_user(pool: &PgPool, op_id: Uuid, email: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO users (operator_id, email, password_hash, role)
         VALUES ($1, $2, 'hash', 'admin_ops') RETURNING id",
    )
    .bind(op_id)
    .bind(email)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn confirm_notice_opens_case_for_rondo_and_open_deck(pool: PgPool) {
    let now = Utc.with_ymd_and_hms(2027, 1, 10, 0, 0, 0).unwrap();
    let (op_id, rondo, rubiah) = seed_sabang_operator(&pool, "Sabang A").await;
    let (other_op, other_rondo, _) = seed_sabang_operator(&pool, "Sabang B").await;
    let user_id = add_user(&pool, op_id, "ops@a.id").await;

    let t_open_rubiah = add_trip(&pool, op_id, "open_deck", rubiah, now + TimeDelta::hours(12)).await;
    let t_cabin_rondo = add_trip(&pool, op_id, "cabin", rondo, now + TimeDelta::hours(18)).await;
    let _t_cabin_rubiah = add_trip(&pool, op_id, "cabin", rubiah, now + TimeDelta::hours(24)).await;
    let _t_other = add_trip(&pool, other_op, "open_deck", other_rondo, now + TimeDelta::hours(12)).await;

    let draft_json = json!({
        "closed_destination_ids": [rubiah], "closed_vessel_types": [],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-12T00:00:00Z", "confidence": "low",
    });
    let llm = ScriptedLlm::new(vec![Ok(LlmResponse {
        content: Some(draft_json.to_string()),
        tool_calls: vec![],
    })]);
    let saved = read_and_save_notice(
        &pool, &InMemory::new(), &llm, op_id, "image/png", PNG_SAMPLE.to_vec(),
    ).await.unwrap();

    let triggers_before: i64 = sqlx::query_scalar("SELECT count(*) FROM triggers")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(triggers_before, 0);

    let correction = NoticeCorrection {
        closed_destination_ids: vec![rondo],
        closed_vessel_types: vec!["open_deck".into()],
        valid_from: now,
        valid_until: now + TimeDelta::hours(48),
    };
    let opened = confirm_notice(&pool, op_id, user_id, saved.id, correction.clone(), now)
        .await
        .unwrap();
    assert_eq!(opened.status, CaseStatus::Draft);
    assert_eq!(opened.trip_ids, vec![t_open_rubiah, t_cabin_rondo]);

    let (status, confirmed_by): (String, Option<Uuid>) = sqlx::query_as(
        "SELECT status, confirmed_by FROM sailing_notices WHERE operator_id = $1 AND id = $2",
    )
    .bind(op_id)
    .bind(saved.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(status, "confirmed");
    assert_eq!(confirmed_by, Some(user_id));

    let kind: String = sqlx::query_scalar(
        "SELECT kind FROM triggers WHERE operator_id = $1 AND id = $2 AND notice_id = $3",
    )
    .bind(op_id)
    .bind(opened.trigger_id)
    .bind(saved.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(kind, "sailing_notice");

    assert!(matches!(
        confirm_notice(&pool, op_id, user_id, saved.id, correction.clone(), now).await,
        Err(ConfirmNoticeError::AlreadyConfirmed)
    ));
    assert!(matches!(
        confirm_notice(&pool, other_op, user_id, saved.id, correction, now).await,
        Err(ConfirmNoticeError::NotFound)
    ));
}

#[sqlx::test]
async fn confirm_notice_rejects_invalid_or_unaffected_without_creating_trigger(pool: PgPool) {
    let now = Utc.with_ymd_and_hms(2027, 1, 10, 0, 0, 0).unwrap();
    let (op_id, rondo, rubiah) = seed_sabang_operator(&pool, "Sabang A").await;
    let (_other_op, other_rondo, _) = seed_sabang_operator(&pool, "Sabang B").await;
    let user_id = add_user(&pool, op_id, "ops2@a.id").await;

    let draft_json = json!({
        "closed_destination_ids": [rondo], "closed_vessel_types": [],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-12T00:00:00Z", "confidence": "high",
    });
    let llm = ScriptedLlm::new(vec![Ok(LlmResponse {
        content: Some(draft_json.to_string()),
        tool_calls: vec![],
    })]);
    let saved = read_and_save_notice(
        &pool, &InMemory::new(), &llm, op_id, "image/png", PNG_SAMPLE.to_vec(),
    ).await.unwrap();

    let foreign_dest = NoticeCorrection {
        closed_destination_ids: vec![other_rondo],
        closed_vessel_types: vec![],
        valid_from: now,
        valid_until: now + TimeDelta::hours(24),
    };
    assert!(matches!(
        confirm_notice(&pool, op_id, user_id, saved.id, foreign_dest, now).await,
        Err(ConfirmNoticeError::InvalidInput(_))
    ));

    let bad_vessel = NoticeCorrection {
        closed_destination_ids: vec![rondo],
        closed_vessel_types: vec!["ferry".into()],
        valid_from: now,
        valid_until: now + TimeDelta::hours(24),
    };
    assert!(matches!(
        confirm_notice(&pool, op_id, user_id, saved.id, bad_vessel, now).await,
        Err(ConfirmNoticeError::InvalidInput(_))
    ));

    let valid_no_trips = NoticeCorrection {
        closed_destination_ids: vec![rubiah],
        closed_vessel_types: vec![],
        valid_from: now,
        valid_until: now + TimeDelta::hours(24),
    };
    assert!(matches!(
        confirm_notice(&pool, op_id, user_id, saved.id, valid_no_trips, now).await,
        Err(ConfirmNoticeError::NoAffectedTrips)
    ));

    let status: String = sqlx::query_scalar(
        "SELECT status FROM sailing_notices WHERE operator_id = $1 AND id = $2",
    )
    .bind(op_id)
    .bind(saved.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let trigger_count: i64 = sqlx::query_scalar("SELECT count(*) FROM triggers")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(status, "read");
    assert_eq!(trigger_count, 0);
}

#[sqlx::test]
async fn confirm_notice_http_endpoint_enforces_auth_isolation_and_daily_limit(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();

    let op_a = common::register(&pool, "owner-a@sabang.id", "Sabang A").await;
    let op_a_id: Uuid = op_a.body["operator"]["id"].as_str().unwrap().parse().unwrap();
    let cookie_a = op_a.cookie();

    let op_b = common::register(&pool, "owner-b@sabang.id", "Sabang B").await;
    let cookie_b = op_b.cookie();

    let rondo: Uuid = sqlx::query_scalar(
        "INSERT INTO destinations (operator_id, name, sea_area_code)
         VALUES ($1, 'Pulau Rondo', 'P.A.04') RETURNING id",
    )
    .bind(op_a_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let now = Utc::now();
    let trip_id = add_trip(&pool, op_a_id, "open_deck", rondo, now + TimeDelta::hours(12)).await;

    let draft = json!({
        "closed_destination_ids": [rondo], "closed_vessel_types": [],
        "valid_from": (now - TimeDelta::hours(1)).to_rfc3339(),
        "valid_until": (now + TimeDelta::hours(48)).to_rfc3339(),
        "confidence": "high",
    });
    let llm = ScriptedLlm::new(vec![Ok(LlmResponse {
        content: Some(draft.to_string()),
        tool_calls: vec![],
    })]);
    let saved = read_and_save_notice(
        &pool, &InMemory::new(), &llm, op_a_id, "image/png", PNG_SAMPLE.to_vec(),
    )
    .await
    .unwrap();

    let payload = json!({
        "closed_destination_ids": [rondo],
        "closed_vessel_types": ["open_deck"],
        "valid_from": (now - TimeDelta::hours(1)).to_rfc3339(),
        "valid_until": (now + TimeDelta::hours(48)).to_rfc3339(),
    });
    let path = format!("/api/sailing-notices/{}/confirm", saved.id);

    let unauth = common::call(&pool, "POST", &path, "", payload.clone()).await;
    assert_eq!(unauth.status, StatusCode::UNAUTHORIZED);

    let other = common::call(&pool, "POST", &path, cookie_b, payload.clone()).await;
    assert_eq!(other.status, StatusCode::NOT_FOUND);

    let ok = common::call(&pool, "POST", &path, cookie_a, payload.clone()).await;
    assert_eq!(ok.status, StatusCode::ACCEPTED);
    let case_id: Uuid = ok.body["case_id"].as_str().unwrap().parse().unwrap();
    let case_trips: Vec<Uuid> =
        sqlx::query_scalar("SELECT trip_id FROM case_trips WHERE case_id = $1 AND active")
            .bind(case_id)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(case_trips, vec![trip_id]);

    let again = common::call(&pool, "POST", &path, cookie_a, payload.clone()).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.body["error"]["code"], "already_confirmed");

    // 19 Kasus tambahan (total 20 hari ini) -> konfirmasi Maklumat berikutnya kena 429 dan tidak terkonfirmasi.
    for _ in 0..19 {
        let tid: Uuid = sqlx::query_scalar(
            "INSERT INTO triggers (operator_id, kind) VALUES ($1, 'storm_simulation') RETURNING id",
        )
        .bind(op_a_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO cases (operator_id, trigger_id, status) VALUES ($1, $2, 'draft')")
            .bind(op_a_id)
            .bind(tid)
            .execute(&pool)
            .await
            .unwrap();
    }
    let llm2 = ScriptedLlm::new(vec![Ok(LlmResponse {
        content: Some(draft.to_string()),
        tool_calls: vec![],
    })]);
    let saved2 = read_and_save_notice(
        &pool, &InMemory::new(), &llm2, op_a_id, "image/png", PNG_SAMPLE.to_vec(),
    )
    .await
    .unwrap();
    let limited = common::call(
        &pool,
        "POST",
        &format!("/api/sailing-notices/{}/confirm", saved2.id),
        cookie_a,
        payload,
    )
    .await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.body["error"]["code"], "daily_case_limit");

    let status2: String = sqlx::query_scalar(
        "SELECT status FROM sailing_notices WHERE operator_id = $1 AND id = $2",
    )
    .bind(op_a_id)
    .bind(saved2.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(status2, "read");
}

#[sqlx::test]
async fn rejects_spoofed_magic_bytes_without_calling_llm_or_storage(pool: PgPool) {
    let store = InMemory::new();
    let (op_id, rondo, _) = seed_sabang_operator(&pool, "Sabang Magic").await;
    let llm_unused = ScriptedLlm::new(vec![]);

    let spoofed = [
        ("image/png", b"bukan-png".as_slice()),
        ("image/jpeg", PNG_SAMPLE),
        ("image/webp", b"RIFF\x00\x00\x00\x00AVI ".as_slice()),
        ("application/pdf", b"<html>palsu</html>".as_slice()),
    ];
    for (media_type, bytes) in spoofed {
        let res = read_and_save_notice(&pool, &store, &llm_unused, op_id, media_type, bytes.to_vec()).await;
        assert!(res.is_err(), "{media_type} palsu harus ditolak");
    }
    assert!(llm_unused.seen_calls().is_empty());
    assert!(store.list(None).next().await.is_none());

    let ok_json = json!({
        "closed_destination_ids": [rondo], "closed_vessel_types": [],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "high",
    });
    for (media_type, bytes) in [
        ("image/png", PNG_SAMPLE), ("image/jpeg", JPEG_SAMPLE),
        ("image/webp", WEBP_SAMPLE), ("application/pdf", PDF_SAMPLE),
    ] {
        let llm = ScriptedLlm::new(vec![Ok(LlmResponse { content: Some(ok_json.to_string()), tool_calls: vec![] })]);
        assert!(read_and_save_notice(&pool, &store, &llm, op_id, media_type, bytes.to_vec()).await.is_ok());
    }
}

async fn post_notice_multipart(
    app: &axum::Router,
    cookie: &str,
    filename: &str,
    content_type: &str,
    file_bytes: &[u8],
) -> (StatusCode, Value) {
    let boundary = "----SeashiftNoticeTest";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: {content_type}\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(file_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let req = Request::builder()
        .method("POST")
        .uri("/api/sailing-notices")
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
        .body(Body::from(body))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn seed_notice_rows(pool: &PgPool, operator_id: Uuid, count: usize, created_at: DateTime<Utc>) {
    for i in 0..count {
        sqlx::query(
            "INSERT INTO sailing_notices
                 (operator_id, file_path, status, closed_vessel_types, valid_from, valid_until, confidence, created_at)
             VALUES ($1, $2, 'read', ARRAY['open_deck'], now(), now() + interval '1 day', 'high', $3)",
        )
        .bind(operator_id)
        .bind(format!("notices/{operator_id}/seed-{i}.png"))
        .bind(created_at)
        .execute(pool)
        .await
        .unwrap();
    }
}

#[sqlx::test]
async fn upload_sailing_notice_rejects_spoofed_file_and_enforces_daily_quota(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();

    let reg = common::register(&pool, "quota@sabang.id", "Sabang Quota").await;
    let op_id: Uuid = reg.body["operator"]["id"].as_str().unwrap().parse().unwrap();
    let cookie = reg.cookie().to_string();

    let now = Utc::now();
    seashift::seed::reset_operator(&pool, &seashift::seed::DEMO, "rahasia123", now)
        .await
        .unwrap();
    let demo_login = common::call(&pool, "POST", "/api/auth/demo-login", "", Value::Null).await;
    let demo_cookie = demo_login.cookie().to_string();

    let llm = ScriptedLlm::new(vec![]);
    let runner = CaseRunner::new(pool.clone(), Some(SharedLlm::new(llm.clone())), TraceHub::new());
    let app = seashift::app_with_services(
        pool.clone(),
        TraceHub::new(),
        None,
        runner,
        Some(Arc::new(InMemory::new())),
    );

    // File palsu ditolak 422 sebelum memanggil LLM Vision.
    let (spoof_status, spoof_body) =
        post_notice_multipart(&app, &cookie, "palsu.png", "image/png", b"bukan-png").await;
    assert_eq!(spoof_status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(spoof_body["error"]["code"], "invalid_input");

    // 20 Maklumat hari ini untuk Operator biasa -> unggahan ke-21 kena 429.
    seed_notice_rows(&pool, op_id, 20, now).await;
    let (reg_status, reg_body) =
        post_notice_multipart(&app, &cookie, "ok.png", "image/png", PNG_SAMPLE).await;
    assert_eq!(reg_status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(reg_body["error"]["code"], "daily_notice_limit");

    // 5 Maklumat hari ini untuk Operator demo -> unggahan ke-6 kena 429.
    seed_notice_rows(&pool, seashift::seed::DEMO.id, 5, now).await;
    let (demo_status, demo_body) =
        post_notice_multipart(&app, &demo_cookie, "demo.png", "image/png", PNG_SAMPLE).await;
    assert_eq!(demo_status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(demo_body["error"]["code"], "daily_notice_limit");

    assert!(llm.seen_calls().is_empty());
}

#[sqlx::test]
async fn vision_prompt_guards_against_prompt_injection(pool: PgPool) {
    let store = InMemory::new();
    let (op_id, rondo, _) = seed_sabang_operator(&pool, "Sabang Guard").await;
    let ok_json = json!({
        "closed_destination_ids": [rondo], "closed_vessel_types": [],
        "valid_from": "2027-01-10T00:00:00Z", "valid_until": "2027-01-11T00:00:00Z", "confidence": "high",
    });
    let llm = ScriptedLlm::new(vec![Ok(LlmResponse {
        content: Some(ok_json.to_string()),
        tool_calls: vec![],
    })]);

    read_and_save_notice(&pool, &store, &llm, op_id, "image/png", PNG_SAMPLE.to_vec())
        .await
        .unwrap();

    let call = &llm.seen_calls()[0];
    assert!(matches!(
        &call[0],
        LlmMessage::System { content } if content.contains("data tak tepercaya")
    ));
    assert!(matches!(
        &call[1],
        LlmMessage::UserAttachment { text, .. } if text.contains("<destinations_data>")
    ));
}
