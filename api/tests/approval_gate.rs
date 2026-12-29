mod common;

use axum::http::StatusCode;
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use common::{Reply, call, invite, join, register};
use seashift::{
    agent::{LlmMessage, LlmResponse, ScriptedLlm, ToolCall},
    approval::redraft,
    tools::AgentTools,
    trace::CaseStatus,
};
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgPoolOptions, types::Uuid};

async fn seed_case(pool: &PgPool, owner_email: &str) -> (Uuid, Uuid, Uuid) {
    sqlx::query_as(
        "WITH u AS (SELECT operator_id AS op FROM users WHERE email = $1),
         v AS (INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
               SELECT op, 'KM Weh', 'open_deck', 12, 1.5 FROM u RETURNING id),
         r AS (INSERT INTO routes (operator_id, name, destination_ids)
               SELECT op, 'Rubiah', ARRAY[gen_random_uuid()] FROM u RETURNING id),
         t AS (INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
               SELECT op, r.id, v.id, now() + interval '1 day' FROM u, r, v RETURNING id),
         g AS (INSERT INTO triggers (operator_id, kind)
               SELECT op, 'storm_simulation' FROM u RETURNING id),
         c AS (INSERT INTO cases (operator_id, trigger_id) SELECT op, g.id FROM u, g RETURNING id),
         ct AS (INSERT INTO case_trips (case_id, trip_id, operator_id)
                SELECT c.id, t.id, op FROM u, c, t),
         o AS (INSERT INTO trip_options (operator_id, case_id, trip_id, kind, cash_simulation, summary)
               SELECT op, c.id, t.id, 'cancel', '{}', 'Batal' FROM u, c, t RETURNING id)
         SELECT c.id, t.id, o.id FROM c, t, o",
    )
    .bind(owner_email)
    .fetch_one(pool)
    .await
    .unwrap()
}

struct Fixture {
    owner: String,
    admin: String,
    operator_id: Uuid,
    case_id: Uuid,
    trip_id: Uuid,
    option_id: Uuid,
}

impl Fixture {
    fn approve_body(&self) -> Value {
        json!({
            "decisions": [{"trip_id": self.trip_id, "trip_option_id": self.option_id}],
            "response_deadline": "2099-01-01T00:00:00+07:00",
            "message_template": "Halo {nama}, trip kamu berubah."
        })
    }

    async fn act(&self, pool: &PgPool, cookie: &str, action: &str, body: Value) -> Reply {
        let path = format!("/api/cases/{}/{action}", self.case_id);
        call(pool, "POST", &path, cookie, body).await
    }

