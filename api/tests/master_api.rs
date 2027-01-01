mod common;

use axum::http::StatusCode;
use common::{call, invite, join, register};
use seashift::master::{
    MAX_NAME_CHARS, MAX_RUPIAH, MAX_VOUCHER_VALID_DAYS, MAX_VOUCHER_VALUE_PCT,
};
use serde_json::{Value, json};
use sqlx::PgPool;

const NO_ID: &str = "00000000-0000-0000-0000-000000000000";

/// Dua Operator yang sudah login: cookie Weh Dive dan cookie Rubiah Trip.
async fn two_operators(pool: &PgPool) -> (String, String) {
    seashift::session::migrate(pool).await.unwrap();
    let weh = register(pool, "budi@weh.id", "Weh Dive").await;
    let rubiah = register(pool, "sari@rubiah.id", "Rubiah Trip").await;
    (weh.cookie().to_string(), rubiah.cookie().to_string())
}

async fn create(pool: &PgPool, cookie: &str, path: &str, body: Value) -> Value {
    let res = call(pool, "POST", path, cookie, body).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    res.body
}

async fn list(pool: &PgPool, cookie: &str, path: &str) -> Value {
    let res = call(pool, "GET", path, cookie, Value::Null).await;
    assert_eq!(res.status, StatusCode::OK);
    res.body
}

async fn assert_error(
    pool: &PgPool,
    (method, path, cookie, body): (&str, &str, &str, Value),
    status: StatusCode,
    code: &str,
) {
    let res = call(pool, method, path, cookie, body.clone()).await;
    assert_eq!(res.status, status, "{method} {path} {body} -> {}", res.body);
    assert_eq!(res.body["error"]["code"], code);
}

async fn assert_invalid(pool: &PgPool, cookie: &str, path: &str, valid: &Value, field: &str, bad: Value) {
    let mut body = valid.clone();
    body[field] = bad;
    let req = ("POST", path, cookie, body);
    assert_error(pool, req, StatusCode::UNPROCESSABLE_ENTITY, "invalid_input").await;
}

/// Baris milik Operator lain dan ID yang tidak ada harus sama-sama 404.
async fn assert_hidden(pool: &PgPool, other: &str, collection: &str, id: &Value, body: &Value) {
    for id in [id.as_str().unwrap(), NO_ID, "bukan-uuid"] {
        let path = format!("{collection}/{id}");
        for req in [
            ("PUT", path.as_str(), other, body.clone()),
            ("DELETE", path.as_str(), other, Value::Null),
        ] {
            assert_error(pool, req, StatusCode::NOT_FOUND, "not_found").await;
        }
    }
}

fn vessel() -> Value {
    json!({"name": "KM Weh", "vessel_type": "open_deck", "capacity": 12, "max_wave_m": 1.25})
}

#[sqlx::test]
async fn vessel_crud_is_scoped_to_the_operator(pool: PgPool) {
    let (weh, rubiah) = two_operators(&pool).await;
    let saved = create(&pool, &weh, "/api/vessels", vessel()).await;
    let mut expected = vessel();
    expected["id"] = saved["id"].clone();
    assert_eq!(saved, expected);

    assert_hidden(&pool, &rubiah, "/api/vessels", &saved["id"], &vessel()).await;
    assert_eq!(list(&pool, &rubiah, "/api/vessels").await, json!([]));

    let path = format!("/api/vessels/{}", saved["id"].as_str().unwrap());
    expected["name"] = json!("KM Weh Jaya");
    expected["max_wave_m"] = json!(2.5);
    let res = call(&pool, "PUT", &path, &weh, expected.clone()).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body, expected);
    assert_eq!(list(&pool, &weh, "/api/vessels").await, json!([expected]));

    let res = call(&pool, "DELETE", &path, &weh, Value::Null).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(list(&pool, &weh, "/api/vessels").await, json!([]));
}

#[sqlx::test]
async fn vessel_rejects_invalid_input_and_anonymous(pool: PgPool) {
    let (weh, _) = two_operators(&pool).await;
    let too_long_name = "a".repeat(MAX_NAME_CHARS + 1);
    for (field, bad) in [
        ("name", json!("  ")),
        ("name", json!("a\u{0}")),
        ("name", json!(too_long_name)),
        ("vessel_type", json!("kapal_selam")),
        ("capacity", json!(0)),
        ("max_wave_m", json!(-0.1)),
        ("max_wave_m", json!(100)),
        ("capacity", Value::Null),
    ] {
        assert_invalid(&pool, &weh, "/api/vessels", &vessel(), field, bad).await;
    }
    let anonymous = ("POST", "/api/vessels", "", vessel());
    assert_error(&pool, anonymous, StatusCode::UNAUTHORIZED, "unauthorized").await;
}

