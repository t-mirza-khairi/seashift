mod common;

use axum::http::StatusCode;
use chrono::{DateTime, TimeDelta, Utc};
use common::{call, register};
use seashift::{cases::open_case_for_simulation, weather::Warning};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};

const SABANG: &str = "Perairan Sabang Banda Aceh";

struct Fixture {
    cookie: String,
    operator_id: Uuid,
    route_id: Uuid,
    vessel_id: Uuid,
    destination_ids: Vec<Uuid>,
    trip_id: Uuid,
}

async fn add_vessel(pool: &PgPool, operator_id: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
         VALUES ($1, $2, 'open_deck', 12, 1.5) RETURNING id",
    )
    .bind(operator_id)
    .bind(name)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn add_destination(pool: &PgPool, operator_id: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO destinations (operator_id, name, sea_area_code)
         VALUES ($1, $2, 'P.A.04') RETURNING id",
    )
    .bind(operator_id)
    .bind(name)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn add_route(pool: &PgPool, operator_id: Uuid, name: &str, destinations: &[Uuid]) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO routes (operator_id, name, destination_ids) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(operator_id)
    .bind(name)
    .bind(destinations)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Satu Operator dengan satu Trip besok; semua namanya berakhiran `tag`.
async fn seed(pool: &PgPool, tag: &str, participants: i32) -> Fixture {
    seashift::session::migrate(pool).await.unwrap();
    let email = format!("owner@{}.id", tag.to_lowercase());
    let cookie = register(pool, &email, &format!("Operator {tag}"))
        .await
        .cookie()
        .to_string();
    let operator_id: Uuid = sqlx::query_scalar("SELECT operator_id FROM users WHERE email = $1")
        .bind(&email)
        .fetch_one(pool)
        .await
        .unwrap();
    let vessel_id = add_vessel(pool, operator_id, &format!("KM {tag}")).await;
    // Nama sengaja tidak urut abjad: yang dipakai harus urutan kunjungan di Rute.
    let destination_ids = vec![
        add_destination(pool, operator_id, &format!("Rubiah {tag}")).await,
        add_destination(pool, operator_id, &format!("Iboih {tag}")).await,
    ];
    let route_id = add_route(pool, operator_id, &format!("Rute {tag}"), &destination_ids).await;
    let trip_id: Uuid = sqlx::query_scalar(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
         VALUES ($1, $2, $3, now() + interval '1 day') RETURNING id",
    )
    .bind(operator_id)
    .bind(route_id)
    .bind(vessel_id)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO participants (operator_id, trip_id, name, whatsapp, amount_paid)
         SELECT $1, $2, 'Peserta ' || n, '6281234567890', 500000 FROM generate_series(1, $3) n",
    )
    .bind(operator_id)
    .bind(trip_id)
    .bind(participants)
    .execute(pool)
    .await
    .unwrap();
    Fixture {
        cookie,
        operator_id,
        route_id,
        vessel_id,
        destination_ids,
        trip_id,
    }
}

async fn simulate(pool: &PgPool, operator_id: Uuid, category: &str, wave_max_m: f64) -> Uuid {
    let now = Utc::now();
    let warnings = [Warning {
        sea_area_name: SABANG.into(),
        category: category.into(),
        wave_max_m,
        valid_from: now,
        valid_until: now + TimeDelta::hours(48),
    }];
    open_case_for_simulation(pool, operator_id, &warnings, now)
        .await
        .unwrap()
        .expect("Kasus dibuka")
        .id
}

async fn add_option(
    pool: &PgPool,
    fx: &Fixture,
    case_id: Uuid,
    id: u128,
    kind: &str,
    departure: Option<DateTime<Utc>>,
    vessel: Option<Uuid>,
    route: Option<Uuid>,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO trip_options (id, operator_id, case_id, trip_id, kind, new_departure_at,
                                   new_vessel_id, new_route_id, cash_simulation, summary)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, '{}', 'Ringkasan') RETURNING id",
    )
    .bind(Uuid::from_u128(id))
    .bind(fx.operator_id)
    .bind(case_id)
    .bind(fx.trip_id)
    .bind(kind)
    .bind(departure)
    .bind(vessel)
    .bind(route)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn detail(pool: &PgPool, cookie: &str, case_id: Uuid) -> Value {
    let res = call(pool, "GET", &format!("/api/cases/{case_id}"), cookie, Value::Null).await;
    assert_eq!(res.status, StatusCode::OK);
    res.body
}

