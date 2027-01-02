#[allow(dead_code)]
mod common;

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use chrono::{TimeDelta, Utc};
use http_body_util::BodyExt;
use object_store::{ObjectStore, memory::InMemory};
use seashift::{
    agent::{
        llm::{LlmClient, LlmMessage, LlmResponse, ScriptedLlm, SharedLlm, ToolCall},
        runner::CaseRunner,
        trace::{TraceEvent, TraceHub},
    },
    cases::CaseStatus,
    triggers::poll_once,
    weather::FixtureSource,
};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};
use tower::ServiceExt;

async fn call_app(app: &Router, method: &str, path: &str, cookie: &str, body: Value) -> common::Reply {
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    send_app(app, req).await
}

async fn send_app(app: &Router, req: Request<Body>) -> common::Reply {
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let set_cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().to_string());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    common::Reply {
        status,
        set_cookie,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}

struct SeededOp {
    operator_id: Uuid,
    cookie: String,
    dest_id: Uuid,
    trip_id: Uuid,
}

async fn seed_operator_with_trip(
    pool: &PgPool,
    app: &Router,
    email: &str,
    name: &str,
) -> SeededOp {
    seed_operator_with_vessel_wave(pool, app, email, name, 1.5).await
}

async fn seed_operator_with_vessel_wave(
    pool: &PgPool,
    app: &Router,
    email: &str,
    name: &str,
    max_wave_m: f64,
) -> SeededOp {
    let reg = call_app(
        app,
        "POST",
        "/api/auth/register",
        "",
        json!({"email": email, "password": "rahasia123", "operator_name": name}),
    )
    .await;
    assert_eq!(reg.status, StatusCode::CREATED);
    let cookie = reg.cookie().to_string();
    let operator_id: Uuid = reg.body["operator"]["id"].as_str().unwrap().parse().unwrap();

    let vessel = call_app(
        app,
        "POST",
        "/api/vessels",
        &cookie,
        json!({"name": "KM Weh", "vessel_type": "open_deck", "capacity": 12, "max_wave_m": max_wave_m}),
    )
    .await;
    assert_eq!(vessel.status, StatusCode::CREATED);
    let vessel_id = vessel.body["id"].as_str().unwrap().to_string();

    let dest = call_app(
        app,
        "POST",
        "/api/destinations",
        &cookie,
        json!({"name": "Pulau Rubiah", "sea_area_code": "P.A.04"}),
    )
    .await;
    assert_eq!(dest.status, StatusCode::CREATED);
    let dest_id: Uuid = dest.body["id"].as_str().unwrap().parse().unwrap();

    let route = call_app(
        app,
        "POST",
        "/api/routes",
        &cookie,
        json!({"name": "Rubiah", "destination_ids": [dest_id], "extra_cost": 0}),
    )
    .await;
    assert_eq!(route.status, StatusCode::CREATED);
    let route_id = route.body["id"].as_str().unwrap().to_string();

    let departure = (Utc::now() + TimeDelta::hours(12)).to_rfc3339();
    let trip = call_app(
        app,
        "POST",
        "/api/trips",
        &cookie,
        json!({"route_id": route_id, "vessel_id": vessel_id, "departure_at": departure}),
    )
    .await;
    assert_eq!(trip.status, StatusCode::CREATED);
    let trip_id: Uuid = trip.body["id"].as_str().unwrap().parse().unwrap();

    let participant = call_app(
        app,
        "POST",
        &format!("/api/trips/{trip_id}/participants"),
        &cookie,
        json!({"name": "Budi", "whatsapp": "6281234567890", "amount_paid": 500000}),
    )
    .await;
    assert_eq!(participant.status, StatusCode::CREATED);
    let _ = pool;

    SeededOp {
        operator_id,
        cookie,
        dest_id,
        trip_id,
    }
}

fn tool_reply(reason: &str, id: &str, name: &str, arguments: Value) -> Result<LlmResponse, String> {
    Ok(LlmResponse {
        content: Some(reason.into()),
        tool_calls: vec![ToolCall {
            id: id.into(),
            name: name.into(),
            arguments,
        }],
    })
}

fn done_reply(text: &str) -> Result<LlmResponse, String> {
    Ok(LlmResponse {
        content: Some(text.into()),
        tool_calls: Vec::new(),
    })
}

