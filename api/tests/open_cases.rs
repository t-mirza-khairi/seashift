use std::{sync::Arc, time::Duration};

use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use seashift::approval::{ApproveInput, Decision, approve, submit};
use seashift::cases::{
    CaseStatus, SnapshotCases, open_case_for_simulation, open_cases_for_snapshot,
};
use seashift::clock::FakeClock;
use seashift::agent::llm::{LlmMessage, LlmResponse, ScriptedLlm, SharedLlm, ToolCall};
use seashift::agent::runner::CaseRunner;
use seashift::session::SessionUser;
use seashift::tenant::Role;
use seashift::agent::trace::TraceHub;
use seashift::weather::{FixtureSource, Warning, poll};
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction, types::Uuid};
use tokio::task::JoinHandle;

const SABANG: &str = "Perairan Sabang Banda Aceh";

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 1, 10, 0, 0, 0).unwrap()
}

async fn seed_operator(pool: &PgPool, name: &str, max_wave_m: f64) -> (Uuid, Uuid, Uuid) {
    let op_id: Uuid = sqlx::query_scalar("INSERT INTO operators (name) VALUES ($1) RETURNING id")
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap();
    let vessel_id: Uuid = sqlx::query_scalar(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
         VALUES ($1, 'KM Weh', 'open_deck', 12, $2::numeric) RETURNING id",
    )
    .bind(op_id)
    .bind(max_wave_m)
    .fetch_one(pool)
    .await
    .unwrap();
    let dest_id: Uuid = sqlx::query_scalar(
        "INSERT INTO destinations (operator_id, name, sea_area_code)
         VALUES ($1, 'Pulau Rubiah', 'P.A.04') RETURNING id",
    )
    .bind(op_id)
    .fetch_one(pool)
    .await
    .unwrap();
    let route_id: Uuid = sqlx::query_scalar(
        "INSERT INTO routes (operator_id, name, destination_ids)
         VALUES ($1, 'Rubiah', $2) RETURNING id",
    )
    .bind(op_id)
    .bind(vec![dest_id])
    .fetch_one(pool)
    .await
    .unwrap();
    (op_id, route_id, vessel_id)
}

async fn add_trip(pool: &PgPool, op_id: Uuid, route_id: Uuid, vessel_id: Uuid, hours: i64) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(op_id)
    .bind(route_id)
    .bind(vessel_id)
    .bind(now() + TimeDelta::hours(hours))
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn seed_snapshot_window(
    pool: &PgPool,
    category: &str,
    from_wib: &str,
    until_wib: &str,
) -> Uuid {
    let warning = std::collections::HashMap::from([(
        category,
        vec![json!({ "code": "P.A.04", "id": SABANG })],
    )]);
    let raw = json!({
        "regions": {
            "Aceh": {
                "valid_from": from_wib,
                "valid_until": until_wib,
                "time_zone": "WIB",
                "warning": warning
            }
        }
    });
    poll(pool, &FixtureSource(Ok(raw)))
        .await
        .unwrap()
        .unwrap()
        .id
}

async fn seed_bmkg_snapshot(pool: &PgPool, category: &str) -> Uuid {
    seed_snapshot_window(pool, category, "2027-01-10T07:00", "2027-01-13T07:00").await
}

async fn seed_owner_and_policy(pool: &PgPool, op_id: Uuid, email: &str) -> SessionUser {
    sqlx::query("INSERT INTO cancellation_policies (operator_id) VALUES ($1)")
        .bind(op_id)
        .execute(pool)
        .await
        .unwrap();
    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (operator_id, email, password_hash, role)
         VALUES ($1, $2, 'hash', 'owner') RETURNING id",
    )
    .bind(op_id)
    .bind(email)
    .fetch_one(pool)
    .await
    .unwrap();
    SessionUser {
        user_id,
        operator_id: op_id,
        role: Role::Owner,
        session_version: 1,
    }
}