#[sqlx::test]
async fn trip_has_identity_and_wave_reason_without_other_operator_data(pool: PgPool) {
    let weh = seed(&pool, "Weh", 3).await;
    let asing = seed(&pool, "Asing", 5).await;
    let case_id = simulate(&pool, weh.operator_id, "sedang", 2.5).await;
    let foreign_case = simulate(&pool, asing.operator_id, "sedang", 2.5).await;
    // `routes.destination_ids` tidak punya foreign key, jadi ID Operator lain bisa saja tersimpan.
    sqlx::query("UPDATE routes SET destination_ids = destination_ids || $3 WHERE operator_id = $1 AND id = $2")
        .bind(weh.operator_id)
        .bind(weh.route_id)
        .bind(&asing.destination_ids)
        .execute(&pool)
        .await
        .unwrap();

    let body = detail(&pool, &weh.cookie, case_id).await;
    assert_eq!(body["trips"].as_array().unwrap().len(), 1);
    let trip = &body["trips"][0];
    assert_eq!(trip["trip_id"], json!(weh.trip_id));
    assert_eq!(trip["route_name"], "Rute Weh");
    assert_eq!(trip["vessel_name"], "KM Weh");
    assert_eq!(trip["participant_count"], 3);
    assert_eq!(
        trip["destinations"],
        json!([
            {"id": weh.destination_ids[0], "name": "Rubiah Weh"},
            {"id": weh.destination_ids[1], "name": "Iboih Weh"},
        ])
    );
    assert_eq!(
        trip["reasons"],
        json!([{"kind": "wave", "sea_area_name": SABANG, "wave_max_m": 2.5, "vessel_max_wave_m": 1.5}])
    );
    assert!(!body.to_string().contains("Asing"));

    let foreign = call(
        &pool,
        "GET",
        &format!("/api/cases/{foreign_case}"),
        &weh.cookie,
        Value::Null,
    )
    .await;
    assert_eq!(foreign.status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn options_have_names_and_fixed_order(pool: PgPool) {
    let fx = seed(&pool, "Weh", 1).await;
    let case_id = simulate(&pool, fx.operator_id, "sedang", 2.5).await;
    let vessel_a = add_vessel(&pool, fx.operator_id, "KM Aceh").await;
    let vessel_z = add_vessel(&pool, fx.operator_id, "KM Zaitun").await;
    let route = add_route(&pool, fx.operator_id, "Rute Teluk", &fx.destination_ids).await;
    let day = |n| Some(Utc::now() + TimeDelta::days(n));

    // ID dibuat berlawanan dengan urutan yang diharapkan.
    add_option(&pool, &fx, case_id, 1, "cancel", None, None, None).await;
    add_option(&pool, &fx, case_id, 2, "reroute", None, None, Some(route)).await;
    add_option(&pool, &fx, case_id, 3, "swap_vessel", None, Some(vessel_z), None).await;
    add_option(&pool, &fx, case_id, 4, "swap_vessel", None, Some(vessel_a), None).await;
    add_option(&pool, &fx, case_id, 5, "postpone", day(5), None, None).await;
    add_option(&pool, &fx, case_id, 6, "postpone", day(3), None, None).await;

    let body = detail(&pool, &fx.cookie, case_id).await;
    let options: Vec<Value> = body["trips"][0]["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| json!([o["id"], o["kind"], o["new_vessel_name"], o["new_route_name"]]))
        .collect();
    let id = Uuid::from_u128;
    assert_eq!(
        json!(options),
        json!([
            [id(6), "postpone", null, null],
            [id(5), "postpone", null, null],
            [id(4), "swap_vessel", "KM Aceh", null],
            [id(3), "swap_vessel", "KM Zaitun", null],
            [id(2), "reroute", null, "Rute Teluk"],
            [id(1), "cancel", null, null],
        ])
    );
}

/// Menyetujui satu opsi, lalu memastikan identitas dan alasan Trip sama seperti sebelumnya.
async fn assert_origin_survives_approval(pool: &PgPool, fx: &Fixture, case_id: Uuid, option: Uuid) {
    let before = detail(pool, &fx.cookie, case_id).await;
    let approved = call(
        pool,
        "POST",
        &format!("/api/cases/{case_id}/approve"),
        &fx.cookie,
        json!({
            "decisions": [{"trip_id": fx.trip_id, "trip_option_id": option}],
            "response_deadline": Utc::now() + TimeDelta::hours(6),
        }),
    )
    .await;
    assert_eq!(approved.status, StatusCode::OK);

    let after = detail(pool, &fx.cookie, case_id).await;
    assert_eq!(after["trips"][0]["decision"], json!(option));
    for field in ["route_name", "vessel_name", "destinations", "reasons"] {
        assert_eq!(after["trips"][0][field], before["trips"][0][field], "{field}");
    }
}

#[sqlx::test]
async fn original_vessel_and_reason_survive_vessel_swap(pool: PgPool) {
    let fx = seed(&pool, "Weh", 1).await;
    let case_id = simulate(&pool, fx.operator_id, "sedang", 2.5).await;
    let vessel = add_vessel(&pool, fx.operator_id, "KM Besar").await;
    sqlx::query("UPDATE vessels SET max_wave_m = 3.0 WHERE id = $1")
        .bind(vessel)
        .execute(&pool)
        .await
        .unwrap();
    let option = add_option(&pool, &fx, case_id, 1, "swap_vessel", None, Some(vessel), None).await;
    assert_origin_survives_approval(&pool, &fx, case_id, option).await;

    let current: Uuid = sqlx::query_scalar("SELECT vessel_id FROM trips WHERE id = $1")
        .bind(fx.trip_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(current, vessel);
    assert_ne!(current, fx.vessel_id);
}

#[sqlx::test]
async fn original_route_survives_reroute(pool: PgPool) {
    let fx = seed(&pool, "Weh", 1).await;
    let case_id = simulate(&pool, fx.operator_id, "sedang", 2.5).await;
    let destination = add_destination(&pool, fx.operator_id, "Teluk").await;
    // Badainya di Perairan Sabang, jadi Rute pengganti harus di Perairan lain.
    sqlx::query(
        "WITH s AS (INSERT INTO sea_areas (code, name) VALUES ('P.T.01', 'Perairan Teluk') RETURNING code)
         UPDATE destinations SET sea_area_code = s.code FROM s WHERE id = $1",
    )
    .bind(destination)
    .execute(&pool)
    .await
    .unwrap();
    let route = add_route(&pool, fx.operator_id, "Rute Teluk", &[destination]).await;
    let option = add_option(&pool, &fx, case_id, 1, "reroute", None, None, Some(route)).await;
    assert_origin_survives_approval(&pool, &fx, case_id, option).await;
}

#[sqlx::test]
async fn new_trigger_replaces_reasons_of_open_case(pool: PgPool) {
    let fx = seed(&pool, "Weh", 1).await;
    let case_id = simulate(&pool, fx.operator_id, "sedang", 2.5).await;
    // Simulasi Badai dibatasi sekali per menit.
    sqlx::query("UPDATE triggers SET created_at = created_at - interval '5 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(simulate(&pool, fx.operator_id, "tinggi", 4.0).await, case_id);

    let body = detail(&pool, &fx.cookie, case_id).await;
    let reasons = body["trips"][0]["reasons"].as_array().unwrap();
    assert_eq!(reasons.len(), 1);
    assert_eq!(reasons[0]["wave_max_m"], 4.0);
}

#[sqlx::test]
async fn sailing_notice_reasons_name_closed_destination_and_vessel_type(pool: PgPool) {
    let fx = seed(&pool, "Weh", 1).await;
    let (from, until) = (Utc::now(), Utc::now() + TimeDelta::hours(48));
    let closed = fx.destination_ids[1];
    let notice_id: Uuid = sqlx::query_scalar(
        "INSERT INTO sailing_notices (operator_id, file_path, closed_destination_ids,
                                      valid_from, valid_until, confidence)
         VALUES ($1, 'maklumat.png', $2, $3, $4, 'high') RETURNING id",
    )
    .bind(fx.operator_id)
    .bind(vec![closed])
    .bind(from)
    .bind(until)
    .fetch_one(&pool)
    .await
    .unwrap();
    let confirmed = call(
        &pool,
        "POST",
        &format!("/api/sailing-notices/{notice_id}/confirm"),
        &fx.cookie,
        json!({
            "closed_destination_ids": [closed],
            "closed_vessel_types": ["open_deck"],
            "valid_from": from,
            "valid_until": until,
        }),
    )
    .await;
    assert_eq!(confirmed.status, StatusCode::ACCEPTED);
    let case_id: Uuid = confirmed.body["case_id"].as_str().unwrap().parse().unwrap();

    let body = detail(&pool, &fx.cookie, case_id).await;
    assert_eq!(
        body["trips"][0]["reasons"],
        json!([
            {"kind": "notice_destination", "destination_id": closed},
            {"kind": "notice_vessel_type", "vessel_type": "open_deck"},
        ])
    );
}

async fn list(pool: &PgPool, cookie: &str) -> Vec<Value> {
    let res = call(pool, "GET", "/api/cases", cookie, Value::Null).await;
    assert_eq!(res.status, StatusCode::OK);
    res.body.as_array().unwrap().clone()
}

fn time(value: &Value) -> DateTime<Utc> {
    value.as_str().unwrap().parse().unwrap()
}

async fn departure(pool: &PgPool, trip_id: Uuid) -> DateTime<Utc> {
    sqlx::query_scalar("SELECT departure_at FROM trips WHERE id = $1")
        .bind(trip_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Menambah Trip dengan Kapal yang sama, `hours` jam dari sekarang.
async fn add_trip(pool: &PgPool, fx: &Fixture, route_id: Uuid, hours: i32) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
         VALUES ($1, $2, $3, now() + make_interval(hours => $4)) RETURNING id",
    )
    .bind(fx.operator_id)
    .bind(route_id)
    .bind(fx.vessel_id)
    .bind(hours)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn list_has_active_trip_names_and_next_departure_per_operator(pool: PgPool) {
    let weh = seed(&pool, "Weh", 3).await;
    let asing = seed(&pool, "Asing", 1).await;
    let pagi = add_route(&pool, weh.operator_id, "Rute Pagi", &weh.destination_ids).await;
    let early = add_trip(&pool, &weh, pagi, 6).await;
    let late = add_trip(&pool, &weh, weh.route_id, 30).await;
    let case_id = simulate(&pool, weh.operator_id, "sedang", 2.5).await;
    let foreign_case = simulate(&pool, asing.operator_id, "sedang", 2.5).await;

    let cases = list(&pool, &weh.cookie).await;
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0]["id"], json!(case_id));
    assert_eq!(cases[0]["trip_count"], 3);
    assert_eq!(
        cases[0]["trip_names"],
        json!(["Rute Pagi", "Rute Weh", "Rute Weh"])
    );
    assert_eq!(
        time(&cases[0]["next_departure_at"]),
        departure(&pool, early).await
    );

    let foreign = list(&pool, &asing.cookie).await;
    assert_eq!(foreign.len(), 1);
    assert_eq!(foreign[0]["id"], json!(foreign_case));
    assert_eq!(foreign[0]["trip_names"], json!(["Rute Asing"]));

    // Trip nonaktif tidak dihitung, dan Rute baru di `trips` tidak mengganti nama asal.
    sqlx::query("UPDATE case_trips SET active = false WHERE case_id = $1 AND trip_id = ANY($2)")
        .bind(case_id)
        .bind(vec![early, late])
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE trips SET route_id = $2 WHERE id = $1")
        .bind(weh.trip_id)
        .bind(pagi)
        .execute(&pool)
        .await
        .unwrap();
    let cases = list(&pool, &weh.cookie).await;
    assert_eq!(cases[0]["trip_count"], 1);
    assert_eq!(cases[0]["trip_names"], json!(["Rute Weh"]));
    assert_eq!(
        time(&cases[0]["next_departure_at"]),
        departure(&pool, weh.trip_id).await
    );
}

#[sqlx::test]
async fn list_keeps_case_without_active_trips(pool: PgPool) {
    let fx = seed(&pool, "Weh", 1).await;
    let case_id = simulate(&pool, fx.operator_id, "sedang", 2.5).await;
    sqlx::query("UPDATE case_trips SET active = false WHERE case_id = $1")
        .bind(case_id)
        .execute(&pool)
        .await
        .unwrap();

    let cases = list(&pool, &fx.cookie).await;
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0]["id"], json!(case_id));
    assert_eq!(cases[0]["trip_count"], 0);
    assert_eq!(cases[0]["trip_names"], json!([]));
    assert_eq!(cases[0]["next_departure_at"], Value::Null);
}

#[sqlx::test]
async fn list_last_trigger_moves_when_new_trigger_joins_same_case(pool: PgPool) {
    let fx = seed(&pool, "Weh", 1).await;
    let case_id = simulate(&pool, fx.operator_id, "sedang", 2.5).await;
    // Mundurkan waktunya supaya simulasi kedua lolos batas satu per menit.
    for table in ["triggers", "cases"] {
        sqlx::query(&format!(
            "UPDATE {table} SET created_at = created_at - interval '1 hour' WHERE operator_id = $1"
        ))
        .bind(fx.operator_id)
        .execute(&pool)
        .await
        .unwrap();
    }
    let before = list(&pool, &fx.cookie).await;

    assert_eq!(
        simulate(&pool, fx.operator_id, "tinggi", 3.5).await,
        case_id
    );

    let after = list(&pool, &fx.cookie).await;
    assert_eq!(after.len(), 1);
    assert_eq!(after[0]["created_at"], before[0]["created_at"]);
    let moved = time(&after[0]["last_trigger_at"]) - time(&before[0]["last_trigger_at"]);
    assert!(moved >= TimeDelta::minutes(59), "{moved}");
}
