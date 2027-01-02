//! Pulih dari gangguan LLM sesaat: jeda antarpercobaan dan penyusunan ulang Kasus (#191).

#[allow(dead_code)]
mod common;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use seashift::{
    agent::{
        LLM_RETRY_DELAYS, RunOutcome,
        llm::{LlmMessage, LlmResponse, ScriptedLlm, SharedLlm, ToolCall},
        run_agent,
        runner::CaseRunner,
        tools::AgentTools,
        trace::TraceHub,
    },
    cases::CaseStatus,
};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};
use tower::ServiceExt;

type Turn = Result<LlmResponse, String>;

fn down() -> Turn {
    Err("LLM menjawab 500".into())
}

fn tool(name: &str, arguments: Value) -> Turn {
    Ok(LlmResponse {
        content: Some("Alasan.".into()),
        tool_calls: vec![ToolCall {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            arguments,
        }],
    })
}

fn save_cancel(trip_id: Uuid) -> Turn {
    tool(
        "submit_for_approval",
        json!({"options": [{"trip_id": trip_id, "kind": "cancel", "summary": "Batal"}]}),
    )
}

fn done() -> Turn {
    Ok(LlmResponse { content: Some("Selesai.".into()), tool_calls: vec![] })
}

struct Fixture {
    owner: String,
    admin: String,
    case: common::SeededCase,
}

async fn setup(pool: &PgPool) -> Fixture {
    seashift::session::migrate(pool).await.unwrap();
    let owner = common::register(pool, "owner@a.id", "Sabang A").await;
    let token = common::invite(pool, owner.cookie()).await;
    let admin = common::join(pool, &token, "admin@a.id").await;
    let case = common::seed_case(pool, "owner@a.id").await;
    sqlx::query(
        "UPDATE triggers SET simulated_warnings = jsonb_build_array(jsonb_build_object(
             'sea_area_name', 'Perairan Sabang Banda Aceh', 'category', 'sedang', 'wave_max_m', 2.5,
             'valid_from', now(), 'valid_until', now() + interval '2 days'))",
    )
    .execute(pool)
    .await
    .unwrap();
    Fixture { owner: owner.cookie().into(), admin: admin.cookie().into(), case }
}

impl Fixture {
    async fn status(&self, pool: &PgPool) -> CaseStatus {
        sqlx::query_scalar("SELECT status FROM cases WHERE id = $1")
            .bind(self.case.case_id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    async fn set_status(&self, pool: &PgPool, status: CaseStatus) {
        sqlx::query("UPDATE cases SET status = $2 WHERE id = $1")
            .bind(self.case.case_id)
            .bind(status)
            .execute(pool)
            .await
            .unwrap();
    }

    async fn run(&self, pool: &PgPool, llm: &ScriptedLlm) -> RunOutcome {
        let tools = AgentTools::new(pool.clone(), chrono::Utc::now());
        run_agent(pool, llm, &tools, self.case.operator_id, self.case.case_id, "Pemicu").await.unwrap()
    }

    async fn redraft(&self, app: &Router, cookie: &str) -> (StatusCode, Value) {
        let req = Request::builder()
            .method("POST")
            .uri(format!("/api/cases/{}/redraft", self.case.case_id))
            .header(header::COOKIE, cookie)
            .body(Body::empty())
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap())
    }
}

fn server(pool: &PgPool, llm: Option<&ScriptedLlm>) -> (Router, CaseRunner) {
    let hub = TraceHub::new();
    let llm = llm.map(|llm| SharedLlm::new(llm.clone()));
    let runner = CaseRunner::new(pool.clone(), llm, hub.clone());
    let app = seashift::app_with_services(pool.clone(), hub, None, runner.clone(), None);
    (app, runner)
}

#[sqlx::test]
async fn two_llm_failures_are_waited_out_and_still_produce_a_draft(pool: PgPool) {
    let fx = setup(&pool).await;
    let llm = ScriptedLlm::new(vec![down(), down(), save_cancel(fx.case.trip_id), done()]);
    // Lewat SharedLlm, sama seperti server, supaya jeda klien asli ikut diteruskan.
    let (_, runner) = server(&pool, Some(&llm));
    runner.enqueue(fx.case.operator_id, fx.case.case_id);
    runner.wait_idle().await;

    assert_eq!(fx.status(&pool).await, CaseStatus::Draft);
    assert_eq!(llm.pauses(), LLM_RETRY_DELAYS);
    let options: i64 = sqlx::query_scalar("SELECT count(*) FROM trip_options")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(options, 1);
}

#[sqlx::test]
async fn success_restarts_the_delay_and_third_failure_in_a_row_stops(pool: PgPool) {
    let fx = setup(&pool).await;
    let check = || tool("find_affected_trips", json!({"horizon_hours": 72}));
    let llm = ScriptedLlm::new(vec![down(), check(), down(), down(), down(), done()]);

    let outcome = fx.run(&pool, &llm).await;
    assert!(matches!(outcome, RunOutcome::NeedsManualHandling { reason } if reason.contains("500")));
    let [first, second] = LLM_RETRY_DELAYS;
    assert_eq!(llm.pauses(), [first, first, second]);
}

#[sqlx::test]
async fn tool_errors_are_not_delayed(pool: PgPool) {
    let fx = setup(&pool).await;
    let bad = || tool("find_affected_trips", json!({"horizon_hours": 0}));
    let llm = ScriptedLlm::new(vec![bad(), bad(), bad()]);

    let outcome = fx.run(&pool, &llm).await;
    assert!(matches!(outcome, RunOutcome::NeedsManualHandling { .. }));
    assert!(llm.pauses().is_empty());
}

#[sqlx::test]
async fn failed_case_is_redrafted_once_after_llm_recovers(pool: PgPool) {
    let fx = setup(&pool).await;
    let llm = ScriptedLlm::new(vec![
        down(),
        down(),
        down(),
        save_cancel(fx.case.trip_id),
        done(),
    ]);
    let (app, runner) = server(&pool, Some(&llm));
    runner.enqueue(fx.case.operator_id, fx.case.case_id);
    runner.wait_idle().await;
    assert_eq!(fx.status(&pool).await, CaseStatus::NeedsManualHandling);

    let stranger = common::register(&pool, "owner@b.id", "Sabang B").await;
    let foreign = fx.redraft(&app, stranger.cookie()).await;
    assert_eq!(foreign.0, StatusCode::NOT_FOUND);

    // Owner dan Admin Ops menekan bersamaan: satu diterima, satu ditolak.
    let (a, b) = tokio::join!(fx.redraft(&app, &fx.owner), fx.redraft(&app, &fx.admin));
    let mut statuses = [a.0, b.0];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::CONFLICT], "{} {}", a.1, b.1);
    let accepted = if a.0 == StatusCode::OK { a.1 } else { b.1 };
    assert_eq!(accepted["status"], "draft");

    runner.wait_idle().await;
    assert_eq!(fx.status(&pool).await, CaseStatus::Draft);
    assert_eq!(llm.seen_calls().len(), 5, "agen hanya boleh berjalan sekali lagi");
    let ready = common::call(
        &pool,
        "POST",
        &format!("/api/cases/{}/submit", fx.case.case_id),
        &fx.admin,
        Value::Null,
    )
    .await;
    assert_eq!(ready.status, StatusCode::OK, "{}", ready.body);
}

