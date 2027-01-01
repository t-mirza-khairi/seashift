#[allow(dead_code)]
mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use common::{call, register, send};
use serde_json::{Value, json};
use sqlx::PgPool;

const TRIPS: &str = include_str!("../../web/public/contoh-trip.csv");
const PARTICIPANTS: &str = include_str!("../../web/public/contoh-peserta.csv");

async fn import(pool: &PgPool, cookie: &str, kind: &str, file: &[u8]) -> common::Reply {
    let mut body = format!(
        "--X\r\nContent-Disposition: form-data; name=\"kind\"\r\n\r\n{kind}\r\n\
         --X\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.csv\"\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(file);
    body.extend_from_slice(b"\r\n--X--\r\n");
    let req = Request::builder()
        .method("POST")
        .uri("/api/import/csv")
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, "multipart/form-data; boundary=X")
        .body(Body::from(body))
        .unwrap();
    send(pool, req).await
}

async fn assert_import(pool: &PgPool, cookie: &str, kind: &str, file: &[u8], expected: Value) {
    let res = import(pool, cookie, kind, file).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body, expected);
}

async fn create_id(pool: &PgPool, cookie: &str, path: &str, body: Value) -> Value {
    let res = call(pool, "POST", path, cookie, body).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    res.body["id"].clone()
}

async fn add_vessel(pool: &PgPool, cookie: &str, name: &str) {
    let body = json!({"name": name, "vessel_type": "open_deck", "capacity": 12, "max_wave_m": 1.25});
    create_id(pool, cookie, "/api/vessels", body).await;
}

/// Operator login dengan Rute dan Kapal yang disebut contoh CSV.
async fn operator(pool: &PgPool, email: &str) -> String {
    seashift::session::migrate(pool).await.unwrap();
    let cookie = register(pool, email, "Operator").await.cookie().to_string();
    let stop = json!({"name": "Rubiah", "sea_area_code": "P.A.04"});
    let stop = create_id(pool, &cookie, "/api/destinations", stop).await;
    let route = json!({"name": "Rubiah-Iboih", "destination_ids": [stop], "extra_cost": 0});
    create_id(pool, &cookie, "/api/routes", route).await;
    add_vessel(pool, &cookie, "KM Weh").await;
    cookie
}

async fn list(pool: &PgPool, cookie: &str, path: &str) -> Vec<Value> {
    let res = call(pool, "GET", path, cookie, Value::Null).await;
    res.body.as_array().expect("harus daftar").clone()
}

#[sqlx::test]
async fn trips_save_valid_rows_and_report_failed_ones(pool: PgPool) {
    let weh = operator(&pool, "budi@weh.id").await;
    let rubiah = operator(&pool, "sari@rubiah.id").await;
    add_vessel(&pool, &rubiah, "KM Rubiah").await;
    assert_import(&pool, &weh, "trips", TRIPS.as_bytes(), json!({"imported": 2, "failed": []})).await;
    let trips = list(&pool, &weh, "/api/trips").await;
    assert_eq!(trips.len(), 2);
    assert_eq!(trips[0]["departure_at"], "2027-01-10T00:00:00Z");
    assert!(list(&pool, &rubiah, "/api/trips").await.is_empty());

    add_vessel(&pool, &weh, "Kembar").await;
    add_vessel(&pool, &weh, "Kembar").await;
    let file = "route,vessel,departure_at\n\
        Rubiah-Iboih,KM Weh,besok\n\
        Rubiah-Iboih,KM Rubiah,2027-02-01T07:00:00+07:00\n\
        Tidak Ada,KM Weh,2027-02-01T07:00:00+07:00\n\
        Rubiah-Iboih,Kembar,2027-02-01T07:00:00+07:00\n\
        Rubiah-Iboih,KM Weh\n\
        Rubiah-Iboih,KM Weh,2027-01-10T00:00:00Z\n\
        Rubiah-Iboih, KM Weh ,2027-02-01T07:00:00+07:00\n";
    let expected = json!({"imported": 1, "failed": [
        {"row": 2, "reason": "departure_at tidak valid, contoh: 2027-01-10T07:00:00+07:00"},
        {"row": 3, "reason": "Kapal tidak ditemukan"},
        {"row": 4, "reason": "Rute tidak ditemukan"},
        {"row": 5, "reason": "ada lebih dari satu Kapal yang cocok"},
        {"row": 6, "reason": "jumlah kolom tidak sama dengan baris judul"},
        {"row": 7, "reason": "Trip sudah ada"},
    ]});
    assert_import(&pool, &weh, "trips", file.as_bytes(), expected).await;
    assert_eq!(list(&pool, &weh, "/api/trips").await.len(), 3);
}