fn cancel_draft_responses(trip_id: Uuid, summary: &str, prefix: &str) -> Vec<Result<LlmResponse, String>> {
    vec![
        tool_reply(
            "Memeriksa Trip yang terdampak.",
            &format!("{prefix}-1"),
            "find_affected_trips",
            json!({"horizon_hours": 72}),
        ),
        tool_reply(
            "Menghitung Simulasi Kas pembatalan.",
            &format!("{prefix}-2"),
            "simulate_cash",
            json!({"trip_id": trip_id, "option": {"kind": "cancel"}}),
        ),
        tool_reply(
            "Menyimpan Opsi Trip ke draf Kasus.",
            &format!("{prefix}-3"),
            "submit_for_approval",
            json!({"options": [{"trip_id": trip_id, "kind": "cancel", "summary": summary}]}),
        ),
        done_reply("Draf selesai."),
    ]
}

#[sqlx::test]
async fn storm_simulation_drafts_in_background_rejects_redrafts_approves_and_publishes_sse(
    pool: PgPool,
) {
    seashift::session::migrate(&pool).await.unwrap();
    let trace_hub = TraceHub::new();

    // Siapkan placeholder app dulu untuk seed data, lalu susun script LLM dengan trip_id asli.
    let setup_runner = CaseRunner::new(pool.clone(), None, trace_hub.clone());
    let setup_app = seashift::app_with_services(
        pool.clone(),
        trace_hub.clone(),
        None,
        setup_runner,
        None,
    );
    let op_a = seed_operator_with_trip(&pool, &setup_app, "owner@sabang.id", "Weh Dive").await;
    let op_b = seed_operator_with_trip(&pool, &setup_app, "owner@bajo.id", "Bajo Sail").await;

    let mut responses = cancel_draft_responses(op_a.trip_id, "Draf awal: batalkan Trip.", "d1");
    responses.extend(cancel_draft_responses(
        op_a.trip_id,
        "Draf revisi: batalkan dengan voucher 110%.",
        "d2",
    ));
    let llm = SharedLlm::new(ScriptedLlm::new(responses));
    let runner = CaseRunner::new(pool.clone(), Some(llm), trace_hub.clone());
    let app = seashift::app_with_services(
        pool.clone(),
        trace_hub.clone(),
        None,
        runner.clone(),
        None,
    );

    // 1. Pemicu Simulasi Badai langsung membalas 202 tanpa menahan HTTP.
    let sim = call_app(
        &app,
        "POST",
        "/api/storm-simulations",
        &op_a.cookie,
        json!({"sea_area_code": "P.A.04", "category": "sedang"}),
    )
    .await;
    assert_eq!(sim.status, StatusCode::ACCEPTED);
    let case_id: Uuid = sim.body["case_id"].as_str().unwrap().parse().unwrap();

    // Berlangganan SSE sebelum atau segera setelah Kasus dibuka; minimal tangkap langkah & status.
    let mut rx = trace_hub.subscribe(op_a.operator_id, case_id);

    runner.wait_idle().await;

    // Peringatan Simulasi Badai tersimpan di DB.
    let stored_warnings: Option<Value> = sqlx::query_scalar(
        "SELECT t.simulated_warnings
         FROM cases c JOIN triggers t ON t.operator_id = c.operator_id AND t.id = c.trigger_id
         WHERE c.operator_id = $1 AND c.id = $2",
    )
    .bind(op_a.operator_id)
    .bind(case_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored_warnings.unwrap()[0]["sea_area_name"], "Perairan Sabang Banda Aceh");

    // GET /api/cases & GET /api/cases/{id} menampilkan draf hasil agen + isolasi tenant.
    let list_a = call_app(&app, "GET", "/api/cases", &op_a.cookie, Value::Null).await;
    assert_eq!(list_a.status, StatusCode::OK);
    assert_eq!(list_a.body.as_array().unwrap().len(), 1);
    assert_eq!(list_a.body[0]["status"], "draft");
    assert_eq!(list_a.body[0]["trigger_kind"], "storm_simulation");
    assert_eq!(list_a.body[0]["trip_count"], 1);

    let list_b = call_app(&app, "GET", "/api/cases", &op_b.cookie, Value::Null).await;
    assert_eq!(list_b.status, StatusCode::OK);
    assert_eq!(list_b.body.as_array().unwrap().len(), 0);

    let foreign_detail = call_app(
        &app,
        "GET",
        &format!("/api/cases/{case_id}"),
        &op_b.cookie,
        Value::Null,
    )
    .await;
    assert_eq!(foreign_detail.status, StatusCode::NOT_FOUND);

    let detail = call_app(
        &app,
        "GET",
        &format!("/api/cases/{case_id}"),
        &op_a.cookie,
        Value::Null,
    )
    .await;
    assert_eq!(detail.status, StatusCode::OK);
    assert_eq!(detail.body["status"], "draft");
    assert_eq!(detail.body["trips"][0]["options"][0]["summary"], "Draf awal: batalkan Trip.");

    // 2. Ajukan lalu tolak pertama kali → redraft otomatis di latar belakang.
    let submitted = call_app(
        &app,
        "POST",
        &format!("/api/cases/{case_id}/submit"),
        &op_a.cookie,
        Value::Null,
    )
    .await;
    assert_eq!(submitted.status, StatusCode::OK);

    let rejected = call_app(
        &app,
        "POST",
        &format!("/api/cases/{case_id}/reject"),
        &op_a.cookie,
        json!({"note": "Jelaskan nilai voucher lebih jelas"}),
    )
    .await;
    assert_eq!(rejected.status, StatusCode::OK);
    assert_eq!(rejected.body["status"], "rejected");

    runner.wait_idle().await;

    // Pastikan SSE menerima langkah tool dan perubahan status.
    let mut saw_step = false;
    let mut saw_draft_status = false;
    while let Ok(ev) = rx.try_recv() {
        match ev {
            TraceEvent::Step(_) => saw_step = true,
            TraceEvent::Status(st) if st.status == CaseStatus::Draft => saw_draft_status = true,
            _ => {}
        }
    }
    assert!(saw_step, "SSE harus menerima event step dari agen");
    assert!(saw_draft_status, "SSE harus menerima event status draft setelah redraft");

    let detail2 = call_app(
        &app,
        "GET",
        &format!("/api/cases/{case_id}"),
        &op_a.cookie,
        Value::Null,
    )
    .await;
    assert_eq!(detail2.status, StatusCode::OK);
    assert_eq!(detail2.body["status"], "draft");
    assert_eq!(
        detail2.body["trips"][0]["options"][0]["summary"],
        "Draf revisi: batalkan dengan voucher 110%."
    );
    let option_id = detail2.body["trips"][0]["options"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    // 3. Ajukan ulang dan setujui → detail menampilkan decision & messages.
    let submitted2 = call_app(
        &app,
        "POST",
        &format!("/api/cases/{case_id}/submit"),
        &op_a.cookie,
        Value::Null,
    )
    .await;
    assert_eq!(submitted2.status, StatusCode::OK);

    let approved = call_app(
        &app,
        "POST",
        &format!("/api/cases/{case_id}/approve"),
        &op_a.cookie,
        json!({
            "decisions": [{"trip_id": op_a.trip_id, "trip_option_id": option_id}],
            "response_deadline": (Utc::now() + TimeDelta::hours(6)).to_rfc3339()
        }),
    )
    .await;
    assert_eq!(approved.status, StatusCode::OK);
    assert_eq!(approved.body["status"], "awaiting_responses");

    let final_detail = call_app(
        &app,
        "GET",
        &format!("/api/cases/{case_id}"),
        &op_a.cookie,
        Value::Null,
    )
    .await;
    assert_eq!(final_detail.status, StatusCode::OK);
    assert_eq!(final_detail.body["status"], "awaiting_responses");
    assert_eq!(final_detail.body["trips"][0]["decision"], option_id);
    assert_eq!(final_detail.body["messages"].as_array().unwrap().len(), 1);
    assert!(
        final_detail.body["messages"][0]["wa_url"]
            .as_str()
            .unwrap()
            .starts_with("https://wa.me/6281234567890?text=")
    );
}

#[sqlx::test]
async fn failed_initial_draft_becomes_needs_manual_handling_and_publishes_sse_status(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let trace_hub = TraceHub::new();

    let llm = SharedLlm::new(TrackingLlm {
        responses: Mutex::new(VecDeque::from(vec![
            Err("timeout 1".into()),
            Err("timeout 2".into()),
            Err("timeout 3".into()),
        ])),
        active: Arc::new(AtomicUsize::new(0)),
        max_active: Arc::new(AtomicUsize::new(0)),
    });
    let runner = CaseRunner::new(pool.clone(), Some(llm), trace_hub.clone());
    let app = seashift::app_with_services(
        pool.clone(),
        trace_hub.clone(),
        None,
        runner.clone(),
        None,
    );

    let op = seed_operator_with_trip(&pool, &app, "fail@sabang.id", "Weh Fail").await;

    let sim = call_app(
        &app,
        "POST",
        "/api/storm-simulations",
        &op.cookie,
        json!({"sea_area_code": "P.A.04", "category": "sedang"}),
    )
    .await;
    assert_eq!(sim.status, StatusCode::ACCEPTED);
    let case_id: Uuid = sim.body["case_id"].as_str().unwrap().parse().unwrap();

    let mut rx = trace_hub.subscribe(op.operator_id, case_id);
    runner.wait_idle().await;

    let detail = call_app(
        &app,
        "GET",
        &format!("/api/cases/{case_id}"),
        &op.cookie,
        Value::Null,
    )
    .await;
    assert_eq!(detail.status, StatusCode::OK);
    assert_eq!(detail.body["status"], "needs_manual_handling");

    let mut manual_reason = None;
    while let Ok(ev) = rx.try_recv() {
        if let TraceEvent::Status(st) = ev
            && st.status == CaseStatus::NeedsManualHandling
        {
            manual_reason = st.reason;
        }
    }
    assert!(
        manual_reason.is_some(),
        "SSE harus mengirim reason saat Kasus menjadi needs_manual_handling"
    );
}

#[sqlx::test]
async fn bmkg_poll_and_sailing_notice_upload_confirm_trigger_background_draft(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let trace_hub = TraceHub::new();
    let store: Arc<dyn ObjectStore> = Arc::new(InMemory::new());

    let setup_app = seashift::app_with_services(
        pool.clone(),
        trace_hub.clone(),
        None,
        CaseRunner::new(pool.clone(), None, trace_hub.clone()),
        Some(store.clone()),
    );
    let op_bmkg = seed_operator_with_trip(&pool, &setup_app, "bmkg@sabang.id", "BMKG Op").await;
    // Batas gelombang 4.0 m agar tidak terdampak BMKG 'sedang' (2.5 m), hanya terdampak Maklumat.
    let op_notice =
        seed_operator_with_vessel_wave(&pool, &setup_app, "ksop@sabang.id", "KSOP Op", 4.0).await;

    let now = Utc::now();
    let valid_from = (now - TimeDelta::hours(1)).to_rfc3339();
    let valid_until = (now + TimeDelta::hours(48)).to_rfc3339();

    let mut responses = cancel_draft_responses(op_bmkg.trip_id, "Draf dari polling BMKG.", "b");
    // Respons vision untuk POST /api/sailing-notices
    responses.push(done_reply(
        &json!({
            "closed_destination_ids": [op_notice.dest_id],
            "closed_vessel_types": [],
            "valid_from": valid_from,
            "valid_until": valid_until,
            "confidence": "high"
        })
        .to_string(),
    ));
    // Respons agen setelah POST /api/sailing-notices/{id}/confirm
    responses.extend(cancel_draft_responses(
        op_notice.trip_id,
        "Draf dari Maklumat KSOP.",
        "n",
    ));

    let llm = SharedLlm::new(ScriptedLlm::new(responses));
    let runner = CaseRunner::new(pool.clone(), Some(llm), trace_hub.clone());
    let app = seashift::app_with_services(
        pool.clone(),
        trace_hub.clone(),
        None,
        runner.clone(),
        Some(store),
    );

    // 1. Pemicu polling BMKG.
    let wib_from = (now + TimeDelta::hours(7) - TimeDelta::hours(1))
        .format("%Y-%m-%dT%H:%M")
        .to_string();
    let wib_until = (now + TimeDelta::hours(7) + TimeDelta::hours(48))
        .format("%Y-%m-%dT%H:%M")
        .to_string();
    let bmkg_raw = json!({
        "regions": {
            "Aceh": {
                "valid_from": wib_from,
                "valid_until": wib_until,
                "time_zone": "WIB",
                "warning": {
                    "sedang": [{"code": "P.A.04", "id": "Perairan Sabang Banda Aceh"}]
                }
            }
        }
    });
    let opened = poll_once(
        &pool,
        &FixtureSource(Ok(bmkg_raw)),
        now,
        None,
        &runner,
    )
    .await
    .unwrap();
    let bmkg_case_id = opened
        .iter()
        .find(|c| c.operator_id == op_bmkg.operator_id)
        .expect("Kasus BMKG harus terbuka")
        .id;
    // Hapus kasus op_notice yang mungkin ikut terbuka oleh BMKG agar tes Maklumat bersih.
    runner.wait_idle().await;

    let bmkg_detail = call_app(
        &app,
        "GET",
        &format!("/api/cases/{bmkg_case_id}"),
        &op_bmkg.cookie,
        Value::Null,
    )
    .await;
    assert_eq!(bmkg_detail.status, StatusCode::OK);
    assert_eq!(
        bmkg_detail.body["trips"][0]["options"][0]["summary"],
        "Draf dari polling BMKG."
    );

    // 2. Unggah Maklumat Pelayaran lewat POST /api/sailing-notices (multipart) lalu konfirmasi.
    let boundary = "----SeashiftBoundary";
    let mut body_bytes = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"maklumat.png\"\r\nContent-Type: image/png\r\n\r\n"
    )
    .into_bytes();
    body_bytes.extend_from_slice(b"\x89PNG\r\n\x1a\nPNGDATA");
    body_bytes.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let upload_req = Request::builder()
        .method("POST")
        .uri("/api/sailing-notices")
        .header(header::COOKIE, &op_notice.cookie)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body_bytes))
        .unwrap();
    let uploaded = send_app(&app, upload_req).await;
    assert_eq!(uploaded.status, StatusCode::CREATED);
    assert_eq!(uploaded.body["status"], "read");
    let notice_id = uploaded.body["id"].as_str().unwrap();

    let confirmed = call_app(
        &app,
        "POST",
        &format!("/api/sailing-notices/{notice_id}/confirm"),
        &op_notice.cookie,
        json!({
            "closed_destination_ids": [op_notice.dest_id],
            "closed_vessel_types": [],
            "valid_from": valid_from,
            "valid_until": valid_until
        }),
    )
    .await;
    assert_eq!(confirmed.status, StatusCode::ACCEPTED);
    let notice_case_id = confirmed.body["case_id"].as_str().unwrap();

    runner.wait_idle().await;

    let notice_detail = call_app(
        &app,
        "GET",
        &format!("/api/cases/{notice_case_id}"),
        &op_notice.cookie,
        Value::Null,
    )
    .await;
    assert_eq!(notice_detail.status, StatusCode::OK);
    assert_eq!(
        notice_detail.body["trips"][0]["options"][0]["summary"],
        "Draf dari Maklumat KSOP."
    );
}