async fn create_id(pool: &PgPool, cookie: &str, path: &str, body: Value) -> Value {
    create(pool, cookie, path, body).await["id"].clone()
}

fn destination(name: &str) -> Value {
    json!({"name": name, "sea_area_code": "P.A.04"})
}

fn route(destination_ids: &[&Value]) -> Value {
    json!({"name": "Rubiah–Iboih", "destination_ids": destination_ids, "extra_cost": 150000})
}

#[sqlx::test]
async fn destination_crud_is_scoped_to_the_operator(pool: PgPool) {
    let (weh, rubiah) = two_operators(&pool).await;
    let saved = create(&pool, &weh, "/api/destinations", destination("Rubiah")).await;
    assert_hidden(&pool, &rubiah, "/api/destinations", &saved["id"], &destination("X")).await;
    assert_eq!(list(&pool, &rubiah, "/api/destinations").await, json!([]));

    let path = format!("/api/destinations/{}", saved["id"].as_str().unwrap());
    let res = call(&pool, "PUT", &path, &weh, destination("Iboih")).await;
    assert_eq!(res.status, StatusCode::OK);
    let expected = json!([{"id": saved["id"], "name": "Iboih", "sea_area_code": "P.A.04"}]);
    assert_eq!(list(&pool, &weh, "/api/destinations").await, expected);

    let valid = destination("Rubiah");
    assert_invalid(&pool, &weh, "/api/destinations", &valid, "name", json!("")).await;
    assert_invalid(
        &pool,
        &weh,
        "/api/destinations",
        &valid,
        "name",
        json!("a".repeat(MAX_NAME_CHARS + 1)),
    )
    .await;
    assert_invalid(&pool, &weh, "/api/destinations", &valid, "sea_area_code", json!("X")).await;
}

#[sqlx::test]
async fn route_crud_keeps_order_and_only_uses_own_destinations(pool: PgPool) {
    let (weh, rubiah) = two_operators(&pool).await;
    let a = create_id(&pool, &weh, "/api/destinations", destination("Rubiah")).await;
    let b = create_id(&pool, &weh, "/api/destinations", destination("Iboih")).await;
    let foreign = create_id(&pool, &rubiah, "/api/destinations", destination("Rondo")).await;

    let saved = create(&pool, &weh, "/api/routes", route(&[&b, &a])).await;
    assert_eq!(saved["destination_ids"], json!([b, a]));
    assert_eq!(saved["extra_cost"], 150000);
    let own_body = route(&[&foreign]);
    assert_hidden(&pool, &rubiah, "/api/routes", &saved["id"], &own_body).await;
    assert_eq!(list(&pool, &rubiah, "/api/routes").await, json!([]));

    let valid = route(&[&a]);
    let too_long_name = "a".repeat(MAX_NAME_CHARS + 1);
    for (field, bad) in [
        ("destination_ids", json!([a, foreign])),
        ("destination_ids", json!([])),
        ("extra_cost", json!(-1)),
        ("extra_cost", json!(MAX_RUPIAH + 1)),
        ("extra_cost", json!(i64::MAX)),
        ("name", json!(" ")),
        ("name", json!(too_long_name)),
    ] {
        assert_invalid(&pool, &weh, "/api/routes", &valid, field, bad).await;
    }

    let path = format!("/api/routes/{}", saved["id"].as_str().unwrap());
    let put_foreign = ("PUT", path.as_str(), weh.as_str(), route(&[&foreign]));
    assert_error(&pool, put_foreign, StatusCode::UNPROCESSABLE_ENTITY, "invalid_input").await;
    let res = call(&pool, "PUT", &path, &weh, route(&[&a])).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(list(&pool, &weh, "/api/routes").await, json!([res.body]));

    // Destinasi yang masih dipakai Rute tidak bisa dihapus; setelah Rutenya dihapus, bisa.
    let used = format!("/api/destinations/{}", a.as_str().unwrap());
    let delete_used = ("DELETE", used.as_str(), weh.as_str(), Value::Null);
    assert_error(&pool, delete_used, StatusCode::CONFLICT, "in_use").await;
    for path in [&path, &used] {
        let res = call(&pool, "DELETE", path, &weh, Value::Null).await;
        assert_eq!(res.status, StatusCode::NO_CONTENT);
    }
}

