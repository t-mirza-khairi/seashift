//! Persetujuan memeriksa ulang Kapal terhadap data terbaru dan keputusan lain (#188).

mod common;

use axum::http::StatusCode;
use chrono::{DateTime, TimeDelta, Utc};
use common::{Reply, SeededCase, call, register, seed_case};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};

async fn setup(pool: &PgPool) -> (String, SeededCase) {
    seashift::session::migrate(pool).await.unwrap();
    let owner = register(pool, "owner@a.id", "Sabang A").await;
    let case = seed_case(pool, "owner@a.id").await;
    // Badai 2,5 m sejak sekarang sampai dua hari lagi; batas KM Weh 1,5 m.
    sqlx::query(
        "UPDATE triggers SET simulated_warnings = jsonb_build_array(jsonb_build_object(
             'sea_area_name', 'Perairan Sabang Banda Aceh', 'category', 'sedang', 'wave_max_m', 2.5,
             'valid_from', now(), 'valid_until', now() + interval '2 days'))",
    )
    .execute(pool)
    .await
    .unwrap();
    // Besok pukul 12.00 WIB, supaya Trip satu jam kemudian selalu di hari WIB yang sama.
    sqlx::query(
        "UPDATE trips SET departure_at =
             (date_trunc('day', now() AT TIME ZONE 'Asia/Jakarta') + interval '36 hours') AT TIME ZONE 'Asia/Jakarta'",
    )
    .execute(pool)
    .await
    .unwrap();
    (owner.cookie().to_string(), case)
}

async fn add_vessel(pool: &PgPool, case: &SeededCase, name: &str, max_wave_m: f64) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
         VALUES ($1, $2, 'cabin', 20, $3::numeric) RETURNING id",
    )
    .bind(case.operator_id)
    .bind(name)
    .bind(max_wave_m)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Trip lain satu jam setelah Trip pertama, dengan Rute yang sama dan Kapal `vessel_id`.