#[sqlx::test]
async fn participants_save_valid_rows_and_report_failed_ones(pool: PgPool) {
    let weh = operator(&pool, "budi@weh.id").await;
    let rubiah = operator(&pool, "sari@rubiah.id").await;
    let (sample, saved) = (PARTICIPANTS.as_bytes(), json!({"imported": 2, "failed": []}));
    assert_import(&pool, &weh, "trips", TRIPS.as_bytes(), saved.clone()).await;
    assert_import(&pool, &weh, "participants", sample, saved).await;
    let trip_id = list(&pool, &weh, "/api/trips").await[0]["id"].clone();
    let path = format!("/api/trips/{}/participants", trip_id.as_str().unwrap());
    let participants = list(&pool, &weh, &path).await;
    assert_eq!(participants.len(), 2);
    assert_eq!(participants[0]["name"], "Ani");
    assert_eq!(participants[0]["whatsapp"], "6281234567890");
    assert_eq!(participants[0]["amount_paid"], 500000);
    assert_eq!(participants[0]["return_date"], "2027-01-12");
    assert_eq!(participants[1]["return_date"], Value::Null);

    // Trip milik Operator lain tidak terlihat, dan mengunggah ulang tidak menggandakan Peserta.
    let failed = |reason| json!({"imported": 0, "failed": [{"row": 2, "reason": reason}, {"row": 3, "reason": reason}]});
    assert_import(&pool, &rubiah, "participants", sample, failed("Trip tidak ditemukan")).await;
    assert_import(&pool, &weh, "participants", sample, failed("Peserta sudah ada di Trip ini")).await;

    let trip = "Rubiah-Iboih,KM Weh,2027-01-10T07:00:00+07:00";
    let file = format!(
        "route,vessel,departure_at,name,whatsapp,amount_paid,return_date\n\
        {trip},,6281234567890,1,\n\
        {trip},Cici,081234567890,1,\n\
        {trip},Cici,6281234567890,500.000,\n\
        {trip},Cici,6281234567890,-1,\n\
        {trip},Cici,6281234567890,1,12-01-2027\n\
        {trip},Cici,6281234567890,1,-5000-01-01\n\
        {trip},Cici,6281234567890,1,\n"
    );
    let expected = json!({"imported": 1, "failed": [
        {"row": 2, "reason": "nama wajib diisi dan tidak boleh memuat karakter kontrol"},
        {"row": 3, "reason": "nomor WA harus diawali 62 lalu 8 sampai 13 angka"},
        {"row": 4, "reason": "amount_paid tidak valid, contoh: 500000"},
        {"row": 5, "reason": "amount_paid tidak boleh negatif"},
        {"row": 6, "reason": "return_date tidak valid, contoh: 2027-01-12"},
        {"row": 7, "reason": "ada nilai di luar batas yang diizinkan"},
    ]});
    assert_import(&pool, &weh, "participants", file.as_bytes(), expected).await;
    assert_eq!(list(&pool, &weh, &path).await.len(), 3);
}

#[sqlx::test]
async fn accepts_excel_exports_and_counts_rows_like_a_spreadsheet(pool: PgPool) {
    let weh = operator(&pool, "budi@weh.id").await;
    let file = b"\xEF\xBB\xBFroute;vessel;departure_at\r\n\
        Rubiah-Iboih;KM Weh;2027-01-10T07:00:00+07:00\r\n\
        \r\n\
        ;;\r\n\
        Rubiah-Iboih;KM Weh;besok\r\n\
        Rubiah-Iboih;KM \xFF;2027-01-11T07:00:00+07:00\r\n\
        ;;\r\n";
    let expected = json!({"imported": 1, "failed": [
        {"row": 5, "reason": "departure_at tidak valid, contoh: 2027-01-10T07:00:00+07:00"},
        {"row": 6, "reason": "teks bukan UTF-8"},
    ]});
    assert_import(&pool, &weh, "trips", file, expected).await;
}

#[sqlx::test]
async fn rejects_unusable_files_and_anonymous(pool: PgPool) {
    let weh = operator(&pool, "budi@weh.id").await;
    for (kind, file) in [
        ("trips", "route,vessel\nRubiah-Iboih,KM Weh\n"),
        ("trips", ""),
        ("vessels", TRIPS),
    ] {
        let res = import(&pool, &weh, kind, file.as_bytes()).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{kind}: {file}");
        assert_eq!(res.body["error"]["code"], "invalid_input");
    }
    let res = call(&pool, "POST", "/api/import/csv", &weh, json!({"kind": "trips"})).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["code"], "invalid_input");
    assert_eq!(res.body["error"]["message"], "isi request tidak valid");
    let res = import(&pool, "", "trips", TRIPS.as_bytes()).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn rejects_csv_exceeding_max_rows_without_saving_any_row(pool: PgPool) {
    let weh = operator(&pool, "budi@weh.id").await;
    let mut file = String::from("route,vessel,departure_at\n");
    for i in 0..501 {
        let day = 1 + (i / 24);
        let hour = i % 24;
        file.push_str(&format!(
            "Rubiah-Iboih,KM Weh,2027-01-{day:02}T{hour:02}:00:00+07:00\n"
        ));
    }
    let res = import(&pool, &weh, "trips", file.as_bytes()).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.body);
    assert_eq!(res.body["error"]["code"], "invalid_input");
    assert!(list(&pool, &weh, "/api/trips").await.is_empty());
}
