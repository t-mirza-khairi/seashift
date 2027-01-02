//! Pemicu yang bertumpuk: Trip dan Opsi Trip dihitung dari semua Pemicu Kasus (#187).

use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use seashift::{
    agent::tools::AgentTools,
    cases::{CaseStatus, OpenedCase, SnapshotCases, open_cases_for_snapshot},
    notice::{NoticeCorrection, confirm_notice},
};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};

const SABANG: &str = "Perairan Sabang Banda Aceh";

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 1, 10, 0, 0, 0).unwrap()
}

fn hours(n: i64) -> DateTime<Utc> {
    now() + TimeDelta::hours(n)
}

struct Fixture {
    op: Uuid,
    user: Uuid,
    rondo: Uuid,
    rondo_route: Uuid,
    rubiah_route: Uuid,
}

impl Fixture {
    async fn new(pool: &PgPool) -> Self {
        let (op, user): (Uuid, Uuid) = sqlx::query_as(
            "WITH o AS (INSERT INTO operators (name) VALUES ('Sabang A') RETURNING id),
                  c AS (INSERT INTO cancellation_policies (operator_id) SELECT id FROM o)
             INSERT INTO users (operator_id, email, password_hash, role)
             SELECT id, 'owner@a.id', 'hash', 'owner' FROM o RETURNING operator_id, id",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        let (rondo, rondo_route) = Self::route(pool, op, "Pulau Rondo").await;
        let (_, rubiah_route) = Self::route(pool, op, "Pulau Rubiah").await;
        Self { op, user, rondo, rondo_route, rubiah_route }
    }

    async fn route(pool: &PgPool, op: Uuid, name: &str) -> (Uuid, Uuid) {
        sqlx::query_as(
            "WITH d AS (INSERT INTO destinations (operator_id, name, sea_area_code)
                        VALUES ($1, $2, 'P.A.04') RETURNING id)
             INSERT INTO routes (operator_id, name, destination_ids)
             SELECT $1, $2, ARRAY[id] FROM d RETURNING destination_ids[1], id",
        )
        .bind(op)
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    /// Trip 12 jam dari sekarang dengan Kapal sendiri.
    async fn trip(&self, pool: &PgPool, route: Uuid, max_wave_m: f64) -> Uuid {
        sqlx::query_scalar(
            "WITH v AS (INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
                        VALUES ($1, 'KM Uji', 'cabin', 12, $3::numeric) RETURNING id)
             INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
             SELECT $1, $2, id, $4 FROM v RETURNING id",
        )
        .bind(self.op)
        .bind(route)
        .bind(max_wave_m)
        .bind(hours(12))
        .fetch_one(pool)
        .await
        .unwrap()
    }

    async fn close_rondo(&self, pool: &PgPool, until: DateTime<Utc>) -> OpenedCase {
        let notice: Uuid = sqlx::query_scalar(
            "INSERT INTO sailing_notices (operator_id, file_path, closed_destination_ids,
                                          valid_from, valid_until, confidence)
             VALUES ($1, 'n.png', ARRAY[$2], $3, $4, 'high') RETURNING id",
        )
        .bind(self.op)
        .bind(self.rondo)
        .bind(now())
        .bind(until)
        .fetch_one(pool)
        .await
        .unwrap();
        let correction = NoticeCorrection {
            closed_destination_ids: vec![self.rondo],
            closed_vessel_types: vec![],
            valid_from: now(),
            valid_until: until,
        };
        confirm_notice(pool, self.op, self.user, notice, correction, now()).await.unwrap()
    }

    async fn option_error(&self, pool: &PgPool, case: Uuid, trip: Uuid, option: Value) -> String {
        AgentTools::new(pool.clone(), now())
            .execute(self.op, case, "simulate_cash", &json!({"trip_id": trip, "option": option}))
            .await
            .expect_err("opsi harus ditolak")
    }
}

/// Satu polling BMKG: satu peringatan dari sekarang selama `valid_hours`, atau tanpa peringatan.
async fn poll(pool: &PgPool, wave: Option<(&str, f64, i64)>) -> SnapshotCases {
    let snapshot: Uuid =
        sqlx::query_scalar("INSERT INTO weather_snapshots (ok, raw) VALUES (true, '{}') RETURNING id")
            .fetch_one(pool)
            .await
            .unwrap();
    if let Some((category, wave_max_m, valid_hours)) = wave {
        sqlx::query(
            "INSERT INTO weather_warnings (snapshot_id, sea_area_name, category, wave_max_m, valid_from, valid_until)
             VALUES ($1, $2, $3, $4::numeric, $5, $6)",
        )
        .bind(snapshot)
        .bind(SABANG)
        .bind(category)
        .bind(wave_max_m)
        .bind(now())
        .bind(hours(valid_hours))
        .execute(pool)
        .await
        .unwrap();
    }
    open_cases_for_snapshot(pool, snapshot, now()).await.unwrap()
}