async fn add_trip(pool: &PgPool, case: &SeededCase, vessel_id: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
         SELECT operator_id, route_id, $2, departure_at + interval '1 hour' FROM trips WHERE id = $1 RETURNING id",
    )
    .bind(case.trip_id)
    .bind(vessel_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn add_to_case(pool: &PgPool, case: &SeededCase, trip_id: Uuid) -> SeededCase {
    sqlx::query("INSERT INTO case_trips (case_id, trip_id, operator_id) VALUES ($1, $2, $3)")
        .bind(case.case_id)
        .bind(trip_id)
        .bind(case.operator_id)
        .execute(pool)
        .await
        .unwrap();
    SeededCase { trip_id, ..*case }
}

async fn swap_option(pool: &PgPool, trip: &SeededCase, vessel_id: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO trip_options (operator_id, case_id, trip_id, kind, new_vessel_id, cash_simulation, summary)
         VALUES ($1, $2, $3, 'swap_vessel', $4, '{}', 'Ganti') RETURNING id",
    )
    .bind(trip.operator_id)
    .bind(trip.case_id)
    .bind(trip.trip_id)
    .bind(vessel_id)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn approve(pool: &PgPool, cookie: &str, decisions: &[(&SeededCase, Uuid)]) -> Reply {
    let path = format!("/api/cases/{}/approve", decisions[0].0.case_id);
    let list: Vec<Value> = decisions
        .iter()
        .map(|(trip, option)| json!({"trip_id": trip.trip_id, "trip_option_id": option}))
        .collect();
    let body = json!({"decisions": list, "response_deadline": Utc::now() + TimeDelta::hours(6)});
    call(pool, "POST", &path, cookie, body).await
}

/// Semua yang bisa diubah persetujuan: status Kasus, Trip, jumlah keputusan, tautan, dan pesan.
async fn snapshot(pool: &PgPool) -> Value {
    sqlx::query_scalar(
        "SELECT jsonb_build_object(
             'cases', (SELECT jsonb_agg(to_jsonb(c) ORDER BY c.id) FROM cases c),
             'case_trips', (SELECT jsonb_agg(to_jsonb(ct) ORDER BY ct.trip_id) FROM case_trips ct),
             'trips', (SELECT jsonb_agg(to_jsonb(t) ORDER BY t.id) FROM trips t),
             'links', (SELECT count(*) FROM option_links),
             'outbox', (SELECT count(*) FROM outbox_messages))",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn assert_refused(pool: &PgPool, cookie: &str, decisions: &[(&SeededCase, Uuid)], words: &[&str]) {
    let before = snapshot(pool).await;
    let res = approve(pool, cookie, decisions).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{words:?}: {}", res.body);
    assert_eq!(res.body["error"]["code"], "decision_outdated");
    let message = res.body["error"]["message"].as_str().unwrap();
    for word in words {
        assert!(message.contains(word), "'{word}' tidak ada di: {message}");
    }
    assert_eq!(snapshot(pool).await, before, "persetujuan yang ditolak tidak boleh mengubah data");
}

#[sqlx::test]
async fn two_trips_in_one_case_cannot_take_the_same_vessel(pool: PgPool) {
    let (owner, first) = setup(&pool).await;
    first.add_participant(&pool, "Rina Putri", "6281200000001", None).await;
    let small = add_vessel(&pool, &first, "KM Kecil", 1.5).await;
    let trip = add_trip(&pool, &first, small).await;
    let second = add_to_case(&pool, &first, trip).await;
    let big = add_vessel(&pool, &first, "KM Besar", 3.0).await;
    let first_swap = swap_option(&pool, &first, big).await;
    let second_swap = swap_option(&pool, &second, big).await;
    let second_cancel = second.add_option(&pool, "cancel", None, "Batal").await;

    let both = [(&first, first_swap), (&second, second_swap)];
    assert_refused(&pool, &owner, &both, &["Trip Rubiah", "KM Besar", "sudah dipakai"]).await;

    // Opsi yang sama tetap sah bila hanya satu Trip yang memakainya.
    let one = [(&first, first_swap), (&second, second_cancel)];
    let res = approve(&pool, &owner, &one).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

#[sqlx::test]
async fn trips_with_same_route_and_time_share_a_vessel_while_everyone_fits(pool: PgPool) {
    let (owner, first) = setup(&pool).await;
    let small = add_vessel(&pool, &first, "KM Kecil", 1.5).await;
    let trip = add_trip(&pool, &first, small).await;
    sqlx::query("UPDATE trips SET departure_at = (SELECT departure_at FROM trips WHERE id = $2) WHERE id = $1")
        .bind(trip)
        .bind(first.trip_id)
        .execute(&pool)
        .await
        .unwrap();
    let second = add_to_case(&pool, &first, trip).await;
    first.add_participant(&pool, "Rina Putri", "6281200000001", None).await;
    for name in ["Budi Santoso", "Sari Dewi"] {
        second.add_participant(&pool, name, "6281200000002", None).await;
    }
    let big = add_vessel(&pool, &first, "KM Besar", 3.0).await;
    let both = [
        (&first, swap_option(&pool, &first, big).await),
        (&second, swap_option(&pool, &second, big).await),
    ];
    let set_capacity = async |capacity: i32| {
        sqlx::query("UPDATE vessels SET capacity = $2 WHERE id = $1")
            .bind(big)
            .bind(capacity)
            .execute(&pool)
            .await
            .unwrap();
    };

    // Masing-masing Trip muat, tetapi gabungannya tiga orang tidak.
    set_capacity(2).await;
    assert_refused(&pool, &owner, &both, &["KM Besar", "kapasitasnya 2 orang", "itu 3"]).await;

    // Jam sama tetapi Rute berbeda tetap bentrok.
    set_capacity(3).await;
    let old_route: Uuid = sqlx::query_scalar(
        "WITH old AS (SELECT route_id FROM trips WHERE id = $1),
         r AS (INSERT INTO routes (operator_id, name, destination_ids)
               SELECT operator_id, 'Iboih', destination_ids FROM routes, old WHERE id = old.route_id
               RETURNING id)
         UPDATE trips SET route_id = r.id FROM r, old WHERE trips.id = $1 RETURNING old.route_id",
    )
    .bind(trip)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_refused(&pool, &owner, &both, &["KM Besar", "sudah dipakai"]).await;
    sqlx::query("UPDATE trips SET route_id = $2 WHERE id = $1")
        .bind(trip)
        .bind(old_route)
        .execute(&pool)
        .await
        .unwrap();

    let res = approve(&pool, &owner, &both).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

#[sqlx::test]
async fn vessel_changed_after_draft_is_refused_for_every_option_kind(pool: PgPool) {
    let (owner, case) = setup(&pool).await;
    for name in ["Rina Putri", "Budi Santoso"] {
        case.add_participant(&pool, name, "6281200000001", None).await;
    }
    let big = add_vessel(&pool, &case, "KM Besar", 3.0).await;
    let (weh, departure): (Uuid, DateTime<Utc>) =
        sqlx::query_as("SELECT vessel_id, departure_at FROM trips WHERE id = $1")
            .bind(case.trip_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    // Rute di Perairan lain, jadi tidak terkena badai. Hari tundanya juga sudah lewat masa badai.
    let bay: Uuid = sqlx::query_scalar(
        "WITH s AS (INSERT INTO sea_areas (code, name) VALUES ('P.T.01', 'Perairan Teluk') RETURNING code),
         d AS (INSERT INTO destinations (operator_id, name, sea_area_code)
               SELECT $1, 'Teluk', code FROM s RETURNING id)
         INSERT INTO routes (operator_id, name, destination_ids)
         SELECT $1, 'Teluk', ARRAY[id] FROM d RETURNING id",
    )
    .bind(case.operator_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let later = departure + TimeDelta::days(5);
    let swap = swap_option(&pool, &case, big).await;
    let postpone = case.add_option(&pool, "postpone", Some(later), "Tunda").await;
    let reroute: Uuid = sqlx::query_scalar(
        "INSERT INTO trip_options (operator_id, case_id, trip_id, kind, new_route_id, cash_simulation, summary)
         VALUES ($1, $2, $3, 'reroute', $4, '{}', 'Alih') RETURNING id",
    )
    .bind(case.operator_id)
    .bind(case.case_id)
    .bind(case.trip_id)
    .bind(bay)
    .fetch_one(&pool)
    .await
    .unwrap();

    for (option, vessel, name, sails_at) in [
        (swap, big, "KM Besar", departure),
        (postpone, weh, "KM Weh", later),
        (reroute, weh, "KM Weh", departure),
    ] {
        let decision = [(&case, option)];

        let other = add_trip(&pool, &case, vessel).await;
        sqlx::query("UPDATE trips SET departure_at = $2 WHERE id = $1")
            .bind(other)
            .bind(sails_at + TimeDelta::hours(1))
            .execute(&pool)
            .await
            .unwrap();
        assert_refused(&pool, &owner, &decision, &[name, "sudah dipakai"]).await;
        // Trip yang dibatalkan tidak memakai Kapal.
        sqlx::query("UPDATE trips SET status = 'cancelled' WHERE id = $1")
            .bind(other)
            .execute(&pool)
            .await
            .unwrap();

        sqlx::query("UPDATE vessels SET capacity = 1 WHERE id = $1")
            .bind(vessel)
            .execute(&pool)
            .await
            .unwrap();
        assert_refused(&pool, &owner, &decision, &[name, "kapasitasnya 1 orang"]).await;
        sqlx::query("UPDATE vessels SET capacity = 20 WHERE id = $1")
            .bind(vessel)
            .execute(&pool)
            .await
            .unwrap();
    }

    // Batas gelombang turun di bawah badai, lalu pulih.
    sqlx::query("UPDATE vessels SET max_wave_m = 0.5 WHERE id = $1")
        .bind(big)
        .execute(&pool)
        .await
        .unwrap();
    assert_refused(&pool, &owner, &[(&case, swap)], &["KM Besar", "terdampak"]).await;
    sqlx::query("UPDATE vessels SET max_wave_m = 3.0 WHERE id = $1")
        .bind(big)
        .execute(&pool)
        .await
        .unwrap();
    // Peringatan kini juga mencakup hari tunda dan Perairan Rute pengganti.
    sqlx::query(
        "UPDATE triggers SET simulated_warnings = simulated_warnings || jsonb_build_array(
             jsonb_build_object('sea_area_name', 'Perairan Teluk', 'category', 'sedang', 'wave_max_m', 2.5,
                 'valid_from', now(), 'valid_until', now() + interval '9 days'),
             jsonb_build_object('sea_area_name', 'Perairan Sabang Banda Aceh', 'category', 'sedang',
                 'wave_max_m', 2.5, 'valid_from', now(), 'valid_until', now() + interval '9 days'))",
    )
    .execute(&pool)
    .await
    .unwrap();
    for option in [postpone, reroute] {
        assert_refused(&pool, &owner, &[(&case, option)], &["KM Weh", "terdampak"]).await;
    }

    let res = approve(&pool, &owner, &[(&case, swap)]).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

#[sqlx::test]
async fn concurrent_approvals_of_two_cases_cannot_share_a_vessel(pool: PgPool) {
    let (owner, first) = setup(&pool).await;
    let small = add_vessel(&pool, &first, "KM Kecil", 1.5).await;
    let trip = add_trip(&pool, &first, small).await;
    let other_case: Uuid = sqlx::query_scalar(
        "WITH g AS (INSERT INTO triggers (operator_id, kind, simulated_warnings)
                    VALUES ($1, 'storm_simulation', '[]') RETURNING id)
         INSERT INTO cases (operator_id, trigger_id) SELECT $1, id FROM g RETURNING id",
    )
    .bind(first.operator_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let second = add_to_case(&pool, &SeededCase { case_id: other_case, ..first }, trip).await;
    let big = add_vessel(&pool, &first, "KM Besar", 3.0).await;
    let first_swap = swap_option(&pool, &first, big).await;
    let second_swap = swap_option(&pool, &second, big).await;

    // Kunci pada Trip menahan keduanya sebelum commit, jadi transaksinya pasti tumpang tindih.
    let mut hold = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM trips WHERE operator_id = $1 FOR UPDATE")
        .bind(first.operator_id)
        .execute(&mut *hold)
        .await
        .unwrap();
    let (a_decisions, b_decisions) = ([(&first, first_swap)], [(&second, second_swap)]);
    let release = async {
        for _ in 0..100 {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity
                 WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(&pool)
            .await
            .unwrap();
            if waiting == 2 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        hold.commit().await.unwrap();
    };
    let (a, b, ()) = tokio::join!(
        approve(&pool, &owner, &a_decisions),
        approve(&pool, &owner, &b_decisions),
        release,
    );

    let mut statuses = [a.status, b.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::CONFLICT], "{} {}", a.body, b.body);
    let using_big: i64 = sqlx::query_scalar("SELECT count(*) FROM trips WHERE vessel_id = $1")
        .bind(big)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(using_big, 1);
}