async fn add_cancel_option(pool: &PgPool, op_id: Uuid, case_id: Uuid, trip_id: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO trip_options (operator_id, case_id, trip_id, kind, cash_simulation, summary)
         VALUES ($1, $2, $3, 'cancel', '{}', 'Batal') RETURNING id",
    )
    .bind(op_id)
    .bind(case_id)
    .bind(trip_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn run_trigger_redraft(
    pool: &PgPool,
    llm: ScriptedLlm,
    op_id: Uuid,
    case_id: Uuid,
) -> CaseStatus {
    let runner = CaseRunner::with_clock(
        pool.clone(),
        Some(SharedLlm::new(llm)),
        TraceHub::new(),
        Arc::new(FakeClock::new(now())),
    );
    runner.enqueue_case(op_id, case_id, true);
    runner.wait_idle().await;
    sqlx::query_scalar("SELECT status FROM cases WHERE operator_id = $1 AND id = $2")
        .bind(op_id)
        .bind(case_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn two_operators_get_separate_cases_and_two_trips_share_one_case(pool: PgPool) {
    let (op_a, route_a, vessel_a) = seed_operator(&pool, "Sabang A", 1.5).await;
    let t_a1 = add_trip(&pool, op_a, route_a, vessel_a, 12).await;
    let t_a2 = add_trip(&pool, op_a, route_a, vessel_a, 24).await;

    let (op_b, route_b, vessel_b) = seed_operator(&pool, "Sabang B", 2.0).await;
    let t_b1 = add_trip(&pool, op_b, route_b, vessel_b, 18).await;

    let (op_c, route_c, vessel_c) = seed_operator(&pool, "Sabang C", 2.5).await;
    let _t_c1 = add_trip(&pool, op_c, route_c, vessel_c, 12).await;

    let snapshot_id = seed_bmkg_snapshot(&pool, "sedang").await;
    let opened = open_cases_for_snapshot(&pool, snapshot_id, now())
        .await
        .unwrap()
        .opened;

    assert_eq!(opened.len(), 2);
    let case_a = opened
        .iter()
        .find(|c| c.operator_id == op_a)
        .expect("Kasus Operator A");
    let case_b = opened
        .iter()
        .find(|c| c.operator_id == op_b)
        .expect("Kasus Operator B");
    assert_eq!(case_a.status, CaseStatus::Draft);
    assert_eq!(case_a.trip_ids, vec![t_a1, t_a2]);
    assert_eq!(case_b.status, CaseStatus::Draft);
    assert_eq!(case_b.trip_ids, vec![t_b1]);
    assert_ne!(case_a.id, case_b.id);
}

#[sqlx::test]
async fn trip_stays_in_one_active_case_and_same_snapshot_is_idempotent(pool: PgPool) {
    let (op_a, route_a, vessel_a) = seed_operator(&pool, "Sabang A", 1.5).await;
    let owner = seed_owner_and_policy(&pool, op_a, "owner@idempotent.id").await;
    let t1 = add_trip(&pool, op_a, route_a, vessel_a, 12).await;

    let snap1 = seed_bmkg_snapshot(&pool, "sedang").await;
    let first = open_cases_for_snapshot(&pool, snap1, now()).await.unwrap().opened;
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].trip_ids, vec![t1]);
    assert!(!first[0].updated);
    assert_eq!(
        open_cases_for_snapshot(&pool, snap1, now()).await.unwrap(),
        SnapshotCases::default()
    );

    let opt1 = add_cancel_option(&pool, op_a, first[0].id, t1).await;
    approve(
        &pool,
        owner,
        first[0].id,
        &ApproveInput {
            decisions: vec![Decision {
                trip_id: t1,
                trip_option_id: opt1,
            }],
            response_deadline: now() + TimeDelta::hours(24),
            message_template: None,
        },
        now(),
    )
    .await
    .unwrap();

    let t2 = add_trip(&pool, op_a, route_a, vessel_a, 24).await;
    let snap2 = seed_bmkg_snapshot(&pool, "tinggi").await;
    let second = open_cases_for_snapshot(&pool, snap2, now()).await.unwrap().opened;
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].trip_ids, vec![t2]);
    assert!(!second[0].updated);

    let opt2 = add_cancel_option(&pool, op_a, second[0].id, t2).await;
    approve(
        &pool,
        owner,
        second[0].id,
        &ApproveInput {
            decisions: vec![Decision {
                trip_id: t2,
                trip_option_id: opt2,
            }],
            response_deadline: now() + TimeDelta::hours(24),
            message_template: None,
        },
        now(),
    )
    .await
    .unwrap();

    let snap3 = seed_bmkg_snapshot(&pool, "tinggi").await;
    assert_eq!(
        open_cases_for_snapshot(&pool, snap3, now()).await.unwrap(),
        SnapshotCases::default()
    );

    let total_cases: i64 = sqlx::query_scalar("SELECT count(*) FROM cases WHERE operator_id = $1")
        .bind(op_a)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total_cases, 2);
}

