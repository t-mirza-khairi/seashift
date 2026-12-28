#[allow(dead_code)]
mod common;

use std::{sync::Arc, time::Duration};

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use chrono::{DateTime, TimeDelta, Utc};
use common::{call, register};
use seashift::{
    clock::{Clock, FakeClock},
    deadline::{run_due, run_worker},
    trace::{CaseStatus, TraceEvent, TraceHub},
};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};
use tower::ServiceExt;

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

async fn approved_case(pool: &PgPool, deadline: DateTime<Utc>) -> Uuid {
    approved_case_for(pool, "owner@a.id", deadline).await
}

async fn approved_case_with_owner(
    pool: &PgPool,
    email: &str,
    deadline: DateTime<Utc>,
) -> (String, Uuid) {
    seashift::session::migrate(pool).await.unwrap();
    let owner = register(pool, email, "Sabang").await;
    let (case_id, trip_id, option_id) = seed_case(pool, email).await;
    let body = json!({
        "decisions": [{"trip_id": trip_id, "trip_option_id": option_id}],
        "response_deadline": deadline,
    });
    let path = format!("/api/cases/{case_id}/approve");
    let res = call(pool, "POST", &path, owner.cookie(), body).await;
    assert_eq!(res.status, StatusCode::OK);
    (owner.cookie().to_string(), case_id)
}

async fn approved_case_for(pool: &PgPool, email: &str, deadline: DateTime<Utc>) -> Uuid {
    approved_case_with_owner(pool, email, deadline).await.1
}

