use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use seashift::trip_data::{
    TripDataError, load_active_trip, load_alternative_routes, load_case_trips, load_operator_trips,
    load_snapshot_warnings, load_trigger_inputs,
};
use seashift::weather::{FixtureSource, Warning, fetch_and_store};
use serde_json::json;
use sqlx::{PgPool, types::Uuid};

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 1, 10, 0, 0, 0).unwrap()
}

#[sqlx::test]
async fn load_snapshot_warnings_returns_warnings_only_for_ok_snapshot(pool: PgPool) {
    let raw = json!({
        "regions": {
            "Aceh": {
                "valid_from": "2027-01-10T07:00",
                "valid_until": "2027-01-12T07:00",
                "time_zone": "WIB",
                "warning": {
                    "sedang": [{ "code": "P.A.04", "id": "Perairan Sabang Banda Aceh" }]
                }
            }
        }
    });
    let ok_id = fetch_and_store(&pool, &FixtureSource(Ok(raw)))
        .await
        .unwrap()
        .expect("snapshot valid");

    let warnings = load_snapshot_warnings(&pool, ok_id).await.unwrap();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].sea_area_name, "Perairan Sabang Banda Aceh");
    assert_eq!(warnings[0].category, "sedang");
    assert_eq!(warnings[0].wave_max_m, 2.5);
    assert_eq!(warnings[0].valid_from, now());
    assert_eq!(
        warnings[0].valid_until,
        Utc.with_ymd_and_hms(2027, 1, 12, 0, 0, 0).unwrap()
    );

    // Snapshot gagal (ok = false) yang entah bagaimana punya baris warning tidak boleh dibaca.
    let failed_id: Uuid = sqlx::query_scalar(
        "INSERT INTO weather_snapshots (ok, raw) VALUES (false, '{}') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO weather_warnings (snapshot_id, sea_area_name, category, wave_max_m, valid_from, valid_until)
         VALUES ($1, 'Perairan Sabang Banda Aceh', 'tinggi', 4.0, $2, $3)",
    )
    .bind(failed_id)
    .bind(now())
    .bind(Utc.with_ymd_and_hms(2027, 1, 11, 0, 0, 0).unwrap())
    .execute(&pool)
    .await
    .unwrap();

    assert!(load_snapshot_warnings(&pool, failed_id).await.unwrap().is_empty());
    assert!(
        load_snapshot_warnings(&pool, Uuid::new_v4())
            .await
            .unwrap()
            .is_empty()
    );
}