#[sqlx::test]
async fn new_trigger_updates_unapproved_case_and_redrafts(pool: PgPool) {
    let (op_a, route_a, vessel_a) = seed_operator(&pool, "Sabang A", 1.5).await;
    let owner = seed_owner_and_policy(&pool, op_a, "owner@unapproved.id").await;
    let t1 = add_trip(&pool, op_a, route_a, vessel_a, 12).await;

    let snap1 = seed_bmkg_snapshot(&pool, "sedang").await;
    let first = open_cases_for_snapshot(&pool, snap1, now()).await.unwrap().opened;
    assert_eq!(first.len(), 1);
    let case_id = first[0].id;

    add_cancel_option(&pool, op_a, case_id, t1).await;
    submit(&pool, owner, case_id).await.unwrap();

    let t2 = add_trip(&pool, op_a, route_a, vessel_a, 24).await;
    let snap2 = seed_bmkg_snapshot(&pool, "tinggi").await;
    let updated = open_cases_for_snapshot(&pool, snap2, now()).await.unwrap().opened;
    assert_eq!(updated.len(), 1);
    assert_eq!(updated[0].id, case_id);
    assert!(updated[0].updated);
    assert_eq!(updated[0].status, CaseStatus::Draft);
    assert_eq!(updated[0].trip_ids, vec![t1, t2]);

    let (total_cases, stale_options): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM cases WHERE operator_id = $1),
                (SELECT count(*) FROM trip_options WHERE operator_id = $1 AND case_id = $2)",
    )
    .bind(op_a)
    .bind(case_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(total_cases, 1);
    assert_eq!(stale_options, 0);

    let llm = ScriptedLlm::new(vec![
        Ok(LlmResponse {
            content: Some("Cek Trip Terdampak terbaru.".into()),
            tool_calls: vec![ToolCall {
                id: "c1".into(),
                name: "find_affected_trips".into(),
                arguments: json!({"horizon_hours": 72}),
            }],
        }),
        Ok(LlmResponse {
            content: Some("Simpan draf ulang untuk semua Trip.".into()),
            tool_calls: vec![ToolCall {
                id: "c2".into(),
                name: "submit_for_approval".into(),
                arguments: json!({"options": [
                    {"trip_id": t1, "kind": "cancel", "summary": "Batal gelombang tinggi"},
                    {"trip_id": t2, "kind": "cancel", "summary": "Batal gelombang tinggi"}
                ]}),
            }],
        }),
        Ok(LlmResponse {
            content: Some("Draf diperbarui.".into()),
            tool_calls: vec![],
        }),
    ]);
    let status = run_trigger_redraft(&pool, llm.clone(), op_a, case_id).await;
    assert_eq!(status, CaseStatus::Draft);
    assert!(llm.seen_calls()[1].iter().any(|m| match m {
        LlmMessage::Tool { name, content, .. } if name == "find_affected_trips" => {
            content["trips"]
                .as_array()
                .is_some_and(|trips| trips.len() == 2)
        }
        _ => false,
    }));

    let new_options: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM trip_options WHERE operator_id = $1 AND case_id = $2",
    )
    .bind(op_a)
    .bind(case_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(new_options, 2);

    // Jika agen gagal menyimpan draf baru setelah Pemicu berikutnya, Kasus jadi Perlu Penanganan Manual.
    let snap3 = seed_bmkg_snapshot(&pool, "ekstrem").await;
    let again = open_cases_for_snapshot(&pool, snap3, now()).await.unwrap().opened;
    assert_eq!(again[0].id, case_id);
    assert!(again[0].updated);

    let failing_llm = ScriptedLlm::new(vec![Ok(LlmResponse {
        content: Some("Tidak jadi menyimpan opsi.".into()),
        tool_calls: vec![],
    })]);
    let failed_status = run_trigger_redraft(&pool, failing_llm, op_a, case_id).await;
    assert_eq!(failed_status, CaseStatus::NeedsManualHandling);
}