/// Nama Peserta, isi pesan awal, dan isi pengingatnya.
async fn reminders(pool: &PgPool) -> Vec<(String, String, String)> {
    sqlx::query_as(
        "SELECT p.name, i.body, r.body
         FROM outbox_messages r
         JOIN outbox_messages i ON i.case_id = r.case_id
              AND i.participant_id = r.participant_id AND i.kind = 'initial'
         JOIN participants p ON p.id = r.participant_id
         WHERE r.kind = 'reminder'",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn reminder_goes_once_to_unanswered_participants(pool: PgPool) {
    let clock = FakeClock::new(Utc::now());
    approved_case(&pool, clock.now() + TimeDelta::hours(48)).await;
    sqlx::query(
        "UPDATE option_links SET choice = 'join', chosen_at = now()
         WHERE participant_id = (SELECT id FROM participants WHERE name = 'Rina Putri')",
    )
    .execute(&pool)
    .await
    .unwrap();

    clock.advance(TimeDelta::hours(35));
    run_due(&pool, clock.now()).await.unwrap();
    assert!(reminders(&pool).await.is_empty());

    clock.advance(TimeDelta::hours(1));
    run_due(&pool, clock.now()).await.unwrap();
    run_due(&pool, clock.now()).await.unwrap();

    let sent = reminders(&pool).await;
    assert_eq!(sent.len(), 1);
    let (name, initial, reminder) = &sent[0];
    assert_eq!(name, "Budi Santoso");
    assert!(reminder.starts_with("Pengingat"), "{reminder}");
    assert!(reminder.ends_with(initial.as_str()), "{reminder}");
}

#[sqlx::test]
async fn short_deadline_gets_no_reminder(pool: PgPool) {
    let clock = FakeClock::new(Utc::now());
    approved_case(&pool, clock.now() + TimeDelta::hours(6)).await;

    clock.advance(TimeDelta::hours(1));
    run_due(&pool, clock.now()).await.unwrap();

    assert!(reminders(&pool).await.is_empty());
}

#[sqlx::test]
async fn trip_moved_to_new_case_gets_no_reminder(pool: PgPool) {
    let clock = FakeClock::new(Utc::now());
    let case_id = approved_case(&pool, clock.now() + TimeDelta::hours(48)).await;
    sqlx::query("UPDATE case_trips SET active = false WHERE case_id = $1")
        .bind(case_id)
        .execute(&pool)
        .await
        .unwrap();

    clock.advance(TimeDelta::hours(36));
    run_due(&pool, clock.now()).await.unwrap();

    assert!(reminders(&pool).await.is_empty());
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

async fn choose(pool: &PgPool, token: &str, choice: &str) -> StatusCode {
    let path = format!("/api/opsi/{token}/choice");
    let res = call(pool, "PUT", &path, "", json!({"choice": choice})).await;
    res.status
}

async fn case_status(pool: &PgPool, case_id: Uuid) -> String {
    sqlx::query_scalar("SELECT status FROM cases WHERE id = $1")
        .bind(case_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Per Peserta: nama, pilihan, apakah Pilihan Bawaan, jumlah refund, jumlah Voucher.
async fn outcomes(pool: &PgPool, case_id: Uuid) -> Vec<(String, Option<String>, bool, i64, i64)> {
    sqlx::query_as(
        "SELECT p.name, l.choice, l.is_default,
                (SELECT count(*) FROM refund_obligations r
                 WHERE r.case_id = l.case_id AND r.participant_id = l.participant_id),
                (SELECT count(*) FROM vouchers v
                 WHERE v.case_id = l.case_id AND v.participant_id = l.participant_id)
         FROM option_links l JOIN participants p ON p.id = l.participant_id
         WHERE l.case_id = $1 ORDER BY p.name",
    )
    .bind(case_id)
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn deadline_applies_default_choice_and_finishes_case(pool: PgPool) {
    let clock = FakeClock::new(Utc::now());
    let case_id = approved_case(&pool, clock.now() + TimeDelta::hours(48)).await;
    let rina = token_of(&pool, case_id, "Rina Putri").await;
    let budi = token_of(&pool, case_id, "Budi Santoso").await;
    assert_eq!(choose(&pool, &rina, "refund").await, StatusCode::OK);

    clock.advance(TimeDelta::hours(47));
    run_due(&pool, clock.now()).await.unwrap();
    assert_eq!(case_status(&pool, case_id).await, "awaiting_responses");

    clock.advance(TimeDelta::hours(1));
    run_due(&pool, clock.now()).await.unwrap();
    run_due(&pool, clock.now()).await.unwrap();

    assert_eq!(case_status(&pool, case_id).await, "done");
    // Budi pulang sebelum tanggal baru, jadi Pilihan Bawaannya voucher.
    let expected = [
        ("Budi Santoso".into(), Some("voucher".into()), true, 0, 1),
        ("Rina Putri".into(), Some("refund".into()), false, 1, 0),
    ];
    assert_eq!(outcomes(&pool, case_id).await, expected);
    assert_eq!(choose(&pool, &budi, "refund").await, StatusCode::GONE);
    assert_eq!(outcomes(&pool, case_id).await, expected);

    let rina_view = call(&pool, "GET", &format!("/api/opsi/{rina}"), "", Value::Null).await;
    assert_eq!(rina_view.status, StatusCode::OK);
    assert_eq!(rina_view.body["current_choice"], "refund");
    assert_eq!(rina_view.body["is_default"], false);

    let budi_view = call(&pool, "GET", &format!("/api/opsi/{budi}"), "", Value::Null).await;
    assert_eq!(budi_view.status, StatusCode::OK);
    assert_eq!(budi_view.body["current_choice"], "voucher");
    assert_eq!(budi_view.body["is_default"], true);
}

#[sqlx::test]
async fn deadline_passed_while_server_down_is_handled_after_restart(pool: PgPool) {
    let clock = FakeClock::new(Utc::now());
    let case_id = approved_case(&pool, clock.now() + TimeDelta::hours(48)).await;

    clock.advance(TimeDelta::hours(72));
    let options = pool.connect_options().as_ref().clone();
    let restarted = PgPool::connect_with(options).await.unwrap();
    run_due(&restarted, clock.now()).await.unwrap();
    restarted.close().await;

    assert_eq!(case_status(&pool, case_id).await, "done");
    let expected = [
        ("Budi Santoso".into(), Some("voucher".into()), true, 0, 1),
        ("Rina Putri".into(), Some("join".into()), true, 0, 0),
    ];
    assert_eq!(outcomes(&pool, case_id).await, expected);
    assert!(reminders(&pool).await.is_empty());
}

#[sqlx::test]
async fn deadline_of_one_operator_leaves_the_other_alone(pool: PgPool) {
    let clock = FakeClock::new(Utc::now());
    let soon = clock.now() + TimeDelta::hours(48);
    let later = clock.now() + TimeDelta::hours(96);
    let case_a = approved_case_for(&pool, "owner@a.id", soon).await;
    let case_b = approved_case_for(&pool, "owner@b.id", later).await;

    clock.advance(TimeDelta::hours(48));
    run_due(&pool, clock.now()).await.unwrap();

    assert_eq!(case_status(&pool, case_a).await, "done");
    assert_eq!(case_status(&pool, case_b).await, "awaiting_responses");
    for (name, choice, is_default, refunds, vouchers) in outcomes(&pool, case_b).await {
        assert_eq!((choice, is_default), (None, false), "{name}");
        assert_eq!((refunds, vouchers), (0, 0), "{name}");
    }
}

#[sqlx::test]
async fn moved_trip_gets_no_default_choice(pool: PgPool) {
    let clock = FakeClock::new(Utc::now());
    let case_id = approved_case(&pool, clock.now() + TimeDelta::hours(48)).await;
    sqlx::query("UPDATE case_trips SET active = false WHERE case_id = $1")
        .bind(case_id)
        .execute(&pool)
        .await
        .unwrap();

    clock.advance(TimeDelta::hours(48));
    run_due(&pool, clock.now()).await.unwrap();

    assert_eq!(case_status(&pool, case_id).await, "done");
    let expected = [
        ("Budi Santoso".into(), None, false, 0, 0),
        ("Rina Putri".into(), None, false, 0, 0),
    ];
    assert_eq!(outcomes(&pool, case_id).await, expected);
}

#[sqlx::test]
async fn link_closes_at_deadline_before_worker_runs(pool: PgPool) {
    let clock = FakeClock::new(Utc::now());
    let case_id = approved_case(&pool, clock.now() + TimeDelta::hours(48)).await;
    let token = token_of(&pool, case_id, "Rina Putri").await;
    let app = seashift::app_with_clock(pool.clone(), TraceHub::new(), Arc::new(clock.clone()));
    let request = |choice: &str| {
        Request::put(format!("/api/opsi/{token}/choice"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({"choice": choice}).to_string()))
            .unwrap()
    };

    let early = app.clone().oneshot(request("refund")).await.unwrap();
    assert_eq!(early.status(), StatusCode::OK);
    clock.advance(TimeDelta::hours(48));
    let late = app.oneshot(request("voucher")).await.unwrap();

    assert_eq!(late.status(), StatusCode::GONE);
}

#[sqlx::test]
async fn worker_closes_case_and_publishes_done(pool: PgPool) {
    let clock = FakeClock::new(Utc::now());
    let case_id = approved_case(&pool, clock.now() + TimeDelta::hours(48)).await;
    let operator_id: Uuid = sqlx::query_scalar("SELECT operator_id FROM cases WHERE id = $1")
        .bind(case_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let hub = TraceHub::new();
    let mut events = hub.subscribe(operator_id, case_id);
    let period = Duration::from_millis(20);
    let worker = tokio::spawn(run_worker(pool, hub, Arc::new(clock.clone()), period));

    clock.advance(TimeDelta::hours(48));
    let event = tokio::time::timeout(Duration::from_secs(10), events.recv()).await;
    worker.abort();

    let Ok(Ok(TraceEvent::Status(event))) = event else {
        panic!("status Selesai tidak dikirim: {event:?}");
    };
    assert_eq!((event.case_id, event.status), (case_id, CaseStatus::Done));
}

#[sqlx::test]
async fn outbox_reflects_reminder_and_default_choice_after_deadline(pool: PgPool) {
    let clock = FakeClock::new(Utc::now());
    let (owner, case_id) =
        approved_case_with_owner(&pool, "owner@a.id", clock.now() + TimeDelta::hours(48)).await;
    let rina = token_of(&pool, case_id, "Rina Putri").await;
    assert_eq!(choose(&pool, &rina, "refund").await, StatusCode::OK);

    // 12 jam sebelum tenggat: Pengingat dibuat untuk Budi yang belum menjawab.
    clock.advance(TimeDelta::hours(36));
    run_due(&pool, clock.now()).await.unwrap();

    let outbox_path = format!("/api/outbox?case_id={case_id}");
    let before = call(&pool, "GET", &outbox_path, &owner, Value::Null).await;
    assert_eq!(before.status, StatusCode::OK);
    let before_msgs = before.body.as_array().unwrap();
    assert_eq!(before_msgs.len(), 3);
    let budi_before: Vec<&Value> = before_msgs
        .iter()
        .filter(|m| m["participant_name"] == "Budi Santoso")
        .collect();
    assert_eq!(budi_before.len(), 2);
    for msg in budi_before {
        assert_eq!(msg["choice"], Value::Null);
        assert_eq!(msg["chosen_at"], Value::Null);
        assert_eq!(msg["is_default"], false);
    }

    // Lewat tenggat: Budi otomatis mendapat Pilihan Bawaan (voucher).
    clock.advance(TimeDelta::hours(12));
    run_due(&pool, clock.now()).await.unwrap();

    for path in [outbox_path, "/api/outbox".into()] {
        let res = call(&pool, "GET", &path, &owner, Value::Null).await;
        assert_eq!(res.status, StatusCode::OK, "{path}");
        let msgs = res.body.as_array().unwrap();
        assert_eq!(msgs.len(), 3, "{path}");

        let budi: Vec<&Value> = msgs
            .iter()
            .filter(|m| m["participant_name"] == "Budi Santoso")
            .collect();
        assert_eq!(budi.len(), 2, "{path}");
        let mut kinds: Vec<&str> = budi.iter().map(|m| m["kind"].as_str().unwrap()).collect();
        kinds.sort();
        assert_eq!(kinds, ["initial", "reminder"], "{path}");
        for msg in &budi {
            assert_eq!(msg["choice"], "voucher", "{path}");
            assert!(msg["chosen_at"].is_string(), "{path}");
            assert_eq!(msg["is_default"], true, "{path}");
        }
        assert_eq!(budi[0]["chosen_at"], budi[1]["chosen_at"], "{path}");

        let rina_msg = msgs
            .iter()
            .find(|m| m["participant_name"] == "Rina Putri")
            .expect("pesan Rina ada");
        assert_eq!(rina_msg["choice"], "refund", "{path}");
        assert!(rina_msg["chosen_at"].is_string(), "{path}");
        assert_eq!(rina_msg["is_default"], false, "{path}");
    }

    // Detail Kasus memakai skema OutboxMessage yang sama.
    let detail = call(
        &pool,
        "GET",
        &format!("/api/cases/{case_id}"),
        &owner,
        Value::Null,
    )
    .await;
    assert_eq!(detail.status, StatusCode::OK);
    let detail_msgs = detail.body["messages"].as_array().unwrap();
    assert_eq!(detail_msgs.len(), 3);
    assert!(detail_msgs.iter().any(|m| {
        m["participant_name"] == "Budi Santoso"
            && m["kind"] == "reminder"
            && m["choice"] == "voucher"
            && m["is_default"] == true
            && m["chosen_at"].is_string()
    }));
}