/// Trip siap simpan beserta Rute dan Kapal milik Operator itu.
async fn trip(pool: &PgPool, cookie: &str) -> Value {
    let stop = create_id(pool, cookie, "/api/destinations", destination("Rubiah")).await;
    let route_id = create_id(pool, cookie, "/api/routes", route(&[&stop])).await;
    let vessel_id = create_id(pool, cookie, "/api/vessels", vessel()).await;
    json!({
        "route_id": route_id,
        "vessel_id": vessel_id,
        "departure_at": "2027-01-10T07:00:00+07:00",
        "vendor_costs": [
            {"name": "Dermaga", "amount": 200000, "refundable": false},
            {"name": "Katering", "amount": 750000, "refundable": true},
        ],
    })
}

fn participant() -> Value {
    json!({"name": "Ani", "whatsapp": "6281234567890", "amount_paid": 500000, "return_date": "2027-01-12"})
}

#[sqlx::test]
async fn trip_crud_saves_vendor_costs_and_is_scoped(pool: PgPool) {
    let (weh, rubiah) = two_operators(&pool).await;
    let body = trip(&pool, &weh).await;
    let foreign = trip(&pool, &rubiah).await;

    let saved = create(&pool, &weh, "/api/trips", body.clone()).await;
    assert_eq!(saved["status"], "scheduled");
    assert_eq!(saved["departure_at"], "2027-01-10T00:00:00Z");
    assert_eq!(saved["vendor_costs"], body["vendor_costs"]);
    assert_eq!(list(&pool, &weh, "/api/trips").await, json!([saved]));
    assert_eq!(list(&pool, &rubiah, "/api/trips").await, json!([]));
    assert_hidden(&pool, &rubiah, "/api/trips", &saved["id"], &foreign).await;

    let too_long_name = "a".repeat(MAX_NAME_CHARS + 1);
    for (field, bad) in [
        ("vessel_id", foreign["vessel_id"].clone()),
        ("route_id", foreign["route_id"].clone()),
        ("departure_at", json!("besok")),
        ("vendor_costs", json!([{"name": "Dermaga", "amount": -1, "refundable": true}])),
        ("vendor_costs", json!([{"name": "Dermaga", "amount": MAX_RUPIAH + 1, "refundable": true}])),
        ("vendor_costs", json!([{"name": "Dermaga", "amount": i64::MAX, "refundable": true}])),
        ("vendor_costs", json!([{"name": "", "amount": 1, "refundable": true}])),
        ("vendor_costs", json!([{"name": too_long_name, "amount": 1, "refundable": true}])),
    ] {
        assert_invalid(&pool, &weh, "/api/trips", &body, field, bad).await;
    }
    assert_eq!(list(&pool, &weh, "/api/trips").await, json!([saved]));

    // PUT tanpa vendor_costs mempertahankan Biaya Vendor; dengan vendor_costs menggantinya.
    let path = format!("/api/trips/{}", saved["id"].as_str().unwrap());
    let mut change = body.clone();
    change["departure_at"] = json!("2027-01-11T00:00:00Z");
    change.as_object_mut().unwrap().remove("vendor_costs");
    let res = call(&pool, "PUT", &path, &weh, change.clone()).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["departure_at"], "2027-01-11T00:00:00Z");
    assert_eq!(res.body["vendor_costs"], body["vendor_costs"]);
    change["vendor_costs"] = json!([]);
    let res = call(&pool, "PUT", &path, &weh, change).await;
    assert_eq!(res.body["vendor_costs"], json!([]));

    // Kapal yang masih dipakai Trip tidak bisa dihapus.
    let vessel_path = format!("/api/vessels/{}", body["vessel_id"].as_str().unwrap());
    let delete_vessel = ("DELETE", vessel_path.as_str(), weh.as_str(), Value::Null);
    assert_error(&pool, delete_vessel, StatusCode::CONFLICT, "in_use").await;
    let res = call(&pool, "DELETE", &path, &weh, Value::Null).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn participant_crud_is_scoped_to_the_trip_and_operator(pool: PgPool) {
    let (weh, rubiah) = two_operators(&pool).await;
    let body = trip(&pool, &weh).await;
    let trip_id = create_id(&pool, &weh, "/api/trips", body).await;
    let trip_path = format!("/api/trips/{}", trip_id.as_str().unwrap());
    let path = format!("{trip_path}/participants");

    let saved = create(&pool, &weh, &path, participant()).await;
    let mut expected = participant();
    expected["id"] = saved["id"].clone();
    expected["trip_id"] = trip_id;
    assert_eq!(saved, expected);
    assert_eq!(list(&pool, &weh, &path).await, json!([expected]));

    for req in [
        ("GET", path.as_str(), rubiah.as_str(), Value::Null),
        ("POST", path.as_str(), rubiah.as_str(), participant()),
    ] {
        assert_error(&pool, req, StatusCode::NOT_FOUND, "not_found").await;
    }
    assert_hidden(&pool, &rubiah, "/api/participants", &saved["id"], &participant()).await;

    let too_long_name = "a".repeat(MAX_NAME_CHARS + 1);
    for (field, bad) in [
        ("name", json!("")),
        ("name", json!(too_long_name)),
        ("whatsapp", json!("081234567890")),
        ("whatsapp", json!("62812")),
        ("whatsapp", json!("6281234567890\n")),
        ("amount_paid", json!(-1)),
        ("amount_paid", json!(MAX_RUPIAH + 1)),
        ("amount_paid", json!(i64::MAX)),
        ("amount_paid", json!(1.5)),
        ("return_date", json!("12-01-2027")),
        ("return_date", json!("-5000-01-01")),
    ] {
        assert_invalid(&pool, &weh, &path, &participant(), field, bad).await;
    }

    // Trip yang masih punya Peserta tidak bisa dihapus, supaya Jumlah Dibayar tidak hilang.
    let delete_trip = ("DELETE", trip_path.as_str(), weh.as_str(), Value::Null);
    assert_error(&pool, delete_trip, StatusCode::CONFLICT, "in_use").await;

    let own = format!("/api/participants/{}", saved["id"].as_str().unwrap());
    let mut ancient = participant();
    ancient["return_date"] = json!("-5000-01-01");
    let put_ancient = ("PUT", own.as_str(), weh.as_str(), ancient);
    assert_error(&pool, put_ancient, StatusCode::UNPROCESSABLE_ENTITY, "invalid_input").await;
    let change = json!({"name": "Ani S", "whatsapp": "6281234567890", "amount_paid": 0});
    let res = call(&pool, "PUT", &own, &weh, change).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["name"], "Ani S");
    assert_eq!(res.body["return_date"], Value::Null);
    for path in [&own, &trip_path] {
        let res = call(&pool, "DELETE", path, &weh, Value::Null).await;
        assert_eq!(res.status, StatusCode::NO_CONTENT);
    }
}