#[sqlx::test]
async fn approved_case_skips_handled_trips_unless_postponed_date_is_affected(pool: PgPool) {
    let (op_a, route_a, vessel_small) = seed_operator(&pool, "Sabang A", 1.5).await;
    let owner = seed_owner_and_policy(&pool, op_a, "owner@approved.id").await;
    let vessel_big: Uuid = sqlx::query_scalar(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
         VALUES ($1, 'KM Weh Besar', 'cabin', 20, 3.0) RETURNING id",
    )
    .bind(op_a)
    .fetch_one(&pool)
    .await
    .unwrap();

    let t_swap = add_trip(&pool, op_a, route_a, vessel_small, 12).await;
    let t_postpone = add_trip(&pool, op_a, route_a, vessel_small, 12).await;

    let snap1 =
        seed_snapshot_window(&pool, "sedang", "2027-01-10T07:00", "2027-01-11T07:00").await;
    let first = open_cases_for_snapshot(&pool, snap1, now()).await.unwrap().opened;
    assert_eq!(first.len(), 1);
    let case1_id = first[0].id;

    let opt_swap: Uuid = sqlx::query_scalar(
        "INSERT INTO trip_options (operator_id, case_id, trip_id, kind, new_vessel_id, cash_simulation, summary)
         VALUES ($1, $2, $3, 'swap_vessel', $4, '{}', 'Ganti kapal besar') RETURNING id",
    )
    .bind(op_a)
    .bind(case1_id)
    .bind(t_swap)
    .bind(vessel_big)
    .fetch_one(&pool)
    .await
    .unwrap();
    let postponed_at = now() + TimeDelta::hours(48);
    let opt_postpone: Uuid = sqlx::query_scalar(
        "INSERT INTO trip_options (operator_id, case_id, trip_id, kind, new_departure_at, cash_simulation, summary)
         VALUES ($1, $2, $3, 'postpone', $4, '{}', 'Tunda 2 hari') RETURNING id",
    )
    .bind(op_a)
    .bind(case1_id)
    .bind(t_postpone)
    .bind(postponed_at)
    .fetch_one(&pool)
    .await
    .unwrap();

    approve(
        &pool,
        owner,
        case1_id,
        &ApproveInput {
            decisions: vec![
                Decision {
                    trip_id: t_swap,
                    trip_option_id: opt_swap,
                },
                Decision {
                    trip_id: t_postpone,
                    trip_option_id: opt_postpone,
                },
            ],
            response_deadline: now() + TimeDelta::hours(6),
            message_template: None,
        },
        now(),
    )
    .await
    .unwrap();

    // Pemicu baru mengenai tanggal awal (4.0m > 3.0m), bukan tanggal tunda (+48h): semua Trip dilewati.
    let snap2 =
        seed_snapshot_window(&pool, "tinggi", "2027-01-10T07:00", "2027-01-11T07:00").await;
    assert_eq!(
        open_cases_for_snapshot(&pool, snap2, now()).await.unwrap(),
        SnapshotCases::default()
    );

    // Pemicu baru ikut mengenai tanggal tunda (+48h): dibuka Kasus baru khusus t_postpone, t_swap tetap dilewati.
    let snap3 =
        seed_snapshot_window(&pool, "tinggi", "2027-01-10T07:00", "2027-01-13T07:00").await;
    let reopened = open_cases_for_snapshot(&pool, snap3, now()).await.unwrap().opened;
    assert_eq!(reopened.len(), 1);
    assert_ne!(reopened[0].id, case1_id);
    assert!(!reopened[0].updated);
    assert_eq!(reopened[0].status, CaseStatus::Draft);
    assert_eq!(reopened[0].trip_ids, vec![t_postpone]);

    let old_status: CaseStatus =
        sqlx::query_scalar("SELECT status FROM cases WHERE operator_id = $1 AND id = $2")
            .bind(op_a)
            .bind(case1_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(old_status, CaseStatus::AwaitingResponses);

    let (swap_still_active, postpone_old_active): (bool, bool) = sqlx::query_as(
        "SELECT (SELECT active FROM case_trips WHERE case_id = $1 AND trip_id = $2),
                (SELECT active FROM case_trips WHERE case_id = $1 AND trip_id = $3)",
    )
    .bind(case1_id)
    .bind(t_swap)
    .bind(t_postpone)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(swap_still_active);
    assert!(!postpone_old_active);
}

#[sqlx::test]
async fn storm_simulation_opens_case_only_for_its_operator(pool: PgPool) {
    let (op_a, route_a, vessel_a) = seed_operator(&pool, "Sabang A", 1.5).await;
    let t_a = add_trip(&pool, op_a, route_a, vessel_a, 12).await;
    let (op_b, route_b, vessel_b) = seed_operator(&pool, "Sabang B", 1.5).await;
    let _t_b = add_trip(&pool, op_b, route_b, vessel_b, 12).await;

    let warnings = [Warning {
        sea_area_name: SABANG.into(),
        category: "sedang".into(),
        wave_max_m: 2.5,
        valid_from: now(),
        valid_until: now() + TimeDelta::hours(48),
    }];
    let opened = open_case_for_simulation(&pool, op_a, &warnings, now())
        .await
        .unwrap()
        .expect("Simulasi Badai membuka Kasus");
    assert_eq!(opened.status, CaseStatus::Draft);
    assert_eq!(opened.trip_ids, vec![t_a]);

    let op_b_cases: i64 = sqlx::query_scalar("SELECT count(*) FROM cases WHERE operator_id = $1")
        .bind(op_b)
        .fetch_one(&pool)
        .await
        .unwrap();
    let snapshots: i64 = sqlx::query_scalar("SELECT count(*) FROM weather_snapshots")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(op_b_cases, 0);
    assert_eq!(snapshots, 0);
}

/// Meniru PUT /api/trips/{id} yang belum di-commit: kunci Operator, lalu ubah jadwal Trip.
async fn begin_reschedule(
    pool: &PgPool,
    op_id: Uuid,
    moves: &[(Uuid, i64)],
) -> Transaction<'static, Postgres> {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM operators WHERE id = $1 FOR SHARE")
        .bind(op_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    for &(trip_id, hours) in moves {
        sqlx::query("UPDATE trips SET departure_at = $3 WHERE operator_id = $1 AND id = $2")
            .bind(op_id)
            .bind(trip_id)
            .bind(now() + TimeDelta::hours(hours))
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    tx
}

/// Menunggu sampai pembukaan Kasus benar-benar tertahan kunci, bukan sekadar belum mulai.
async fn wait_until_blocked<T>(pool: &PgPool, opening: &JoinHandle<T>) {
    for _ in 0..200 {
        assert!(
            !opening.is_finished(),
            "pembukaan Kasus harus menunggu perubahan Trip"
        );
        let blocked: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pg_stat_activity
             WHERE datname = current_database() AND wait_event_type = 'Lock')",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        if blocked {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("pembukaan Kasus tidak pernah menunggu kunci");
}

fn simulated_warnings() -> [Warning; 1] {
    [Warning {
        sea_area_name: SABANG.into(),
        category: "sedang".into(),
        wave_max_m: 2.5,
        valid_from: now(),
        valid_until: now() + TimeDelta::hours(48),
    }]
}

#[sqlx::test]
async fn bmkg_case_uses_trip_changes_committed_while_waiting(pool: PgPool) {
    let (op, route, vessel) = seed_operator(&pool, "Sabang A", 1.5).await;
    let to_safe = add_trip(&pool, op, route, vessel, 12).await;
    let to_danger = add_trip(&pool, op, route, vessel, 60).await;
    let snapshot =
        seed_snapshot_window(&pool, "sedang", "2027-01-10T07:00", "2027-01-12T07:00").await;

    let change = begin_reschedule(&pool, op, &[(to_safe, 60), (to_danger, 12)]).await;
    let opening = tokio::spawn({
        let pool = pool.clone();
        async move { open_cases_for_snapshot(&pool, snapshot, now()).await }
    });
    wait_until_blocked(&pool, &opening).await;
    change.commit().await.unwrap();

    let opened = opening.await.unwrap().unwrap().opened;
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].trip_ids, vec![to_danger]);
}