fn sorted(mut ids: Vec<Uuid>) -> Vec<Uuid> {
    ids.sort();
    ids
}

/// Jenis bahaya yang tersimpan untuk satu Trip aktif; kosong berarti Trip sudah keluar.
async fn reason_kinds(pool: &PgPool, case: Uuid, trip: Uuid) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT r->>'kind' FROM case_trips, jsonb_array_elements(affected_reasons) r
         WHERE case_id = $1 AND trip_id = $2 AND active ORDER BY 1",
    )
    .bind(case)
    .bind(trip)
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn trip_closed_by_notice_stays_after_bmkg_warning(pool: PgPool) {
    let fx = Fixture::new(&pool).await;
    let small = fx.trip(&pool, fx.rondo_route, 1.0).await;
    let strong = fx.trip(&pool, fx.rondo_route, 3.0).await;
    let case = fx.close_rondo(&pool, hours(48)).await.id;

    // Peringatan yang tidak ada di Perairan Trip tidak mengubah Kasus dari Maklumat.
    assert_eq!(poll(&pool, None).await, SnapshotCases::default());

    let sedang = Some(("sedang", 2.5, 48));
    let updated = poll(&pool, sedang).await.opened;
    assert_eq!(updated.len(), 1);
    assert_eq!((updated[0].id, updated[0].updated), (case, true));
    assert_eq!(sorted(updated[0].trip_ids.clone()), sorted(vec![small, strong]));
    assert_eq!(reason_kinds(&pool, case, small).await, ["notice_destination", "wave"]);
    assert_eq!(reason_kinds(&pool, case, strong).await, ["notice_destination"]);

    let seen = AgentTools::new(pool.clone(), now())
        .execute(fx.op, case, "find_affected_trips", &json!({"horizon_hours": 72}))
        .await
        .unwrap()
        .output;
    let trips = seen["trips"].as_array().unwrap();
    assert_eq!(trips.len(), 2);
    let small_seen = trips.iter().find(|t| t["trip_id"] == json!(small)).unwrap();
    assert_eq!(small_seen["reasons"], json!(["wave", "notice_destination"]));

    // Peringatan yang sama tetap tidak menyusun ulang draf (#169).
    assert_eq!(poll(&pool, sedang).await, SnapshotCases::default());
}

#[sqlx::test]
async fn trip_hit_by_storm_stays_after_notice_and_options_respect_both(pool: PgPool) {
    let fx = Fixture::new(&pool).await;
    let rubiah = fx.trip(&pool, fx.rubiah_route, 3.0).await;
    let rondo = fx.trip(&pool, fx.rondo_route, 1.0).await;
    let case = poll(&pool, Some(("tinggi", 4.0, 60))).await.opened[0].id;

    // Maklumat berakhir sebelum badai, jadi 36 jam lagi hanya badai yang masih berlaku.
    let updated = fx.close_rondo(&pool, hours(24)).await;
    assert_eq!(updated.id, case);
    assert_eq!(sorted(updated.trip_ids), sorted(vec![rubiah, rondo]));
    assert_eq!(reason_kinds(&pool, case, rubiah).await, ["wave"]);
    assert_eq!(reason_kinds(&pool, case, rondo).await, ["notice_destination", "wave"]);

    let postpone = json!({"kind": "postpone", "new_departure_at": hours(36)});
    assert!(fx.option_error(&pool, case, rondo, postpone).await.contains("weather window"));
    let reroute = json!({"kind": "reroute", "new_route_id": fx.rubiah_route});
    assert!(fx.option_error(&pool, case, rondo, reroute).await.contains("Rute pengganti"));

    // Kapal tahan 5 m menjawab badai, tetapi Rondo tetap ditutup. Untuk Rubiah, Kapal itu cukup.
    let big: Uuid = sqlx::query_scalar(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
         VALUES ($1, 'KM Besar', 'cabin', 12, 5.0) RETURNING id",
    )
    .bind(fx.op)
    .fetch_one(&pool)
    .await
    .unwrap();
    let swap = json!({"kind": "swap_vessel", "new_vessel_id": big});
    assert!(fx.option_error(&pool, case, rondo, swap.clone()).await.contains("terdampak"));
    AgentTools::new(pool.clone(), now())
        .execute(fx.op, case, "simulate_cash", &json!({"trip_id": rubiah, "option": swap}))
        .await
        .unwrap();

    // BMKG mencabut peringatan: Rubiah keluar, Rondo tetap karena Maklumat.
    let cleared = poll(&pool, None).await.opened;
    assert_eq!(cleared.len(), 1);
    assert_eq!((cleared[0].id, cleared[0].status), (case, CaseStatus::Draft));
    assert_eq!(cleared[0].trip_ids, vec![rondo]);
    assert!(reason_kinds(&pool, case, rubiah).await.is_empty());
    assert_eq!(reason_kinds(&pool, case, rondo).await, ["notice_destination"]);
}
