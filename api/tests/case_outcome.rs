#[allow(dead_code)]
mod common;

use chrono::{DateTime, TimeDelta, Utc};
use common::{SeededCase, call, invite, join, register, seed_case};
use seashift::{
    cases::{AnswerCounts, MoneyOut, OutcomeError, OutcomeSummary, RefundTotals, case_outcome},
    options::deadline::run_due,
};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};

/// Opsi tunda dengan angka simulasi yang mudah dikenali di hasil rekap.
async fn add_simulated_option(
    pool: &PgPool,
    trip: &SeededCase,
    mixed_out: i64,
    all_join_out: i64,
) -> Uuid {
    let departure = Utc::now() + TimeDelta::days(5);
    let option_id = trip
        .add_option(pool, "postpone", Some(departure), "Tunda")
        .await;
    sqlx::query("UPDATE trip_options SET cash_simulation = $2 WHERE id = $1")
        .bind(option_id)
        .bind(json!({"mixed": {"out": mixed_out}, "all_join": {"out": all_join_out}}))
        .execute(pool)
        .await
        .unwrap();
    option_id
}

/// Rina boleh ikut; Budi pulang sebelum tanggal baru, jadi hanya voucher atau refund.
async fn seed_trip_with_two_participants(pool: &PgPool, email: &str) -> SeededCase {
    let seeded = seed_case(pool, email).await;
    let budi_returns = Utc::now().date_naive() + TimeDelta::days(2);
    seeded
        .add_participant(pool, "Rina Putri", "6281200000001", None)
        .await;
    seeded
        .add_participant(pool, "Budi Santoso", "6281200000002", Some(budi_returns))
        .await;
    seeded
}

async fn add_second_trip(pool: &PgPool, first: &SeededCase) -> SeededCase {
    let trip_id: Uuid = sqlx::query_scalar(
        "WITH v AS (
             INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
             SELECT operator_id, 'KM Kedua', 'open_deck', 12, 1.5
             FROM trips WHERE id = $1 RETURNING id),
         t AS (
             INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
             SELECT operator_id, route_id, v.id, departure_at + interval '1 hour'
             FROM trips, v WHERE trips.id = $1 RETURNING id, operator_id)
         INSERT INTO case_trips (case_id, trip_id, operator_id)
         SELECT $2, id, operator_id FROM t RETURNING trip_id",
    )
    .bind(first.trip_id)
    .bind(first.case_id)
    .fetch_one(pool)
    .await
    .unwrap();
    SeededCase { trip_id, ..*first }
}

async fn approve(
    pool: &PgPool,
    cookie: &str,
    decisions: &[(&SeededCase, Uuid)],
    deadline: DateTime<Utc>,
) {
    let path = format!("/api/cases/{}/approve", decisions[0].0.case_id);
    let decisions: Vec<Value> = decisions
        .iter()
        .map(|(trip, option)| json!({"trip_id": trip.trip_id, "trip_option_id": option}))
        .collect();
    let body = json!({"decisions": decisions, "response_deadline": deadline});
    let res = call(pool, "POST", &path, cookie, body).await;
    assert_eq!(res.status, 200, "{}", res.body);
}

async fn choose(pool: &PgPool, case_id: Uuid, name: &str, choice: &str) {
    let body: String = sqlx::query_scalar(
        "SELECT o.body FROM outbox_messages o JOIN participants p ON p.id = o.participant_id
         WHERE o.case_id = $1 AND p.name = $2 AND o.kind = 'initial'",
    )
    .bind(case_id)
    .bind(name)
    .fetch_one(pool)
    .await
    .unwrap();
    let (_, token) = body.split_once("/opsi/").expect("pesan memuat Tautan Opsi");
    let path = format!("/api/opsi/{}/choice", token.trim());
    let res = call(pool, "PUT", &path, "", json!({"choice": choice})).await;
    assert_eq!(res.status, 200, "{}", res.body);
}