#[sqlx::test]
async fn redraft_is_refused_for_other_statuses_without_agent_or_without_affected_trips(pool: PgPool) {
    let fx = setup(&pool).await;
    let llm = ScriptedLlm::new(vec![]);
    let (app, _) = server(&pool, Some(&llm));
    for status in [
        CaseStatus::Draft,
        CaseStatus::Submitted,
        CaseStatus::Rejected,
        CaseStatus::AwaitingResponses,
        CaseStatus::Done,
    ] {
        fx.set_status(&pool, status).await;
        let (code, body) = fx.redraft(&app, &fx.owner).await;
        assert_eq!(code, StatusCode::CONFLICT, "{status}");
        assert_eq!(body["error"]["code"], "wrong_case_status");
        assert_eq!(fx.status(&pool).await, status);
    }

    fx.set_status(&pool, CaseStatus::NeedsManualHandling).await;
    let (no_agent, _) = server(&pool, None);
    assert_eq!(fx.redraft(&no_agent, &fx.owner).await.0, StatusCode::SERVICE_UNAVAILABLE);

    // Trip sudah dipindah manual ke luar masa badai.
    sqlx::query("UPDATE trips SET departure_at = now() + interval '60 hours' WHERE id = $1")
        .bind(fx.case.trip_id)
        .execute(&pool)
        .await
        .unwrap();
    let (code, body) = fx.redraft(&app, &fx.owner).await;
    assert_eq!(code, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "no_affected_trips");
    assert_eq!(fx.status(&pool).await, CaseStatus::NeedsManualHandling);
    assert!(llm.seen_calls().is_empty());
}

#[sqlx::test]
async fn case_rejected_twice_is_redrafted_with_the_last_note(pool: PgPool) {
    let fx = setup(&pool).await;
    fx.case.add_option(&pool, "cancel", None, "Draf lama").await;
    sqlx::query(
        "UPDATE cases SET status = 'needs_manual_handling', rejection_count = 2,
             rejection_note = 'Cari Kapal lain' WHERE id = $1",
    )
    .bind(fx.case.case_id)
    .execute(&pool)
    .await
    .unwrap();
    let llm = ScriptedLlm::new(vec![save_cancel(fx.case.trip_id), done()]);
    let (app, runner) = server(&pool, Some(&llm));

    assert_eq!(fx.redraft(&app, &fx.owner).await.0, StatusCode::OK);
    runner.wait_idle().await;

    assert_eq!(fx.status(&pool).await, CaseStatus::Draft);
    assert!(llm.seen_calls()[0].iter().any(
        |m| matches!(m, LlmMessage::User { content } if content.contains("Cari Kapal lain"))
    ));
    let summaries: Vec<String> = sqlx::query_scalar("SELECT summary FROM trip_options")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(summaries, ["Batal"]);
}
