use std::{collections::HashMap, time::Duration};

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use chrono::Utc;
use http_body_util::BodyExt;
use seashift::{
    agent::trace::{CaseStatusEvent, TraceHub, TraceStep},
    cases::CaseStatus,
    session::{SESSION_COOKIE, SESSION_USER_KEY, SessionUser},
    tenant::Role,
};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};
use tower::ServiceExt;
use tower_sessions::{
    SessionStore,
    cookie::time::{Duration as CookieDuration, OffsetDateTime},
    session::{Id, Record},
};
use tower_sessions_sqlx_store::PostgresStore;

#[derive(Debug, Default)]
struct SseEvent {
    event: Option<String>,
    id: Option<String>,
    data: String,
}

async fn insert_operator(pool: &PgPool, operator_id: Uuid) {
    sqlx::query("INSERT INTO operators (id, name) VALUES ($1, 'Weh Dive') ON CONFLICT DO NOTHING")
        .bind(operator_id)
        .execute(pool)
        .await
        .unwrap();
}

async fn insert_case(pool: &PgPool, operator_id: Uuid, case_id: Uuid) {
    insert_operator(pool, operator_id).await;
    sqlx::query(
        "WITH tr AS (INSERT INTO triggers (operator_id, kind)
                     VALUES ($1, 'storm_simulation') RETURNING id)
         INSERT INTO cases (id, operator_id, trigger_id) SELECT $2, $1, tr.id FROM tr",
    )
    .bind(operator_id)
    .bind(case_id)
    .execute(pool)
    .await
    .unwrap();
}

async fn session_cookie(pool: &PgPool, operator_id: Uuid, user_id: Uuid, role: Role) -> String {
    insert_operator(pool, operator_id).await;
    sqlx::query(
        "INSERT INTO users (id, operator_id, email, password_hash, role)
         VALUES ($1, $2, $3, 'tidak-dipakai', $4)",
    )
    .bind(user_id)
    .bind(operator_id)
    .bind(format!("{user_id}@weh.id"))
    .bind(role)
    .execute(pool)
    .await
    .unwrap();

    let store = PostgresStore::new(pool.clone());
    let mut record = Record {
        id: Id::default(),
        data: HashMap::from([(
            SESSION_USER_KEY.into(),
            serde_json::to_value(SessionUser {
                user_id,
                operator_id,
                role,
                session_version: 1,
            })
            .unwrap(),
        )]),
        expiry_date: OffsetDateTime::now_utc() + CookieDuration::hours(1),
    };
    store.create(&mut record).await.unwrap();
    format!("{SESSION_COOKIE}={}", record.id)
}

async fn read_sse_events(body: &mut Body, expected: usize) -> Vec<SseEvent> {
    let mut events = Vec::new();
    let mut buf = String::new();

    let fut = async {
        while events.len() < expected {
            let Some(Ok(frame)) = body.frame().await else {
                break;
            };
            let Ok(data) = frame.into_data() else {
                continue;
            };
            buf.push_str(&String::from_utf8_lossy(&data));
            while let Some(pos) = buf.find("\n\n") {
                let raw = buf[..pos].to_string();
                buf.drain(..pos + 2);
                if raw.trim().is_empty() || raw.starts_with(':') {
                    continue;
                }
                let mut ev = SseEvent::default();
                for line in raw.lines() {
                    if let Some(v) = line.strip_prefix("event:") {
                        ev.event = Some(v.trim().to_string());
                    } else if let Some(v) = line.strip_prefix("id:") {
                        ev.id = Some(v.trim().to_string());
                    } else if let Some(v) = line.strip_prefix("data:") {
                        if !ev.data.is_empty() {
                            ev.data.push('\n');
                        }
                        ev.data.push_str(v.trim_start());
                    }
                }
                if ev.event.is_some() || !ev.data.is_empty() {
                    events.push(ev);
                }
            }
        }
    };

    let _ = tokio::time::timeout(Duration::from_millis(250), fut).await;
    events
}