    async fn status(&self, pool: &PgPool) -> CaseStatus {
        sqlx::query_scalar("SELECT status FROM cases WHERE id = $1")
            .bind(self.case_id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    /// LLM tiruan yang menyimpan draf batal baru, seperti agen yang berhasil menyusun ulang.
    fn redraft_llm(&self) -> ScriptedLlm {
        ScriptedLlm::new(vec![
            Ok(LlmResponse {
                content: Some("Menyimpan draf baru.".into()),
                tool_calls: vec![ToolCall {
                    id: "c1".into(),
                    name: "submit_for_approval".into(),
                    arguments: json!({"options": [
                        {"trip_id": self.trip_id, "kind": "cancel", "summary": "Batal, draf kedua"}
                    ]}),
                }],
            }),
            Ok(LlmResponse {
                content: Some("Selesai.".into()),
                tool_calls: vec![],
            }),
        ])
    }
}

async fn setup(pool: &PgPool) -> Fixture {
    seashift::session::migrate(pool).await.unwrap();
    let owner = register(pool, "owner@a.id", "Sabang A").await;
    let token = invite(pool, owner.cookie()).await;
    let admin = join(pool, &token, "admin@a.id").await;
    let (case_id, trip_id, option_id) = seed_case(pool, "owner@a.id").await;
    let operator_id = sqlx::query_scalar("SELECT operator_id FROM cases WHERE id = $1")
        .bind(case_id)
        .fetch_one(pool)
        .await
        .unwrap();
    Fixture {
        owner: owner.cookie().into(),
        admin: admin.cookie().into(),
        operator_id,
        case_id,
        trip_id,
        option_id,
    }
}

#[sqlx::test]
async fn admin_ops_submits_draft_once(pool: PgPool) {
    let fx = setup(&pool).await;

    let res = fx.act(&pool, &fx.admin, "submit", Value::Null).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["status"], "submitted");

    let again = fx.act(&pool, &fx.admin, "submit", Value::Null).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
}

#[sqlx::test]
async fn unfinished_draft_cannot_move(pool: PgPool) {
    let fx = setup(&pool).await;
    sqlx::query("DELETE FROM trip_options")
        .execute(&pool)
        .await
        .unwrap();

    for (action, body) in [
        ("submit", Value::Null),
        ("approve", fx.approve_body()),
        ("reject", json!({"note": "Cari tanggal lain"})),
    ] {
        let res = fx.act(&pool, &fx.owner, action, body).await;
        assert_eq!(res.status, StatusCode::CONFLICT, "{action}");
        assert_eq!(res.body["error"]["code"], "case_not_submittable");
    }
    assert_eq!(fx.status(&pool).await, CaseStatus::Draft);
}

#[sqlx::test]
async fn admin_ops_cannot_approve_or_reject(pool: PgPool) {
    let fx = setup(&pool).await;
    fx.act(&pool, &fx.admin, "submit", Value::Null).await;

    let approve = fx.act(&pool, &fx.admin, "approve", fx.approve_body()).await;
    let reject = fx
        .act(&pool, &fx.admin, "reject", json!({"note": "Tidak"}))
        .await;

    assert_eq!(approve.status, StatusCode::FORBIDDEN);
    assert_eq!(reject.status, StatusCode::FORBIDDEN);
    assert_eq!(fx.status(&pool).await, CaseStatus::Submitted);
}

#[sqlx::test]
async fn owner_approves_directly_from_draft(pool: PgPool) {
    let fx = setup(&pool).await;

    let res = fx.act(&pool, &fx.owner, "approve", fx.approve_body()).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["status"], "awaiting_responses");