#[sqlx::test]
async fn each_operator_sees_only_its_own_outcome(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let deadline = Utc::now() + TimeDelta::hours(48);
    let mut seeded = Vec::new();
    for (email, mixed_out) in [("owner@a.id", 900_000), ("owner@b.id", 300_000)] {
        let owner = register(&pool, email, "Sabang").await;
        let trip = seed_trip_with_two_participants(&pool, email).await;
        let option = add_simulated_option(&pool, &trip, mixed_out, 150_000).await;
        approve(&pool, owner.cookie(), &[(&trip, option)], deadline).await;
        seeded.push(trip);
    }
    let (a, b) = (&seeded[0], &seeded[1]);
    choose(&pool, a.case_id, "Rina Putri", "join").await;
    choose(&pool, a.case_id, "Budi Santoso", "refund").await;
    sqlx::query(
        "UPDATE refund_obligations SET paid_at = now(), paid_by = (SELECT id FROM users WHERE email = 'owner@a.id')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let outcome_a = case_outcome(&pool, a.operator_id, a.case_id).await.unwrap();
    assert_eq!(
        outcome_a.summary,
        OutcomeSummary {
            provisional: false,
            answers: AnswerCounts {
                join: 1,
                refund: 1,
                ..Default::default()
            },
            money: MoneyOut {
                actual_out: 1_150_000,
                simulated_mixed_out: 900_000
            },
            refund: RefundTotals {
                total: 1_000_000,
                paid: 1_000_000
            },
            voucher_total: 0,
        }
    );
    let outcome_b = case_outcome(&pool, b.operator_id, b.case_id).await.unwrap();
    assert_eq!(
        outcome_b.summary,
        OutcomeSummary {
            provisional: true,
            answers: AnswerCounts {
                pending: 2,
                ..Default::default()
            },
            money: MoneyOut {
                actual_out: 0,
                simulated_mixed_out: 300_000
            },
            ..Default::default()
        }
    );

    for (operator_id, case_id) in [(b.operator_id, a.case_id), (a.operator_id, b.case_id)] {
        let result = case_outcome(&pool, operator_id, case_id).await;
        assert!(matches!(result, Err(OutcomeError::NotFound)), "{result:?}");
    }
}

#[sqlx::test]
async fn unapproved_case_has_no_outcome(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    register(&pool, "owner@a.id", "Sabang").await;
    let trip = seed_trip_with_two_participants(&pool, "owner@a.id").await;
    add_simulated_option(&pool, &trip, 900_000, 0).await;

    let result = case_outcome(&pool, trip.operator_id, trip.case_id).await;
    assert!(
        matches!(result, Err(OutcomeError::NotApproved)),
        "{result:?}"
    );
}

#[sqlx::test]
async fn default_choices_are_counted_after_deadline(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let owner = register(&pool, "owner@a.id", "Sabang").await;
    let trip = seed_trip_with_two_participants(&pool, "owner@a.id").await;
    let option = add_simulated_option(&pool, &trip, 900_000, 150_000).await;
    let deadline = Utc::now() + TimeDelta::hours(48);
    approve(&pool, owner.cookie(), &[(&trip, option)], deadline).await;

    run_due(&pool, deadline).await.unwrap();

    let outcome = case_outcome(&pool, trip.operator_id, trip.case_id)
        .await
        .unwrap();
    assert_eq!(
        outcome.summary,
        OutcomeSummary {
            provisional: false,
            answers: AnswerCounts {
                join: 1,
                voucher: 1,
                defaulted: 2,
                ..Default::default()
            },
            money: MoneyOut {
                actual_out: 150_000,
                simulated_mixed_out: 900_000
            },
            refund: RefundTotals::default(),
            voucher_total: 1_100_000,
        }
    );
    assert!(outcome.approved_at >= outcome.opened_at);

    // Bentuk JSON mengikuti skema CaseOutcome di docs/openapi.yml.
    let body = serde_json::to_value(&outcome).unwrap();
    assert_eq!(body["case_id"], json!(trip.case_id));
    assert_eq!(body["answers"]["defaulted"], 2);
    assert_eq!(body["money"]["actual_out"], 150_000);
    assert_eq!(body["refund"]["paid"], 0);
    assert!(body["opened_at"].is_string() && body["approved_at"].is_string());
}

#[sqlx::test]
async fn trip_moved_to_another_case_is_not_counted(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let owner = register(&pool, "owner@a.id", "Sabang").await;
    let kept = seed_trip_with_two_participants(&pool, "owner@a.id").await;
    let moved = add_second_trip(&pool, &kept).await;
    moved
        .add_participant(&pool, "Sari Dewi", "6281200000003", None)
        .await;
    moved
        .add_participant(&pool, "Tono Hadi", "6281200000004", None)
        .await;
    let kept_option = add_simulated_option(&pool, &kept, 900_000, 150_000).await;
    let moved_option = add_simulated_option(&pool, &moved, 400_000, 250_000).await;
    let deadline = Utc::now() + TimeDelta::hours(48);
    let decisions = [(&kept, kept_option), (&moved, moved_option)];
    approve(&pool, owner.cookie(), &decisions, deadline).await;
    choose(&pool, kept.case_id, "Rina Putri", "refund").await;
    choose(&pool, kept.case_id, "Budi Santoso", "voucher").await;
    choose(&pool, kept.case_id, "Sari Dewi", "join").await;
    choose(&pool, kept.case_id, "Tono Hadi", "refund").await;

    let before = case_outcome(&pool, kept.operator_id, kept.case_id)
        .await
        .unwrap();
    assert_eq!(
        before.summary.money,
        MoneyOut {
            actual_out: 2_250_000,
            simulated_mixed_out: 1_300_000
        }
    );

    sqlx::query("UPDATE case_trips SET active = false WHERE case_id = $1 AND trip_id = $2")
        .bind(moved.case_id)
        .bind(moved.trip_id)
        .execute(&pool)
        .await
        .unwrap();

    let after = case_outcome(&pool, kept.operator_id, kept.case_id)
        .await
        .unwrap();
    assert_eq!(
        after.summary,
        OutcomeSummary {
            provisional: false,
            answers: AnswerCounts {
                voucher: 1,
                refund: 1,
                ..Default::default()
            },
            money: MoneyOut {
                actual_out: 1_000_000,
                simulated_mixed_out: 900_000
            },
            refund: RefundTotals {
                total: 1_000_000,
                paid: 0
            },
            voucher_total: 1_100_000,
        }
    );
}

#[sqlx::test]
async fn incomplete_simulation_is_an_error_not_zero(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let owner = register(&pool, "owner@a.id", "Sabang").await;
    let trip = seed_trip_with_two_participants(&pool, "owner@a.id").await;
    let departure = Utc::now() + TimeDelta::days(5);
    let option = trip
        .add_option(&pool, "postpone", Some(departure), "Tunda")
        .await;
    let deadline = Utc::now() + TimeDelta::hours(48);
    approve(&pool, owner.cookie(), &[(&trip, option)], deadline).await;

    let result = case_outcome(&pool, trip.operator_id, trip.case_id).await;
    assert!(matches!(result, Err(OutcomeError::Db(_))), "{result:?}");
}

async fn get_outcome(pool: &PgPool, cookie: &str, case_id: &str) -> common::Reply {
    let path = format!("/api/cases/{case_id}/outcome");
    call(pool, "GET", &path, cookie, Value::Null).await
}

#[sqlx::test]
async fn owner_and_admin_ops_read_the_same_outcome(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let owner = register(&pool, "owner@a.id", "Sabang").await;
    let token = invite(&pool, owner.cookie()).await;
    let admin = join(&pool, &token, "admin@a.id").await;
    let trip = seed_trip_with_two_participants(&pool, "owner@a.id").await;
    let option = add_simulated_option(&pool, &trip, 900_000, 150_000).await;
    let deadline = Utc::now() + TimeDelta::hours(48);
    approve(&pool, owner.cookie(), &[(&trip, option)], deadline).await;
    choose(&pool, trip.case_id, "Rina Putri", "join").await;

    let case_id = trip.case_id.to_string();
    let as_owner = get_outcome(&pool, owner.cookie(), &case_id).await;
    assert_eq!(as_owner.status, 200, "{}", as_owner.body);
    assert_eq!(as_owner.body["case_id"], json!(trip.case_id));
    assert_eq!(as_owner.body["provisional"], true);
    assert_eq!(
        as_owner.body["answers"],
        json!({"join": 1, "voucher": 0, "refund": 0, "pending": 1, "defaulted": 0})
    );
    assert_eq!(
        as_owner.body["money"],
        json!({"actual_out": 150_000, "simulated_mixed_out": 900_000})
    );

    let as_admin = get_outcome(&pool, admin.cookie(), &case_id).await;
    assert_eq!(as_admin.status, 200, "{}", as_admin.body);
    assert_eq!(as_admin.body, as_owner.body);
}

#[sqlx::test]
async fn outcome_of_missing_or_foreign_case_is_404(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let owner_a = register(&pool, "owner@a.id", "Sabang").await;
    let owner_b = register(&pool, "owner@b.id", "Tidung").await;
    let trip = seed_trip_with_two_participants(&pool, "owner@a.id").await;
    let option = add_simulated_option(&pool, &trip, 900_000, 0).await;
    let deadline = Utc::now() + TimeDelta::hours(48);
    approve(&pool, owner_a.cookie(), &[(&trip, option)], deadline).await;

    let foreign = trip.case_id.to_string();
    let missing = Uuid::from_u128(1).to_string();
    for (cookie, case_id) in [
        (owner_b.cookie(), foreign.as_str()),
        (owner_a.cookie(), missing.as_str()),
        (owner_a.cookie(), "bukan-uuid"),
    ] {
        let res = get_outcome(&pool, cookie, case_id).await;
        assert_eq!(res.status, 404, "{case_id}: {}", res.body);
        assert_eq!(res.body["error"]["code"], "not_found");
    }
}

#[sqlx::test]
async fn outcome_of_unapproved_case_is_409(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let owner = register(&pool, "owner@a.id", "Sabang").await;
    let trip = seed_trip_with_two_participants(&pool, "owner@a.id").await;
    add_simulated_option(&pool, &trip, 900_000, 0).await;

    let res = get_outcome(&pool, owner.cookie(), &trip.case_id.to_string()).await;
    assert_eq!(res.status, 409, "{}", res.body);
    assert_eq!(res.body["error"]["code"], "not_approved");
}

#[sqlx::test]
async fn outcome_requires_login(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let res = get_outcome(&pool, "", &Uuid::from_u128(1).to_string()).await;
    assert_eq!(res.status, 401, "{}", res.body);
}
