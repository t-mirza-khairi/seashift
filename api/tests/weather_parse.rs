use chrono::{TimeZone, Utc};
use seashift::weather::parse_warnings;
use serde_json::{Value, json};

fn fixture() -> Value {
    serde_json::from_str(include_str!
    ("fixtures/bmkg_warnings.json")).expect("fixture JSON harus valid")
}

#[test]
fn fixture_becomes_sea_areas_with_category_and_utc_validity() {
    let warnings = parse_warnings(&fixture()).expect("fixtures asli harus lolos parsing");
    assert_eq!(warnings.len(), 170);

    let sabang = warnings
        .iter()
        .find(|w| w.sea_area_name == "Perairan Sabang Banda Aceh")
        .expect("Perairan Sabang Banda Aceh ada");
    assert_eq!(sabang.category, "sedang");
    assert_eq!(sabang.wave_max_m, 2.5);
    assert_eq!(sabang.valid_from, Utc.with_ymd_and_hms(2026, 12, 28, 0, 0, 0).unwrap());
    assert_eq!(sabang.valid_until, Utc.with_ymd_and_hms(2026, 12, 31, 0, 0, 0).unwrap());

    let pasifik = warnings
        .iter()
        .find(|w| w.sea_area_name == "Samudra Pasifik utara Maluku")
        .unwrap();
    assert_eq!(pasifik.category, "tinggi");
    assert_eq!(pasifik.wave_max_m, 4.0);

    let bitung = warnings
        .iter()
        .find(|w| w.sea_area_name == "Perairan Bitung - Minahasa Utara")
        .expect("perairan dengan code null tetap terbaca");
    assert_eq!(bitung.category, "sedang");
    assert_eq!(bitung.wave_max_m, 2.5);
}

fn one_region(time_zone: &str, from: &str, until: &str, category: &str) -> Value {
    json!({"regions": {"Uji": {
        "valid_from": from, "valid_until": until, "time_zone": time_zone,
        "warning": {category: [{"code": "P.U.01", "id": "Perairan Uji", "en": "Test Waters"}]}
    }}})
}

#[test]
fn unknown_category_reject_whole_response() {
    assert!(parse_warnings(&one_region("WIB", "2026-12-01T07:00", "2026-12-04T07:00", "badai")).is_err());
}

#[test]
fn unknown_time_zone_rejects_whole_response() {
    assert!(parse_warnings(&one_region("UTC+7", "2026-12-01T07:00", "2026-12-04T07:00", "sedang")).is_err());
}

#[test]
fn validity_that_does_not_move_forward_is_rejected() {
    assert!(parse_warnings(&one_region("WIB", "2026-12-04T07:00", "2026-12-01T07:00", "sedang")).is_err());
}

#[test]
fn response_that_is_not_regions_is_rejected() {
    assert!(parse_warnings(&json!({ "status": 403, "message": "Forbidden" })).is_err());
}