#[sqlx::test]
async fn simulation_case_uses_trip_changes_committed_while_waiting(pool: PgPool) {
    let (op, route, vessel) = seed_operator(&pool, "Sabang A", 1.5).await;
    let to_safe = add_trip(&pool, op, route, vessel, 12).await;
    let to_danger = add_trip(&pool, op, route, vessel, 60).await;

    let change = begin_reschedule(&pool, op, &[(to_safe, 60), (to_danger, 12)]).await;
    let opening = tokio::spawn({
        let pool = pool.clone();
        async move { open_case_for_simulation(&pool, op, &simulated_warnings(), now()).await }
    });
    wait_until_blocked(&pool, &opening).await;
    change.commit().await.unwrap();

    let opened = opening.await.unwrap().unwrap().expect("Kasus dibuka");
    assert_eq!(opened.trip_ids, vec![to_danger]);
}

#[sqlx::test]
async fn bmkg_opens_nothing_when_last_affected_trip_moves_to_safety(pool: PgPool) {
    let (op, route, vessel) = seed_operator(&pool, "Sabang A", 1.5).await;
    let trip = add_trip(&pool, op, route, vessel, 12).await;
    let snapshot =
        seed_snapshot_window(&pool, "sedang", "2027-01-10T07:00", "2027-01-12T07:00").await;

    let change = begin_reschedule(&pool, op, &[(trip, 60)]).await;
    let opening = tokio::spawn({
        let pool = pool.clone();
        async move { open_cases_for_snapshot(&pool, snapshot, now()).await }
    });
    wait_until_blocked(&pool, &opening).await;
    change.commit().await.unwrap();

    assert_eq!(opening.await.unwrap().unwrap(), SnapshotCases::default());
    let (cases, triggers): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM cases WHERE operator_id = $1),
                (SELECT count(*) FROM triggers WHERE operator_id = $1)",
    )
    .bind(op)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((cases, triggers), (0, 0));
}