#[sqlx::test]
async fn sse_requires_session_cookie(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let case_id = Uuid::from_u128(100);

    let res = seashift::app(pool)
        .oneshot(
            Request::get(format!("/api/cases/{case_id}/events"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["error"]["code"], "unauthorized");
}

#[sqlx::test]
async fn sse_replays_tool_steps_without_raw_chain_of_thought(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let (op, user, case_id) = (Uuid::from_u128(1), Uuid::from_u128(11), Uuid::from_u128(200));
    insert_case(&pool, op, case_id).await;
    let cookie = session_cookie(&pool, op, user, Role::Owner).await;

    let rows = [
        (1, "user", json!({"text": "PROMPT RAHASIA INTERNAL"})),
        (
            2,
            "assistant",
            json!({"text": "<think>rantai pikir mentah</think> Mengecek kapal.", "tool_calls": []}),
        ),
        (
            3,
            "tool",
            json!({
                "tool_call_id": "call_1",
                "tool": "check_spare_vessels",
                "output": {"secret_raw": "tidak boleh terkirim"},
                "args_summary": "Trip A, 10 Jan, butuh batas >= 2,5 m",
                "result_summary": "1 Kapal kosong: KM Weh Jaya (3,0 m)",
                "reason": "<think>Analisis panjang internal model 2.5 m.\nLangkah kedua.</think>\nKapal Trip A open deck, jadi saya mencari kapal lebih besar yang kosong. Kalimat tambahan ini tidak boleh ikut."
            }),
        ),
    ];

    for (seq, role, content) in rows {
        sqlx::query(
            "INSERT INTO agent_messages (operator_id, case_id, seq, role, content) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(op)
        .bind(case_id)
        .bind(seq)
        .bind(role)
        .bind(content)
        .execute(&pool)
        .await
        .unwrap();
    }

    let res = seashift::app(pool)
        .oneshot(
            Request::get(format!("/api/cases/{case_id}/events"))
                .header(header::COOKIE, cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    assert!(
        res.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/event-stream")
    );

    let mut body = res.into_body();
    let events = read_sse_events(&mut body, 1).await;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event.as_deref(), Some("step"));
    assert_eq!(events[0].id.as_deref(), Some("3"));

    let data: Value = serde_json::from_str(&events[0].data).unwrap();
    assert_eq!(data["case_id"], case_id.to_string());
    assert_eq!(data["seq"], 3);
    assert_eq!(data["tool"], "check_spare_vessels");
    assert_eq!(data["args_summary"], "Trip A, 10 Jan, butuh batas >= 2,5 m");
    assert_eq!(data["result_summary"], "1 Kapal kosong: KM Weh Jaya (3,0 m)");
    assert_eq!(
        data["reason"],
        "Kapal Trip A open deck, jadi saya mencari kapal lebih besar yang kosong."
    );
    assert!(data["at"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(data.get("output").is_none());
    assert!(data.get("tool_call_id").is_none());
    assert!(!events[0].data.contains("secret_raw"));
    assert!(!events[0].data.contains("<think>"));
    assert!(!events[0].data.contains("PROMPT RAHASIA"));
}

async fn insert_tool_step(
    pool: &PgPool,
    operator_id: Uuid,
    case_id: Uuid,
    seq: i32,
    tool: &str,
    reason: &str,
) {
    sqlx::query(
        "INSERT INTO agent_messages (operator_id, case_id, seq, role, content) VALUES ($1, $2, $3, 'tool', $4)",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(seq)
    .bind(json!({
        "tool_call_id": format!("c{seq}"),
        "tool": tool,
        "output": {"ok": true},
        "args_summary": format!("args {seq}"),
        "result_summary": format!("hasil {seq}"),
        "reason": reason,
    }))
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test]
async fn sse_replays_only_steps_after_last_event_id(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let (op, user, case_id) = (Uuid::from_u128(1), Uuid::from_u128(11), Uuid::from_u128(201));
    insert_case(&pool, op, case_id).await;
    let cookie = session_cookie(&pool, op, user, Role::AdminOps).await;

    insert_tool_step(&pool, op, case_id, 2, "find_affected_trips", "Langkah 2.").await;
    insert_tool_step(&pool, op, case_id, 5, "find_weather_window", "Langkah 5.").await;
    insert_tool_step(&pool, op, case_id, 7, "check_spare_vessels", "Langkah 7.").await;

    let res = seashift::app(pool)
        .oneshot(
            Request::get(format!("/api/cases/{case_id}/events"))
                .header(header::COOKIE, cookie)
                .header("Last-Event-ID", "5")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    let mut body = res.into_body();
    let events = read_sse_events(&mut body, 2).await;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].id.as_deref(), Some("7"));
    let data: Value = serde_json::from_str(&events[0].data).unwrap();
    assert_eq!(data["tool"], "check_spare_vessels");
}

#[sqlx::test]
async fn sse_returns_404_for_unknown_or_foreign_case(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let (op_a, op_b, user_b) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(22));
    let (case_a, unknown) = (Uuid::from_u128(202), Uuid::from_u128(999));
    insert_case(&pool, op_a, case_a).await;
    let cookie_b = session_cookie(&pool, op_b, user_b, Role::Owner).await;

    // Jawaban harus sama, supaya orang luar tidak tahu Kasus mana yang benar-benar ada.
    for case_id in [case_a, unknown] {
        let req = Request::get(format!("/api/cases/{case_id}/events"))
            .header(header::COOKIE, &cookie_b)
            .body(Body::empty())
            .unwrap();
        let res = seashift::app(pool.clone()).oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    }
}

#[sqlx::test]
async fn sse_streams_live_steps_and_status_with_dedup_and_isolation(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let (op_a, op_b, user_a, case_id) = (
        Uuid::from_u128(1),
        Uuid::from_u128(2),
        Uuid::from_u128(11),
        Uuid::from_u128(203),
    );
    insert_case(&pool, op_a, case_id).await;
    insert_tool_step(&pool, op_a, case_id, 2, "find_affected_trips", "Replay langkah 2.").await;

    let cookie_a = session_cookie(&pool, op_a, user_a, Role::Owner).await;
    let hub = TraceHub::new();
    let app = seashift::app_with_hub(pool, hub.clone());

    let res = app
        .oneshot(
            Request::get(format!("/api/cases/{case_id}/events"))
                .header(header::COOKIE, cookie_a)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    let mut body = res.into_body();

    // First receive the replayed step seq=2 so we know the live subscription is active.
    let replayed = read_sse_events(&mut body, 1).await;
    assert_eq!(replayed.len(), 1);
    assert_eq!(replayed[0].id.as_deref(), Some("2"));

    // Duplicate seq=2 must be skipped.
    hub.publish_step(
        op_a,
        TraceStep {
            case_id,
            seq: 2,
            tool: "find_affected_trips".into(),
            args_summary: "duplikat".into(),
            result_summary: "duplikat".into(),
            reason: "Duplikat.".into(),
            at: Utc::now(),
        },
    );

    // Other operator's event on the same case_id must not leak.
    hub.publish_step(
        op_b,
        TraceStep {
            case_id,
            seq: 3,
            tool: "simulate_cash".into(),
            args_summary: "op b".into(),
            result_summary: "op b".into(),
            reason: "Milik Operator B.".into(),
            at: Utc::now(),
        },
    );

    // Live step seq=4 for op_a (with raw <think> that must be stripped).
    hub.publish_step(
        op_a,
        TraceStep {
            case_id,
            seq: 4,
            tool: "simulate_cash".into(),
            args_summary: "Trip A tunda 12 Jan".into(),
            result_summary: "semua ikut: tertahan Rp12 jt".into(),
            reason: "<think>hitung internal</think> Menghitung dampak kas opsi tunda. Kalimat kedua.".into(),
            at: Utc::now(),
        },
    );

    // Live status events: draft (no reason) and needs_manual_handling (with reason).
    hub.publish_status(
        op_a,
        CaseStatusEvent {
            case_id,
            status: CaseStatus::Draft,
            reason: None,
        },
    );
    hub.publish_status(
        op_a,
        CaseStatusEvent {
            case_id,
            status: CaseStatus::NeedsManualHandling,
            reason: Some("melewati batas 15 langkah".into()),
        },
    );

    let live = read_sse_events(&mut body, 3).await;
    assert_eq!(live.len(), 3);

    assert_eq!(live[0].event.as_deref(), Some("step"));
    assert_eq!(live[0].id.as_deref(), Some("4"));
    let step4: Value = serde_json::from_str(&live[0].data).unwrap();
    assert_eq!(step4["seq"], 4);
    assert_eq!(step4["tool"], "simulate_cash");
    assert_eq!(step4["reason"], "Menghitung dampak kas opsi tunda.");

    assert_eq!(live[1].event.as_deref(), Some("status"));
    assert_eq!(live[1].id, None);
    let draft: Value = serde_json::from_str(&live[1].data).unwrap();
    assert_eq!(draft["case_id"], case_id.to_string());
    assert_eq!(draft["status"], "draft");
    assert!(draft.get("reason").is_none());

    assert_eq!(live[2].event.as_deref(), Some("status"));
    let manual: Value = serde_json::from_str(&live[2].data).unwrap();
    assert_eq!(manual["status"], "needs_manual_handling");
    assert_eq!(manual["reason"], "melewati batas 15 langkah");
}

#[sqlx::test]
async fn sse_returns_json_error_for_invalid_case_id(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let cookie = session_cookie(&pool, Uuid::from_u128(1), Uuid::from_u128(11), Role::Owner).await;

    let res = seashift::app(pool)
        .oneshot(
            Request::get("/api/cases/bukan-uuid/events")
                .header(header::COOKIE, cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["error"]["code"], "invalid_case_id");
}