#[sqlx::test]
async fn only_owner_changes_cancellation_policy(pool: PgPool) {
    let (weh, rubiah) = two_operators(&pool).await;
    let token = invite(&pool, &weh).await;
    let admin = join(&pool, &token, "ani@weh.id").await.cookie().to_string();
    let path = "/api/cancellation-policy";
    let template = json!({
        "weather_refund_pct": 100,
        "voucher_value_pct": 110,
        "voucher_valid_days": 180,
        "cancel_default_choice": "voucher",
    });
    assert_eq!(list(&pool, &admin, path).await, template);

    let change = json!({
        "weather_refund_pct": 80,
        "voucher_value_pct": 125,
        "voucher_valid_days": 90,
        "cancel_default_choice": "refund",
    });
    let by_admin = ("PUT", path, admin.as_str(), change.clone());
    assert_error(&pool, by_admin, StatusCode::FORBIDDEN, "owner_only").await;
    assert_eq!(list(&pool, &weh, path).await, template);

    let res = call(&pool, "PUT", path, &weh, change.clone()).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body, change);
    assert_eq!(list(&pool, &admin, path).await, change);
    assert_eq!(list(&pool, &rubiah, path).await, template);

    for (field, bad) in [
        ("weather_refund_pct", json!(101)),
        ("weather_refund_pct", json!(-1)),
        ("voucher_value_pct", json!(-1)),
        ("voucher_value_pct", json!(MAX_VOUCHER_VALUE_PCT + 1)),
        ("voucher_value_pct", json!(i32::MAX)),
        ("voucher_valid_days", json!(0)),
        ("voucher_valid_days", json!(MAX_VOUCHER_VALID_DAYS + 1)),
        ("voucher_valid_days", json!(i32::MAX)),
        ("cancel_default_choice", json!("join")),
    ] {
        let mut body = change.clone();
        body[field] = bad;
        let req = ("PUT", path, weh.as_str(), body);
        assert_error(&pool, req, StatusCode::UNPROCESSABLE_ENTITY, "invalid_input").await;
    }
}

#[sqlx::test]
async fn malformed_json_returns_generic_error_without_serde_details(pool: PgPool) {
    let (weh, _) = two_operators(&pool).await;
    let res = call(
        &pool,
        "POST",
        "/api/vessels",
        &weh,
        json!({"name": "KM Weh", "vessel_type": "kapal_selam", "capacity": "bukan_angka", "max_wave_m": 1.25}),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["code"], "invalid_input");
    assert_eq!(res.body["error"]["message"], "isi request tidak valid");
}