    let (decision, template, complete): (Uuid, String, bool) = sqlx::query_as(
        "SELECT ct.decision_option_id, c.message_template,
                c.approved_by = ct.decided_by AND c.approved_at IS NOT NULL AND c.response_deadline IS NOT NULL
         FROM cases c JOIN case_trips ct ON ct.case_id = c.id WHERE c.id = $1",
    )
    .bind(fx.case_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(decision, fx.option_id);
    assert_eq!(template, "Halo {nama}, trip kamu berubah.");
    assert!(complete);

    let again = fx.act(&pool, &fx.owner, "approve", fx.approve_body()).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
}

#[sqlx::test]
async fn approve_refuses_amounts_and_bad_decisions(pool: PgPool) {
    let fx = setup(&pool).await;
    register(&pool, "owner@b.id", "Sabang B").await;
    let (_, _, foreign_option) = seed_case(&pool, "owner@b.id").await;
    let one = json!({"trip_id": fx.trip_id, "trip_option_id": fx.option_id});

    let changes = [
        ("refund_amount", json!(1)),
        (
            "decisions",
            json!([{"trip_id": fx.trip_id, "trip_option_id": fx.option_id, "refund_amount": 1}]),
        ),
        ("decisions", json!([])),
        ("decisions", json!([one, one])),
        (
            "decisions",
            json!([{"trip_id": fx.trip_id, "trip_option_id": foreign_option}]),
        ),
        ("response_deadline", json!("2020-01-01T00:00:00Z")),
        ("message_template", json!("  ")),
    ];
    for (field, value) in changes {
        let mut body = fx.approve_body();
        body[field] = value.clone();
        let res = fx.act(&pool, &fx.owner, "approve", body).await;
        assert_eq!(
            res.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{field}: {value}"
        );
    }

    assert_eq!(fx.status(&pool).await, CaseStatus::Draft);
    let undecided: bool =
        sqlx::query_scalar("SELECT decision_option_id IS NULL FROM case_trips WHERE case_id = $1")
            .bind(fx.case_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(undecided);
}

#[sqlx::test]
async fn second_rejection_needs_manual_handling(pool: PgPool) {
    let fx = setup(&pool).await;
    let blank = fx
        .act(&pool, &fx.owner, "reject", json!({"note": " "}))
        .await;
    assert_eq!(blank.status, StatusCode::UNPROCESSABLE_ENTITY);

    fx.act(&pool, &fx.admin, "submit", Value::Null).await;
    let first = fx
        .act(
            &pool,
            &fx.owner,
            "reject",
            json!({"note": "Cari tanggal lain"}),
        )
        .await;
    assert_eq!(first.body["status"], "rejected");
    let early = fx.act(&pool, &fx.owner, "approve", fx.approve_body()).await;
    assert_eq!(early.status, StatusCode::CONFLICT);

    let llm = fx.redraft_llm();
    let tools = AgentTools::new(pool.clone(), chrono::Utc::now());
    let status = redraft(&pool, &llm, &tools, fx.operator_id, fx.case_id)
        .await
        .unwrap();
    assert_eq!(status, CaseStatus::Draft);
    assert!(llm.seen_calls()[0].iter().any(
        |m| matches!(m, LlmMessage::User { content } if content.contains("Cari tanggal lain"))
    ));

    let second = fx
        .act(
            &pool,
            &fx.owner,
            "reject",
            json!({"note": "Masih belum cocok"}),
        )
        .await;
    assert_eq!(second.body["status"], "needs_manual_handling");
    assert!(
        redraft(&pool, &fx.redraft_llm(), &tools, fx.operator_id, fx.case_id)
            .await
            .is_err()
    );
}

#[sqlx::test]
async fn failed_redraft_needs_manual_handling(pool: PgPool) {
    let fx = setup(&pool).await;
    fx.act(
        &pool,
        &fx.owner,
        "reject",
        json!({"note": "Cari tanggal lain"}),
    )
    .await;

    let llm = ScriptedLlm::new(vec![Ok(LlmResponse {
        content: Some("Tidak ada draf baru.".into()),
        tool_calls: vec![],
    })]);
    let tools = AgentTools::new(pool.clone(), chrono::Utc::now());
    let status = redraft(&pool, &llm, &tools, fx.operator_id, fx.case_id)
        .await
        .unwrap();

    assert_eq!(status, CaseStatus::NeedsManualHandling);
}

#[sqlx::test]
async fn submitted_case_survives_restart(pool: PgPool) {
    let fx = setup(&pool).await;
    fx.act(&pool, &fx.admin, "submit", Value::Null).await;

    // Restart: koneksi lama ditutup, lalu app baru dibuat di atas DB yang sama.
    let options = (*pool.connect_options()).clone();
    pool.close().await;
    let restarted = PgPoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await
        .unwrap();

    assert_eq!(fx.status(&restarted).await, CaseStatus::Submitted);
    let res = fx
        .act(&restarted, &fx.owner, "approve", fx.approve_body())
        .await;
    assert_eq!(res.body["status"], "awaiting_responses");
    restarted.close().await;
}

#[sqlx::test]
async fn other_operator_cannot_touch_case(pool: PgPool) {
    let fx = setup(&pool).await;
    let stranger = register(&pool, "owner@b.id", "Sabang B").await;

    for (action, body) in [
        ("submit", Value::Null),
        ("approve", fx.approve_body()),
        ("reject", json!({"note": "Tidak"})),
    ] {
        let res = fx.act(&pool, stranger.cookie(), action, body).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{action}");
    }
    assert_eq!(fx.status(&pool).await, CaseStatus::Draft);
}

#[sqlx::test]
async fn deadline_at_departure_is_refused(pool: PgPool) {
    let fx = setup(&pool).await;
    for kind in ["postpone", "swap_vessel", "reroute"] {
        let departure: DateTime<Utc> = sqlx::query_scalar(
            "UPDATE trip_options o
             SET kind = $2,
                 new_departure_at = CASE WHEN $2 = 'postpone' THEN t.departure_at + interval '4 days' END,
                 new_vessel_id = CASE WHEN $2 = 'swap_vessel' THEN t.vessel_id END,
                 new_route_id = CASE WHEN $2 = 'reroute' THEN t.route_id END
             FROM trips t
             WHERE o.id = $1 AND t.id = o.trip_id
             RETURNING COALESCE(o.new_departure_at, t.departure_at)",
        )
        .bind(fx.option_id)
        .bind(kind)
        .fetch_one(&pool)
        .await
        .unwrap();

        let mut body = fx.approve_body();
        body["response_deadline"] = json!(departure);
        let res = fx.act(&pool, &fx.owner, "approve", body).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{kind}");
        assert_eq!(fx.status(&pool).await, CaseStatus::Draft, "{kind}");
    }
}

/// Menambah Trip dengan satu Peserta dan satu opsi ke Kasus. Opsi tunda memundurkan Trip 30 hari.
async fn add_trip(pool: &PgPool, fx: &Fixture, kind: &str, departure: DateTime<Utc>) -> Value {
    let (trip_id, option_id): (Uuid, Uuid) = sqlx::query_as(
        "WITH t AS (INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
               SELECT operator_id, route_id, vessel_id, $4::timestamptz FROM trips WHERE id = $1
               RETURNING id, operator_id, vessel_id),
         p AS (INSERT INTO participants (operator_id, trip_id, name, whatsapp, amount_paid)
               SELECT operator_id, id, 'Rina Putri', '6281200000001', 1000000 FROM t),
         ct AS (INSERT INTO case_trips (case_id, trip_id, operator_id)
                SELECT $2, id, operator_id FROM t),
         o AS (INSERT INTO trip_options (operator_id, case_id, trip_id, kind, new_departure_at,
                   new_vessel_id, cash_simulation, summary)
               SELECT operator_id, $2, id, $3::text,
                   CASE WHEN $3::text = 'postpone' THEN $4::timestamptz + interval '30 days' END,
                   CASE WHEN $3::text = 'swap_vessel' THEN vessel_id END, '{}', 'Uji'
               FROM t RETURNING trip_id, id)
         SELECT trip_id, id FROM o",
    )
    .bind(fx.trip_id)
    .bind(fx.case_id)
    .bind(kind)
    .bind(departure)
    .fetch_one(pool)
    .await
    .unwrap();
    json!({"trip_id": trip_id, "trip_option_id": option_id})
}

/// Jumlah Trip yang sudah diputuskan, Trip yang berubah status, dan Tautan Opsi di Kasus.
async fn approval_effects(pool: &PgPool, case_id: Uuid) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM case_trips WHERE case_id = $1 AND decision_option_id IS NOT NULL),
                (SELECT count(*) FROM case_trips ct JOIN trips t ON t.id = ct.trip_id
                 WHERE ct.case_id = $1 AND t.status <> 'scheduled'),
                (SELECT count(*) FROM option_links WHERE case_id = $1)",
    )
    .bind(case_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn earliest_effective_departure_limits_mixed_case(pool: PgPool) {
    let fx = setup(&pool).await;
    // Trip batal (besok) dan jadwal lama Trip tunda lebih awal, tetapi keduanya tidak membatasi.
    let sails_at = Utc.with_ymd_and_hms(2098, 12, 30, 23, 0, 0).unwrap();
    let mut body = fx.approve_body();
    body["decisions"] = json!([
        {"trip_id": fx.trip_id, "trip_option_id": fx.option_id},
        add_trip(&pool, &fx, "postpone", sails_at - TimeDelta::days(1)).await,
        add_trip(&pool, &fx, "swap_vessel", sails_at).await,
    ]);

    body["response_deadline"] = json!(sails_at);
    let refused = fx.act(&pool, &fx.owner, "approve", body.clone()).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.body["error"]["code"], "invalid_input");
    let message = refused.body["error"]["message"].as_str().unwrap();
    assert!(message.contains("31-12-2098 06:00 WIB"), "{message}");
    assert_eq!(fx.status(&pool).await, CaseStatus::Draft);
    assert_eq!(approval_effects(&pool, fx.case_id).await, (0, 0, 0));

    body["response_deadline"] = json!(sails_at - TimeDelta::seconds(1));
    let accepted = fx.act(&pool, &fx.owner, "approve", body).await;
    assert_eq!(accepted.status, StatusCode::OK, "{}", accepted.body);
    assert_eq!(approval_effects(&pool, fx.case_id).await, (3, 2, 2));
}
