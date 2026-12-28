mod common;

use axum::http::StatusCode;
use common::{Reply, call, invite, join, register};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};

async fn seed_case(pool: &PgPool, owner_email: &str) -> (Uuid, Uuid, Uuid) {
    sqlx::query_as(
        "WITH u AS (SELECT operator_id AS op FROM users WHERE email = $1),
         v AS (INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
               SELECT op, 'KM Weh', 'open_deck', 12, 1.5 FROM u RETURNING id),
         r AS (INSERT INTO routes (operator_id, name, destination_ids)
               SELECT op, 'Rubiah', ARRAY[gen_random_uuid()] FROM u RETURNING id),
         t AS (INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
               SELECT op, r.id, v.id, now() + interval '1 day' FROM u, r, v RETURNING id),
         p AS (INSERT INTO participants (operator_id, trip_id, name, whatsapp, amount_paid, return_date)
               SELECT op, t.id, n.name, n.wa, 1000000, n.pulang
               FROM u, t, (VALUES ('Rina Putri', '6281200000001', NULL::date),
                                  ('Budi Santoso', '6281200000002', current_date + 2)) AS n(name, wa, pulang)),
         g AS (INSERT INTO triggers (operator_id, kind)
               SELECT op, 'storm_simulation' FROM u RETURNING id),
         c AS (INSERT INTO cases (operator_id, trigger_id) SELECT op, g.id FROM u, g RETURNING id),
         ct AS (INSERT INTO case_trips (case_id, trip_id, operator_id)
                SELECT c.id, t.id, op FROM u, c, t),
         o AS (INSERT INTO trip_options (operator_id, case_id, trip_id, kind, new_departure_at, cash_simulation, summary)
               SELECT op, c.id, t.id, 'postpone', now() + interval '5 days', '{}', 'Tunda' FROM u, c, t RETURNING id)
         SELECT c.id, t.id, o.id FROM c, t, o",
    )
    .bind(owner_email)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn approved_case(pool: &PgPool, email: &str, operator_name: &str) -> (String, Uuid) {
    seashift::session::migrate(pool).await.unwrap();
    let owner = register(pool, email, operator_name).await;
    let (case_id, trip_id, option_id) = seed_case(pool, email).await;
    let body = json!({
        "decisions": [{"trip_id": trip_id, "trip_option_id": option_id}],
        "response_deadline": "2099-01-01T00:00:00+07:00",
        "message_template": "Halo {nama}, trip kamu ditunda."
    });
    let path = format!("/api/cases/{case_id}/approve");
    let res = call(pool, "POST", &path, owner.cookie(), body).await;
    assert_eq!(res.body["status"], "awaiting_responses");
    (owner.cookie().to_string(), case_id)
}

async fn token_of(pool: &PgPool, case_id: Uuid, name: &str) -> String {
    let body: String = sqlx::query_scalar(
        "SELECT o.body FROM outbox_messages o JOIN participants p ON p.id = o.participant_id
         WHERE o.case_id = $1 AND p.name = $2",
    )
    .bind(case_id)
    .bind(name)
    .fetch_one(pool)
    .await
    .unwrap();
    let (_, rest) = body.split_once("/opsi/").expect("pesan memuat Tautan Opsi");
    rest.split_whitespace().next().unwrap().to_string()
}

#[sqlx::test]
async fn link_shows_only_own_data(pool: PgPool) {
    let (_, case_id) = approved_case(&pool, "owner@a.id", "Sabang A").await;
    let token = token_of(&pool, case_id, "Rina Putri").await;

    let res = call(&pool, "GET", &format!("/api/opsi/{token}"), "", Value::Null).await;

    assert_eq!(res.status, StatusCode::OK);
    let mut fields: Vec<&String> = res.body.as_object().unwrap().keys().collect();
    fields.sort();
    assert_eq!(
        fields,
        [
            "allowed_choices",
            "current_choice",
            "deadline",
            "decision",
            "first_name",
            "is_default",
            "refund_amount",
            "voucher_amount"
        ]
    );
    assert_eq!(res.body["first_name"], "Rina");
    assert_eq!(res.body["decision"]["kind"], "postpone");
    assert_eq!(res.body["refund_amount"], 1_000_000);
    assert_eq!(res.body["voucher_amount"], 1_100_000);
    assert_eq!(
        res.body["allowed_choices"],
        json!(["join", "voucher", "refund"])
    );
    assert_eq!(res.body["current_choice"], Value::Null);
    assert_eq!(res.body["is_default"], false);
}
async fn choose(pool: &PgPool, token: &str, choice: &str) -> Reply {
    let path = format!("/api/opsi/{token}/choice");
    call(pool, "PUT", &path, "", json!({"choice": choice})).await
}

async fn list(pool: &PgPool, cookie: &str, path: &str) -> Vec<Value> {
    let res = call(pool, "GET", path, cookie, Value::Null).await;
    assert_eq!(res.status, StatusCode::OK, "{path}");
    res.body.as_array().unwrap().clone()
}

#[sqlx::test]
async fn changing_choice_replaces_money_records(pool: PgPool) {
    let (owner, case_id) = approved_case(&pool, "owner@a.id", "Sabang A").await;
    let token = token_of(&pool, case_id, "Rina Putri").await;

    assert_eq!(choose(&pool, &token, "refund").await.status, StatusCode::OK);
    let refunds = list(&pool, &owner, "/api/refund-obligations").await;
    assert_eq!(refunds.len(), 1);
    assert_eq!(refunds[0]["amount"], 1_000_000);
    assert_eq!(refunds[0]["participant_name"], "Rina Putri");

    assert_eq!(
        choose(&pool, &token, "voucher").await.status,
        StatusCode::OK
    );
    assert!(
        list(&pool, &owner, "/api/refund-obligations")
            .await
            .is_empty()
    );
    let vouchers = list(&pool, &owner, "/api/vouchers").await;
    assert_eq!(vouchers.len(), 1);
    assert_eq!(vouchers[0]["amount"], 1_100_000);
    // Tenggat 1 Januari 2099 WIB ditambah 180 hari.
    assert_eq!(vouchers[0]["valid_until"], "2099-06-30");
    assert!(vouchers[0]["code"].as_str().unwrap().starts_with("SS-"));

    assert_eq!(choose(&pool, &token, "join").await.status, StatusCode::OK);
    assert!(
        list(&pool, &owner, "/api/refund-obligations")
            .await
            .is_empty()
    );
    assert!(list(&pool, &owner, "/api/vouchers").await.is_empty());
    let view = call(&pool, "GET", &format!("/api/opsi/{token}"), "", Value::Null).await;
    assert_eq!(view.body["current_choice"], "join");
    assert_eq!(view.body["is_default"], false);
}

#[sqlx::test]
async fn unavailable_choices_are_refused(pool: PgPool) {
    let (_, case_id) = approved_case(&pool, "owner@a.id", "Sabang A").await;
    // Budi pulang sebelum tanggal baru, jadi tidak bisa ikut.
    let token = token_of(&pool, case_id, "Budi Santoso").await;
    let path = format!("/api/opsi/{token}");
    let view = call(&pool, "GET", &path, "", Value::Null).await;
    assert_eq!(view.body["allowed_choices"], json!(["voucher", "refund"]));

    let join = choose(&pool, &token, "join").await;
    assert_eq!(join.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(join.body["error"]["code"], "invalid_choice");
    let unknown = choose(&pool, &token, "gratis").await;
    assert_eq!(unknown.status, StatusCode::UNPROCESSABLE_ENTITY);
    let amount = json!({"choice": "refund", "refund_amount": 9_000_000});
    let res = call(&pool, "PUT", &format!("{path}/choice"), "", amount).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    let view = call(&pool, "GET", &path, "", Value::Null).await;
    assert_eq!(view.body["current_choice"], Value::Null);
}

#[sqlx::test]
async fn deadline_closes_choice_but_not_view(pool: PgPool) {
    let (_, case_id) = approved_case(&pool, "owner@a.id", "Sabang A").await;
    let token = token_of(&pool, case_id, "Rina Putri").await;
    choose(&pool, &token, "refund").await;
    sqlx::query("UPDATE option_links SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();

    let late = choose(&pool, &token, "voucher").await;
    assert_eq!(late.status, StatusCode::GONE);
    let view = call(&pool, "GET", &format!("/api/opsi/{token}"), "", Value::Null).await;
    assert_eq!(view.status, StatusCode::OK);
    assert_eq!(view.body["current_choice"], "refund");
    assert_eq!(view.body["is_default"], false);
}

#[sqlx::test]
async fn paid_refund_locks_choice(pool: PgPool) {
    let (owner, case_id) = approved_case(&pool, "owner@a.id", "Sabang A").await;
    let invite = invite(&pool, &owner).await;
    let admin = join(&pool, &invite, "admin@a.id").await;
    let token = token_of(&pool, case_id, "Rina Putri").await;
    choose(&pool, &token, "refund").await;
    let refunds = list(&pool, &owner, "/api/refund-obligations").await;
    let path = format!(
        "/api/refund-obligations/{}/paid",
        refunds[0]["id"].as_str().unwrap()
    );

    let denied = call(&pool, "POST", &path, admin.cookie(), Value::Null).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    let first = call(&pool, "POST", &path, &owner, Value::Null).await;
    let again = call(&pool, "POST", &path, &owner, Value::Null).await;
    assert_eq!(first.status, StatusCode::OK);
    assert_eq!(first.body["paid_at"], again.body["paid_at"]);

    let change = choose(&pool, &token, "voucher").await;
    assert_eq!(change.status, StatusCode::CONFLICT);
    assert!(list(&pool, &owner, "/api/vouchers").await.is_empty());
    let refunds = list(&pool, &owner, "/api/refund-obligations").await;
    assert!(refunds[0]["paid_at"].is_string());
}

#[sqlx::test]
async fn outbox_has_one_message_each_and_marks_sent(pool: PgPool) {
    let (owner, case_id) = approved_case(&pool, "owner@a.id", "Sabang A").await;
    let path = format!("/api/outbox?case_id={case_id}");
    let messages = list(&pool, &owner, &path).await;

    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["participant_name"], "Budi Santoso");
    assert_eq!(messages[0]["kind"], "initial");
    assert_eq!(messages[0]["sent_at"], Value::Null);
    assert_eq!(messages[0]["choice"], Value::Null);
    assert_eq!(messages[0]["chosen_at"], Value::Null);
    assert_eq!(messages[0]["is_default"], false);
    let body = messages[0]["body"].as_str().unwrap();
    assert!(body.starts_with("Halo Budi, trip kamu ditunda."), "{body}");
    assert!(body.contains("sebelum 01-01-2099 00:00 WIB"), "{body}");
    let wa_url = messages[0]["wa_url"].as_str().unwrap();
    assert!(
        wa_url.starts_with("https://wa.me/6281200000002?text=Halo%20Budi"),
        "{wa_url}"
    );

    let id = messages[0]["id"].as_str().unwrap();
    let sent = call(
        &pool,
        "POST",
        &format!("/api/outbox/{id}/sent"),
        &owner,
        Value::Null,
    )
    .await;
    assert_eq!(sent.status, StatusCode::OK);
    let messages = list(&pool, &owner, &path).await;
    // Yang belum terkirim tampil lebih dulu.
    assert_eq!(messages[0]["participant_name"], "Rina Putri");
    assert!(messages[1]["sent_at"].is_string());
}

#[sqlx::test]
async fn outbox_includes_participant_choice_for_unanswered_and_chosen(pool: PgPool) {
    let (owner, case_id) = approved_case(&pool, "owner@a.id", "Sabang A").await;
    let rina_token = token_of(&pool, case_id, "Rina Putri").await;
    assert_eq!(
        choose(&pool, &rina_token, "refund").await.status,
        StatusCode::OK
    );

    for path in [
        format!("/api/outbox?case_id={case_id}"),
        "/api/outbox".into(),
    ] {
        let messages = list(&pool, &owner, &path).await;
        assert_eq!(messages.len(), 2, "{path}");

        let budi = messages
            .iter()
            .find(|m| m["participant_name"] == "Budi Santoso")
            .expect("pesan Budi ada");
        assert_eq!(budi["choice"], Value::Null, "{path}");
        assert_eq!(budi["chosen_at"], Value::Null, "{path}");
        assert_eq!(budi["is_default"], false, "{path}");

        let rina = messages
            .iter()
            .find(|m| m["participant_name"] == "Rina Putri")
            .expect("pesan Rina ada");
        assert_eq!(rina["choice"], "refund", "{path}");
        assert!(rina["chosen_at"].is_string(), "{path}");
        assert_eq!(rina["is_default"], false, "{path}");
    }
}

#[sqlx::test]
async fn links_do_not_leak_between_operators(pool: PgPool) {
    let (owner_a, case_a) = approved_case(&pool, "owner@a.id", "Sabang A").await;
    let (owner_b, case_b) = approved_case(&pool, "owner@b.id", "Sabang B").await;
    let token_a = token_of(&pool, case_a, "Rina Putri").await;
    let token_b = token_of(&pool, case_b, "Rina Putri").await;
    choose(&pool, &token_a, "refund").await;

    // Pilihan lewat token A tidak menyentuh Operator B.
    let view_b = call(
        &pool,
        "GET",
        &format!("/api/opsi/{token_b}"),
        "",
        Value::Null,
    )
    .await;
    assert_eq!(view_b.body["current_choice"], Value::Null);
    assert!(
        list(&pool, &owner_b, "/api/refund-obligations")
            .await
            .is_empty()
    );

    // Owner B tidak bisa melihat atau menandai data Operator A.
    assert!(
        list(&pool, &owner_b, &format!("/api/outbox?case_id={case_a}"))
            .await
            .is_empty()
    );
    let outbox_b = list(&pool, &owner_b, "/api/outbox").await;
    assert_eq!(outbox_b.len(), 2);
    for msg in &outbox_b {
        assert_eq!(msg["choice"], Value::Null);
        assert_eq!(msg["chosen_at"], Value::Null);
        assert_eq!(msg["is_default"], false);
    }
    let refund = &list(&pool, &owner_a, "/api/refund-obligations").await[0]["id"];
    let message = &list(&pool, &owner_a, "/api/outbox").await[0]["id"];
    for path in [
        format!("/api/refund-obligations/{}/paid", refund.as_str().unwrap()),
        format!("/api/outbox/{}/sent", message.as_str().unwrap()),
    ] {
        let res = call(&pool, "POST", &path, &owner_b, Value::Null).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{path}");
    }

    let unknown = call(&pool, "GET", "/api/opsi/token-asal", "", Value::Null).await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    let anonymous = call(&pool, "GET", "/api/outbox", "", Value::Null).await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    let raw_token_stored: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM option_links WHERE token_hash = $1)")
            .bind(&token_a)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(!raw_token_stored);
}