struct TrackingLlm {
    responses: Mutex<VecDeque<Result<LlmResponse, String>>>,
    active: Arc<AtomicUsize>,
    max_active: Arc<AtomicUsize>,
}

impl LlmClient for TrackingLlm {
    async fn chat(&self, _message: &[LlmMessage], _tools: &[Value]) -> Result<LlmResponse, String> {
        let cur = self.active.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_active.fetch_max(cur, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_millis(40)).await;
        let next = self
            .responses
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err("habis".into()));
        self.active.fetch_sub(1, Ordering::SeqCst);
        next
    }
}

#[sqlx::test]
async fn resume_interrupted_recovers_after_restart_and_prevents_concurrent_agents(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let trace_hub = TraceHub::new();

    // Server pertama: buka Kasus Simulasi Badai tanpa agen selesai (simulasi crash di tengah langkah).
    let no_llm_runner = CaseRunner::new(pool.clone(), None, trace_hub.clone());
    let app1 = seashift::app_with_services(
        pool.clone(),
        trace_hub.clone(),
        None,
        no_llm_runner,
        None,
    );
    let op = seed_operator_with_trip(&pool, &app1, "restart@sabang.id", "Weh Restart").await;

    let sim = call_app(
        &app1,
        "POST",
        "/api/storm-simulations",
        &op.cookie,
        json!({"sea_area_code": "P.A.04", "category": "sedang"}),
    )
    .await;
    assert_eq!(sim.status, StatusCode::ACCEPTED);
    let case_id: Uuid = sim.body["case_id"].as_str().unwrap().parse().unwrap();

    // Simulasikan server mati tepat setelah menyimpan assistant tool_call (belum sempat eksekusi tool).
    sqlx::query(
        "INSERT INTO agent_messages (operator_id, case_id, seq, role, content)
         VALUES
           ($1, $2, 1, 'user', $3),
           ($1, $2, 2, 'assistant', $4)",
    )
    .bind(op.operator_id)
    .bind(case_id)
    .bind(json!({"text": "Susun draf."}))
    .bind(json!({
        "text": "Cek Trip Terdampak.",
        "tool_calls": [{"id": "c-restart-1", "name": "find_affected_trips", "arguments": {"horizon_hours": 72}}]
    }))
    .execute(&pool)
    .await
    .unwrap();

    // Server kedua (setelah restart): lanjutkan Kasus dengan TrackingLlm.
    let active = Arc::new(AtomicUsize::new(0));
    let max_active = Arc::new(AtomicUsize::new(0));
    let tracking = TrackingLlm {
        responses: Mutex::new(VecDeque::from(vec![
            tool_reply(
                "Hitung Simulasi Kas.",
                "c-restart-2",
                "simulate_cash",
                json!({"trip_id": op.trip_id, "option": {"kind": "cancel"}}),
            ),
            tool_reply(
                "Simpan Opsi Trip.",
                "c-restart-3",
                "submit_for_approval",
                json!({"options": [{"trip_id": op.trip_id, "kind": "cancel", "summary": "Pulih setelah restart."}]}),
            ),
            done_reply("Selesai setelah restart."),
        ])),
        active: active.clone(),
        max_active: max_active.clone(),
    };

    let runner2 = CaseRunner::new(pool.clone(), Some(SharedLlm::new(tracking)), trace_hub.clone());
    let resumed = runner2.resume_interrupted().await.unwrap();
    assert_eq!(resumed, 1);
    // Panggilan enqueue paralel untuk Kasus yang sama tidak boleh menjalankan dua agen bersamaan.
    runner2.enqueue(op.operator_id, case_id);
    runner2.enqueue(op.operator_id, case_id);

    runner2.wait_idle().await;

    assert_eq!(
        max_active.load(Ordering::SeqCst),
        1,
        "satu Kasus tidak boleh dikerjakan dua agen sekaligus"
    );

    let app2 = seashift::app_with_services(pool.clone(), trace_hub, None, runner2, None);
    let detail = call_app(
        &app2,
        "GET",
        &format!("/api/cases/{case_id}"),
        &op.cookie,
        Value::Null,
    )
    .await;
    assert_eq!(detail.status, StatusCode::OK);
    assert_eq!(detail.body["status"], "draft");
    assert_eq!(
        detail.body["trips"][0]["options"][0]["summary"],
        "Pulih setelah restart."
    );

    // Pastikan tool find_affected_trips yang tertunda benar-benar dijalankan dan membaca simulated_warnings dari DB.
    let tool_output: Value = sqlx::query_scalar(
        "SELECT content->'output' FROM agent_messages
         WHERE operator_id = $1 AND case_id = $2 AND role = 'tool' AND seq = 3",
    )
    .bind(op.operator_id)
    .bind(case_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(tool_output["trips"][0]["trip_id"], op.trip_id.to_string());
    assert_eq!(tool_output["trips"][0]["reason"], "wave");

    // Simulasikan Kasus ditolak lalu server restart sebelum redraft berjalan.
    sqlx::query(
        "UPDATE cases SET status = 'rejected', rejection_count = 1, rejection_note = 'Revisi setelah restart'
         WHERE operator_id = $1 AND id = $2",
    )
    .bind(op.operator_id)
    .bind(case_id)
    .execute(&pool)
    .await
    .unwrap();

    let llm3 = SharedLlm::new(ScriptedLlm::new(cancel_draft_responses(
        op.trip_id,
        "Redraft pulih setelah restart.",
        "r3",
    )));
    let runner3 = CaseRunner::new(pool.clone(), Some(llm3), TraceHub::new());
    assert_eq!(runner3.resume_interrupted().await.unwrap(), 1);
    runner3.wait_idle().await;

    let app3 = seashift::app_with_services(pool.clone(), TraceHub::new(), None, runner3, None);
    let after_rejected_resume = call_app(
        &app3,
        "GET",
        &format!("/api/cases/{case_id}"),
        &op.cookie,
        Value::Null,
    )
    .await;
    assert_eq!(after_rejected_resume.status, StatusCode::OK);
    assert_eq!(after_rejected_resume.body["status"], "draft");
    assert_eq!(
        after_rejected_resume.body["trips"][0]["options"][0]["summary"],
        "Redraft pulih setelah restart."
    );
}
