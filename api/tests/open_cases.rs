use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use seashift::cases::{open_case_for_simulation, open_cases_for_snapshot};
use seashift::trace::CaseStatus;
use seashift::weather::{FixtureSource, Warning, poll};
use serde_json::json;
use sqlx::{PgPool, types::Uuid};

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

async fn seed_bmkg_snapshot(pool: &PgPool, category: &str) -> Uuid {
    let warning = std::collections::HashMap::from([(category, vec![SABANG])]);
    let raw = json!({
        "aceh": {
            "data": {
                "valid_from": "2027-01-10T07:00",
                "valid_until": "2027-01-13T07:00",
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
        .unwrap();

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
    let t1 = add_trip(&pool, op_a, route_a, vessel_a, 12).await;

    let snap1 = seed_bmkg_snapshot(&pool, "sedang").await;
    let first = open_cases_for_snapshot(&pool, snap1, now()).await.unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].trip_ids, vec![t1]);
    assert!(
        open_cases_for_snapshot(&pool, snap1, now())
            .await
            .unwrap()
            .is_empty()
    );

    let t2 = add_trip(&pool, op_a, route_a, vessel_a, 24).await;
    let snap2 = seed_bmkg_snapshot(&pool, "tinggi").await;
    let second = open_cases_for_snapshot(&pool, snap2, now()).await.unwrap();
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].trip_ids, vec![t2]);

    let snap3 = seed_bmkg_snapshot(&pool, "tinggi").await;
    assert!(
        open_cases_for_snapshot(&pool, snap3, now())
            .await
            .unwrap()
            .is_empty()
    );

    let total_cases: i64 = sqlx::query_scalar("SELECT count(*) FROM cases WHERE operator_id = $1")
        .bind(op_a)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total_cases, 2);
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