async fn insert_operator(pool: &PgPool, name: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO operators (name) VALUES ($1) RETURNING id")
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn load_trigger_inputs_handles_bmkg_simulation_notice_and_tenant_isolation(pool: PgPool) {
    let op_a = insert_operator(&pool, "Sabang A").await;
    let op_b = insert_operator(&pool, "Sabang B").await;

    // 1. BMKG snapshot trigger
    let raw = json!({
        "regions": {
            "Aceh": {
                "valid_from": "2027-01-10T07:00",
                "valid_until": "2027-01-12T07:00",
                "time_zone": "WIB",
                "warning": {
                    "tinggi": [{ "code": "P.A.04", "id": "Perairan Sabang Banda Aceh" }]
                }
            }
        }
    });
    let snap_id = fetch_and_store(&pool, &FixtureSource(Ok(raw)))
        .await
        .unwrap()
        .unwrap();
    let bmkg_trigger: Uuid = sqlx::query_scalar(
        "INSERT INTO triggers (operator_id, kind, snapshot_id) VALUES ($1, 'bmkg_warning', $2) RETURNING id",
    )
    .bind(op_a)
    .bind(snap_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let bmkg_case: Uuid = sqlx::query_scalar(
        "INSERT INTO cases (operator_id, trigger_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(op_a)
    .bind(bmkg_trigger)
    .fetch_one(&pool)
    .await
    .unwrap();

    let bmkg = load_trigger_inputs(&mut pool.acquire().await.unwrap(), op_a, bmkg_case).await.unwrap();
    assert_eq!(bmkg.warnings.as_ref().unwrap().len(), 1);
    assert_eq!(bmkg.warnings.unwrap()[0].wave_max_m, 4.0);
    assert!(bmkg.notices.is_empty());

    // Isolasi Operator: Operator B tidak boleh membaca Kasus milik Operator A.
    assert!(matches!(
        load_trigger_inputs(&mut pool.acquire().await.unwrap(), op_b, bmkg_case).await,
        Err(TripDataError::NotFound)
    ));

    // 2. Storm simulation: dengan simulated_warnings, tanpa simulated_warnings, dan JSON rusak.
    let sim_warnings = vec![Warning {
        sea_area_name: "Perairan Sabang Banda Aceh".into(),
        category: "sedang".into(),
        wave_max_m: 2.5,
        valid_from: now(),
        valid_until: now() + TimeDelta::hours(24),
    }];
    let sim_trigger: Uuid = sqlx::query_scalar(
        "INSERT INTO triggers (operator_id, kind, simulated_warnings) VALUES ($1, 'storm_simulation', $2) RETURNING id",
    )
    .bind(op_a)
    .bind(serde_json::to_value(&sim_warnings).unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    let sim_case: Uuid = sqlx::query_scalar(
        "INSERT INTO cases (operator_id, trigger_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(op_a)
    .bind(sim_trigger)
    .fetch_one(&pool)
    .await
    .unwrap();
    let sim = load_trigger_inputs(&mut pool.acquire().await.unwrap(), op_a, sim_case).await.unwrap();
    assert_eq!(sim.warnings.unwrap()[0].category, "sedang");

    let null_sim_trigger: Uuid = sqlx::query_scalar(
        "INSERT INTO triggers (operator_id, kind) VALUES ($1, 'storm_simulation') RETURNING id",
    )
    .bind(op_a)
    .fetch_one(&pool)
    .await
    .unwrap();
    let null_sim_case: Uuid = sqlx::query_scalar(
        "INSERT INTO cases (operator_id, trigger_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(op_a)
    .bind(null_sim_trigger)
    .fetch_one(&pool)
    .await
    .unwrap();
    let null_sim = load_trigger_inputs(&mut pool.acquire().await.unwrap(), op_a, null_sim_case)
        .await
        .unwrap();
    assert!(null_sim.warnings.is_none());

    let bad_sim_trigger: Uuid = sqlx::query_scalar(
        "INSERT INTO triggers (operator_id, kind, simulated_warnings) VALUES ($1, 'storm_simulation', '\"bukan_array\"'::jsonb) RETURNING id",
    )
    .bind(op_a)
    .fetch_one(&pool)
    .await
    .unwrap();
    let bad_sim_case: Uuid = sqlx::query_scalar(
        "INSERT INTO cases (operator_id, trigger_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(op_a)
    .bind(bad_sim_trigger)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(matches!(
        load_trigger_inputs(&mut pool.acquire().await.unwrap(), op_a, bad_sim_case).await,
        Err(TripDataError::InvalidTriggerData(_))
    ));

    // 3. Sailing notice: hanya status 'confirmed' yang ikut dimuat.
    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (operator_id, email, password_hash, role)
         VALUES ($1, 'owner@tripdata.id', 'hash', 'owner') RETURNING id",
    )
    .bind(op_a)
    .fetch_one(&pool)
    .await
    .unwrap();
    let dest_id = Uuid::new_v4();
    let confirmed_notice: Uuid = sqlx::query_scalar(
        "INSERT INTO sailing_notices (operator_id, file_path, status, closed_destination_ids, closed_vessel_types, valid_from, valid_until, confidence, confirmed_by)
         VALUES ($1, 'n1.png', 'confirmed', $2, ARRAY['open_deck'], $3, $4, 'high', $5) RETURNING id",
    )
    .bind(op_a)
    .bind(vec![dest_id])
    .bind(now())
    .bind(now() + TimeDelta::hours(48))
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let notice_trigger: Uuid = sqlx::query_scalar(
        "INSERT INTO triggers (operator_id, kind, notice_id) VALUES ($1, 'sailing_notice', $2) RETURNING id",
    )
    .bind(op_a)
    .bind(confirmed_notice)
    .fetch_one(&pool)
    .await
    .unwrap();
    let notice_case: Uuid = sqlx::query_scalar(
        "INSERT INTO cases (operator_id, trigger_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(op_a)
    .bind(notice_trigger)
    .fetch_one(&pool)
    .await
    .unwrap();
    let notice_in = load_trigger_inputs(&mut pool.acquire().await.unwrap(), op_a, notice_case).await.unwrap();
    assert!(notice_in.warnings.unwrap().is_empty());
    assert_eq!(notice_in.notices.len(), 1);
    assert_eq!(notice_in.notices[0].closed_destination_ids, vec![dest_id]);
    assert_eq!(notice_in.notices[0].closed_vessel_types, vec!["open_deck"]);

    let draft_notice: Uuid = sqlx::query_scalar(
        "INSERT INTO sailing_notices (operator_id, file_path, status, closed_destination_ids, closed_vessel_types, valid_from, valid_until, confidence)
         VALUES ($1, 'n2.png', 'read', $2, ARRAY[]::text[], $3, $4, 'high') RETURNING id",
    )
    .bind(op_a)
    .bind(vec![dest_id])
    .bind(now())
    .bind(now() + TimeDelta::hours(48))
    .fetch_one(&pool)
    .await
    .unwrap();
    let draft_notice_trigger: Uuid = sqlx::query_scalar(
        "INSERT INTO triggers (operator_id, kind, notice_id) VALUES ($1, 'sailing_notice', $2) RETURNING id",
    )
    .bind(op_a)
    .bind(draft_notice)
    .fetch_one(&pool)
    .await
    .unwrap();
    let draft_notice_case: Uuid = sqlx::query_scalar(
        "INSERT INTO cases (operator_id, trigger_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(op_a)
    .bind(draft_notice_trigger)
    .fetch_one(&pool)
    .await
    .unwrap();
    let draft_in = load_trigger_inputs(&mut pool.acquire().await.unwrap(), op_a, draft_notice_case)
        .await
        .unwrap();
    assert!(draft_in.notices.is_empty());
}

async fn insert_vessel(pool: &PgPool, op_id: Uuid, name: &str, max_wave_m: f64) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
         VALUES ($1, $2, 'open_deck', 12, $3::numeric) RETURNING id",
    )
    .bind(op_id)
    .bind(name)
    .bind(max_wave_m)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn insert_destination(pool: &PgPool, op_id: Uuid, name: &str, sea_area_code: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO destinations (operator_id, name, sea_area_code)
         VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(op_id)
    .bind(name)
    .bind(sea_area_code)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn insert_route(
    pool: &PgPool,
    op_id: Uuid,
    name: &str,
    dest_ids: &[Uuid],
    extra_cost: i64,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO routes (operator_id, name, destination_ids, extra_cost)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(op_id)
    .bind(name)
    .bind(dest_ids)
    .bind(extra_cost)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn insert_trip(
    pool: &PgPool,
    op_id: Uuid,
    route_id: Uuid,
    vessel_id: Uuid,
    departure_at: DateTime<Utc>,
    status: &str,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at, status)
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(op_id)
    .bind(route_id)
    .bind(vessel_id)
    .bind(departure_at)
    .bind(status)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn load_operator_trips_filters_window_status_operator_and_errors_on_missing_destination(
    pool: PgPool,
) {
    let op_a = insert_operator(&pool, "Sabang A").await;
    let op_b = insert_operator(&pool, "Sabang B").await;

    let v_a = insert_vessel(&pool, op_a, "KM Weh", 1.5).await;
    let v_b = insert_vessel(&pool, op_b, "KM B", 1.5).await;
    let d_a = insert_destination(&pool, op_a, "Pulau Rubiah", "P.A.04").await;
    let d_b = insert_destination(&pool, op_b, "Pulau Rondo", "P.A.04").await;

    let r_a = insert_route(&pool, op_a, "Rubiah", &[d_a], 0).await;
    let r_b = insert_route(&pool, op_b, "Rondo", &[d_b], 0).await;

    let in_window = insert_trip(&pool, op_a, r_a, v_a, now() + TimeDelta::hours(12), "scheduled").await;
    let _cancelled = insert_trip(&pool, op_a, r_a, v_a, now() + TimeDelta::hours(12), "cancelled").await;
    let _too_late = insert_trip(&pool, op_a, r_a, v_a, now() + TimeDelta::hours(80), "scheduled").await;
    let _other_op = insert_trip(&pool, op_b, r_b, v_b, now() + TimeDelta::hours(12), "scheduled").await;

    let mut conn = pool.acquire().await.unwrap();
    let trips = load_operator_trips(&mut conn, op_a, now(), now() + TimeDelta::hours(72))
        .await
        .unwrap();
    assert_eq!(trips.len(), 1);
    assert_eq!(trips[0].id, in_window);
    assert_eq!(trips[0].vessel_id, v_a);
    assert_eq!(trips[0].vessel_type, "open_deck");
    assert_eq!(trips[0].vessel_max_wave_m, 1.5);
    assert_eq!(trips[0].destinations.len(), 1);
    assert_eq!(trips[0].destinations[0].id, d_a);
    assert_eq!(
        trips[0].destinations[0].sea_area_name,
        "Perairan Sabang Banda Aceh"
    );

    // Destinasi hilang (UUID tak ada) atau milik Operator lain -> IncompleteRoute.
    let broken_route = insert_route(&pool, op_a, "Rusak", &[d_a, Uuid::new_v4()], 0).await;
    insert_trip(&pool, op_a, broken_route, v_a, now() + TimeDelta::hours(24), "scheduled").await;
    let err = load_operator_trips(&mut conn, op_a, now(), now() + TimeDelta::hours(72))
        .await
        .err()
        .expect("harus error saat Destinasi hilang");
    assert!(matches!(
        err,
        TripDataError::IncompleteRoute { route_id } if route_id == broken_route
    ));

    // Ganti ke Destinasi milik Operator B -> tetap IncompleteRoute (tidak boleh bocor lintas Operator).
    sqlx::query("UPDATE routes SET destination_ids = $3 WHERE operator_id = $1 AND id = $2")
        .bind(op_a)
        .bind(broken_route)
        .bind(vec![d_a, d_b])
        .execute(&pool)
        .await
        .unwrap();
    let err_foreign = load_operator_trips(&mut conn, op_a, now(), now() + TimeDelta::hours(72))
        .await
        .err()
        .expect("harus error saat Destinasi milik Operator lain");
    assert!(matches!(
        err_foreign,
        TripDataError::IncompleteRoute { route_id } if route_id == broken_route
    ));
}

async fn insert_case(pool: &PgPool, op_id: Uuid) -> Uuid {
    let trigger_id: Uuid = sqlx::query_scalar(
        "INSERT INTO triggers (operator_id, kind) VALUES ($1, 'storm_simulation') RETURNING id",
    )
    .bind(op_id)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query_scalar("INSERT INTO cases (operator_id, trigger_id) VALUES ($1, $2) RETURNING id")
        .bind(op_id)
        .bind(trigger_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn link_case_trip(pool: &PgPool, op_id: Uuid, case_id: Uuid, trip_id: Uuid, active: bool) {
    sqlx::query(
        "INSERT INTO case_trips (case_id, trip_id, operator_id, active) VALUES ($1, $2, $3, $4)",
    )
    .bind(case_id)
    .bind(trip_id)
    .bind(op_id)
    .bind(active)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test]
async fn load_case_trips_and_active_trip_enforce_active_operator_and_complete_destinations(
    pool: PgPool,
) {
    let op_a = insert_operator(&pool, "Sabang A").await;
    let op_b = insert_operator(&pool, "Sabang B").await;

    let v_a = insert_vessel(&pool, op_a, "KM Weh", 1.5).await;
    let d_a = insert_destination(&pool, op_a, "Pulau Rubiah", "P.A.04").await;
    let r_a = insert_route(&pool, op_a, "Rubiah", &[d_a], 0).await;

    let case_id = insert_case(&pool, op_a).await;
    let active_trip = insert_trip(&pool, op_a, r_a, v_a, now() + TimeDelta::hours(12), "scheduled").await;
    let inactive_trip = insert_trip(&pool, op_a, r_a, v_a, now() + TimeDelta::hours(18), "scheduled").await;
    let cancelled_trip = insert_trip(&pool, op_a, r_a, v_a, now() + TimeDelta::hours(24), "cancelled").await;
    let late_trip = insert_trip(&pool, op_a, r_a, v_a, now() + TimeDelta::hours(96), "scheduled").await;

    link_case_trip(&pool, op_a, case_id, active_trip, true).await;
    link_case_trip(&pool, op_a, case_id, inactive_trip, false).await;
    link_case_trip(&pool, op_a, case_id, cancelled_trip, true).await;
    link_case_trip(&pool, op_a, case_id, late_trip, true).await;

    let trips = load_case_trips(&pool, op_a, case_id, now(), now() + TimeDelta::hours(72))
        .await
        .unwrap();
    assert_eq!(trips.len(), 1);
    assert_eq!(trips[0].id, active_trip);
    assert_eq!(trips[0].destinations[0].sea_area_name, "Perairan Sabang Banda Aceh");

    // Isolasi Operator untuk load_case_trips.
    assert!(
        load_case_trips(&pool, op_b, case_id, now(), now() + TimeDelta::hours(72))
            .await
            .unwrap()
            .is_empty()
    );

    // load_active_trip: cocok, non-aktif, batal, atau Operator lain.
    let loaded = load_active_trip(&pool, op_a, case_id, active_trip)
        .await
        .unwrap();
    assert_eq!(loaded.id, active_trip);
    assert_eq!(loaded.destinations.len(), 1);

    assert!(matches!(
        load_active_trip(&pool, op_a, case_id, inactive_trip).await,
        Err(TripDataError::NotFound)
    ));
    assert!(matches!(
        load_active_trip(&pool, op_a, case_id, cancelled_trip).await,
        Err(TripDataError::NotFound)
    ));
    assert!(matches!(
        load_active_trip(&pool, op_b, case_id, active_trip).await,
        Err(TripDataError::NotFound)
    ));

    // Destinasi hilang di Rute Trip aktif -> keduanya mengembalikan IncompleteRoute.
    let broken_route = insert_route(&pool, op_a, "Rusak", &[Uuid::new_v4()], 0).await;
    let broken_trip = insert_trip(&pool, op_a, broken_route, v_a, now() + TimeDelta::hours(10), "scheduled").await;
    link_case_trip(&pool, op_a, case_id, broken_trip, true).await;

    assert!(matches!(
        load_case_trips(&pool, op_a, case_id, now(), now() + TimeDelta::hours(72)).await,
        Err(TripDataError::IncompleteRoute { route_id }) if route_id == broken_route
    ));
    assert!(matches!(
        load_active_trip(&pool, op_a, case_id, broken_trip).await,
        Err(TripDataError::IncompleteRoute { route_id }) if route_id == broken_route
    ));
}

#[sqlx::test]
async fn load_alternative_routes_excludes_current_foreign_and_incomplete_candidates(pool: PgPool) {
    let op_a = insert_operator(&pool, "Sabang A").await;
    let op_b = insert_operator(&pool, "Sabang B").await;

    let v_a = insert_vessel(&pool, op_a, "KM Weh", 2.0).await;
    let d_rondo = insert_destination(&pool, op_a, "Pulau Rondo", "P.A.04").await;
    let d_rubiah = insert_destination(&pool, op_a, "Pulau Rubiah", "P.A.04").await;
    let d_foreign = insert_destination(&pool, op_b, "Pulau Asing", "P.A.04").await;

    let current_route = insert_route(&pool, op_a, "Rondo", &[d_rondo], 0).await;
    let cheap_alt = insert_route(&pool, op_a, "Rubiah Hemat", &[d_rubiah], 50_000).await;
    let pricey_alt = insert_route(&pool, op_a, "Rubiah Plus", &[d_rubiah], 150_000).await;
    let _missing_dest_alt = insert_route(&pool, op_a, "Rusak Hilang", &[d_rubiah, Uuid::new_v4()], 10_000).await;
    let _foreign_dest_alt = insert_route(&pool, op_a, "Rusak Asing", &[d_rubiah, d_foreign], 20_000).await;
    let _other_op_route = insert_route(&pool, op_b, "Rute B", &[d_foreign], 0).await;

    let case_id = insert_case(&pool, op_a).await;
    let trip_id = insert_trip(&pool, op_a, current_route, v_a, now() + TimeDelta::hours(12), "scheduled").await;
    link_case_trip(&pool, op_a, case_id, trip_id, true).await;

    let candidates = load_alternative_routes(&pool, op_a, case_id, trip_id)
        .await
        .unwrap();
    let ids: Vec<Uuid> = candidates.iter().map(|c| c.id).collect();
    assert_eq!(ids, vec![cheap_alt, pricey_alt]);
    assert_eq!(candidates[0].name, "Rubiah Hemat");
    assert_eq!(candidates[0].extra_cost, 50_000);
    assert_eq!(candidates[0].trip.id, trip_id);
    assert_eq!(candidates[0].trip.vessel_id, v_a);
    assert_eq!(candidates[0].trip.vessel_max_wave_m, 2.0);
    assert_eq!(candidates[0].trip.destinations.len(), 1);
    assert_eq!(candidates[0].trip.destinations[0].id, d_rubiah);
    assert_eq!(
        candidates[0].trip.destinations[0].sea_area_name,
        "Perairan Sabang Banda Aceh"
    );

    // Operator lain tidak bisa membaca Trip/Rute Operator A.
    assert!(matches!(
        load_alternative_routes(&pool, op_b, case_id, trip_id).await,
        Err(TripDataError::NotFound)
    ));
}