#[sqlx::test]
async fn bmkg_snapshot_skips_operator_with_incomplete_route_without_blocking_others(pool: PgPool) {
    let (op_broken, route_broken, vessel_broken) = seed_operator(&pool, "Sabang Rusak", 1.5).await;
    sqlx::query("UPDATE routes SET destination_ids = destination_ids || $3 WHERE operator_id = $1 AND id = $2")
        .bind(op_broken)
        .bind(route_broken)
        .bind(Uuid::new_v4())
        .execute(&pool)
        .await
        .unwrap();
    add_trip(&pool, op_broken, route_broken, vessel_broken, 12).await;

    let (op_ok, route_ok, vessel_ok) = seed_operator(&pool, "Sabang Sehat", 1.5).await;
    let ok_trip = add_trip(&pool, op_ok, route_ok, vessel_ok, 12).await;

    let snapshot_id = seed_bmkg_snapshot(&pool, "sedang").await;
    let opened = open_cases_for_snapshot(&pool, snapshot_id, now())
        .await
        .unwrap()
        .opened;

    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].operator_id, op_ok);
    assert_eq!(opened[0].trip_ids, vec![ok_trip]);
}

/// Menyimpan snapshot dengan urutan peringatan yang pasti, karena `parse_warnings` membacanya dari `HashMap`.
async fn store_snapshot(pool: &PgPool, warnings: &[Warning]) -> Uuid {
    let snapshot_id: Uuid = sqlx::query_scalar(
        "INSERT INTO weather_snapshots (ok, raw) VALUES (true, '{}') RETURNING id",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    for w in warnings {
        sqlx::query(
            "INSERT INTO weather_warnings
                 (snapshot_id, sea_area_name, category, wave_max_m, valid_from, valid_until)
             VALUES ($1, $2, $3, $4::numeric, $5, $6)",
        )
        .bind(snapshot_id)
        .bind(&w.sea_area_name)
        .bind(&w.category)
        .bind(w.wave_max_m)
        .bind(w.valid_from)
        .bind(w.valid_until)
        .execute(pool)
        .await
        .unwrap();
    }
    snapshot_id
}

fn warning(sea_area_name: &str, category: &str, wave_max_m: f64, until_hours: i64) -> Warning {
    Warning {
        sea_area_name: sea_area_name.into(),
        category: category.into(),
        wave_max_m,
        valid_from: now(),
        valid_until: now() + TimeDelta::hours(until_hours),
    }
}

/// Status Kasus, jumlah Opsi Trip, dan jumlah Pemicu milik Operator.
async fn case_state(pool: &PgPool, op_id: Uuid, case_id: Uuid) -> (CaseStatus, i64, i64) {
    sqlx::query_as(
        "SELECT c.status,
                (SELECT count(*) FROM trip_options WHERE operator_id = $1 AND case_id = $2),
                (SELECT count(*) FROM triggers WHERE operator_id = $1)
         FROM cases c WHERE c.operator_id = $1 AND c.id = $2",
    )
    .bind(op_id)
    .bind(case_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn unchanged_bmkg_warnings_leave_unapproved_case_untouched(pool: PgPool) {
    let (op, route, vessel) = seed_operator(&pool, "Sabang A", 1.5).await;
    let trip = add_trip(&pool, op, route, vessel, 12).await;
    let sedang = warning(SABANG, "sedang", 2.5, 48);
    let tinggi = warning(SABANG, "tinggi", 4.0, 24);

    let first = store_snapshot(&pool, &[sedang.clone(), tinggi.clone()]).await;
    let case_id = open_cases_for_snapshot(&pool, first, now()).await.unwrap().opened[0].id;
    add_cancel_option(&pool, op, case_id, trip).await;

    for status in [CaseStatus::Draft, CaseStatus::Submitted, CaseStatus::Rejected] {
        sqlx::query("UPDATE cases SET status = $3 WHERE operator_id = $1 AND id = $2")
            .bind(op)
            .bind(case_id)
            .bind(status)
            .execute(&pool)
            .await
            .unwrap();

        // Urutannya dibalik, dan peringatan Perairan lain tidak dilewati Trip ini.
        let same = store_snapshot(
            &pool,
            &[
                warning("Perairan Lain", "ekstrem", 9.0, 48),
                tinggi.clone(),
                sedang.clone(),
            ],
        )
        .await;
        assert_eq!(
            open_cases_for_snapshot(&pool, same, now()).await.unwrap(),
            SnapshotCases::default(),
            "Kasus {status} tidak boleh diperbarui"
        );
        assert_eq!(case_state(&pool, op, case_id).await, (status, 1, 1));
    }
}

#[sqlx::test]
async fn changed_bmkg_warnings_or_trips_redraft_unapproved_case(pool: PgPool) {
    let (op, route, vessel) = seed_operator(&pool, "Sabang A", 1.5).await;
    let t1 = add_trip(&pool, op, route, vessel, 12).await;

    let first = store_snapshot(&pool, &[warning(SABANG, "sedang", 2.5, 48)]).await;
    let case_id = open_cases_for_snapshot(&pool, first, now()).await.unwrap().opened[0].id;

    let assert_redrafted = async |warnings: &[Warning], trip_ids: Vec<Uuid>, change: &str| {
        add_cancel_option(&pool, op, case_id, t1).await;
        let snapshot = store_snapshot(&pool, warnings).await;
        let opened = open_cases_for_snapshot(&pool, snapshot, now()).await.unwrap().opened;
        assert_eq!(opened.len(), 1, "{change} harus memperbarui Kasus");
        assert_eq!(opened[0].id, case_id);
        assert!(opened[0].updated);
        assert_eq!(opened[0].trip_ids, trip_ids);
        let (status, options, _) = case_state(&pool, op, case_id).await;
        assert_eq!((status, options), (CaseStatus::Draft, 0));
    };

    assert_redrafted(&[warning(SABANG, "tinggi", 4.0, 48)], vec![t1], "kategori").await;
    // Alasan Trip Terdampak sama persis; hanya masa berlaku yang bergeser.
    assert_redrafted(&[warning(SABANG, "tinggi", 4.0, 60)], vec![t1], "masa berlaku").await;

    let t2 = add_trip(&pool, op, route, vessel, 24).await;
    assert_redrafted(&[warning(SABANG, "tinggi", 4.0, 60)], vec![t1, t2], "Trip baru").await;
}
