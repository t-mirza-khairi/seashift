use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use seashift::affected::{
    AffectedTrip, Destination, Reason, SailingNotice, Trip, find_affected_trips,
};
use seashift::weather::Warning;
use sqlx::types::Uuid;

const SABANG: &str = "Perairan Sabang Banda Aceh";

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 1, 10, 0, 0, 0).unwrap()
}

fn trip(departure_at: DateTime<Utc>, vessel_max_wave_m: f64) -> Trip {
    Trip {
        id: Uuid::from_u128(1),
        departure_at,
        vessel_id: Uuid::from_u128(10),
        vessel_type: "open_deck".to_string(),
        vessel_max_wave_m,
        destinations: vec![Destination {
            id: Uuid::from_u128(100),
            sea_area_name: SABANG.to_string(),
        }],
    }
}

fn warning(sea_area_name: &str, category: &str, wave_max_m: f64) -> Warning {
    Warning {
        sea_area_name: sea_area_name.to_string(),
        category: category.to_string(),
        wave_max_m,
        valid_from: now(),
        valid_until: now() + TimeDelta::hours(72),
    }
}

#[test]
fn wave_above_vessel_limit_is_affected() {
    let trips = [trip(now() + TimeDelta::hours(24), 1.5)];
    let warnings = [warning(SABANG, "sedang", 2.5)];

    let affected = find_affected_trips(&trips, &warnings, &[], now());

    assert_eq!(
        affected,
        vec![AffectedTrip {
            trip_id: Uuid::from_u128(1),
            departure_at: now() + TimeDelta::hours(24),
            vessel_id: Uuid::from_u128(10),
            reasons: vec![Reason::Wave {
                sea_area_name: SABANG.to_string(),
                wave_max_m: 2.5,
                vessel_max_wave_m: 1.5,
            }],
        }]
    );
}

#[test]
fn wave_exactly_at_vessel_limit_is_not_affected() {
    let trips = [trip(now() + TimeDelta::hours(24), 2.5)];
    let warnings = [warning(SABANG, "sedang", 2.5)];

    assert!(find_affected_trips(&trips, &warnings, &[], now()).is_empty());
}

#[test]
fn warning_in_other_sea_area_is_ignored() {
    let trips = [trip(now() + TimeDelta::hours(24), 1.5)];
    let warnings = [warning("Perairan Gebe", "tinggi", 4.0)];

    assert!(find_affected_trips(&trips, &warnings, &[], now()).is_empty());
}

fn notice(closed_destination_ids: Vec<Uuid>, closed_vessel_types: Vec<&str>) -> SailingNotice {
    SailingNotice {
        closed_destination_ids,
        closed_vessel_types: closed_vessel_types.into_iter().map(String::from).collect(),
        valid_from: now(),
        valid_until: now() + TimeDelta::hours(72),
    }
}

#[test]
fn notice_closing_trip_destination_is_affected() {
    let trips = [trip(now() + TimeDelta::hours(24), 3.0)];
    let notices = [notice(vec![Uuid::from_u128(100)], vec![])];
    let affected = find_affected_trips(&trips, &[], &notices, now());

    assert_eq!(affected.len(), 1);
    assert_eq!(
        affected[0].reasons,
        vec![Reason::NoticeDestination {
            destination_id: Uuid::from_u128(100)
        }]
    );
}

#[test]
fn notice_closing_trip_vessel_type_is_affected() {
    let trips = [trip(now() + TimeDelta::hours(24), 3.0)];
    let notices = [notice(vec![], vec!["open_deck"])];
    let affected = find_affected_trips(&trips, &[], &notices, now());
    assert_eq!(affected.len(), 1);
    assert_eq!(
        affected[0].reasons,
        vec![Reason::NoticeVesselType {
            vessel_type: "open_deck".to_string()
        }]
    );
}

#[test]
fn notice_for_other_destination_and_vessel_type_is_ignored() {
    let trips = [trip(now() + TimeDelta::hours(24), 3.0)];
    let notices = [notice(vec![Uuid::from_u128(999)], vec!["cabin"])];

    assert!(find_affected_trips(&trips, &[], &notices, now()).is_empty());
}

fn long_warning() -> Warning {
    Warning {
        valid_from: now() - TimeDelta::days(1),
        valid_until: now() + TimeDelta::days(7),
        ..warning(SABANG, "sedang", 2.5)
    }
}

#[test]
fn trip_departing_exactly_at_horizon_is_affected() {
    let trips = [trip(now() + TimeDelta::hours(72), 1.5)];

    assert_eq!(
        find_affected_trips(&trips, &[long_warning()], &[], now()).len(),
        1
    );
}

#[test]
fn trip_departing_after_horizon_is_not_affected() {
    let trips = [trip(
        now() + TimeDelta::hours(72) + TimeDelta::minutes(1),
        1.5,
    )];

    assert!(find_affected_trips(&trips, &[long_warning()], &[], now()).is_empty());
}

#[test]
fn trip_already_departed_is_not_affected() {
    let trips = [trip(now() - TimeDelta::hours(1), 1.5)];

    assert!(find_affected_trips(&trips, &[long_warning()], &[], now()).is_empty());
}

#[test]
fn departure_exactly_at_warning_valid_until_is_not_affected() {
    let trips = [trip(now() + TimeDelta::hours(72), 1.5)];
    let warnings = [warning(SABANG, "sedang", 2.5)];

    assert!(find_affected_trips(&trips, &warnings, &[], now()).is_empty());
}

#[test]
fn notice_starting_after_departure_is_ignored() {
    let trips = [trip(now() + TimeDelta::hours(24), 3.0)];
    let notices = [SailingNotice {
        valid_from: now() + TimeDelta::hours(48),
        ..notice(vec![Uuid::from_u128(100)], vec!["open_deck"])
    }];

    assert!(find_affected_trips(&trips, &[], &notices, now()).is_empty());
}

#[test]
fn wave_and_notice_together_give_both_reasons() {
    let trips = [trip(now() + TimeDelta::hours(24), 1.5)];
    let warnings = [warning(SABANG, "sedang", 2.5)];
    let notices = [notice(vec![Uuid::from_u128(100)], vec![])];

    let affected = find_affected_trips(&trips, &warnings, &notices, now());

    assert_eq!(affected.len(), 1);
    assert_eq!(
        affected[0].reasons,
        vec![
            Reason::Wave {
                sea_area_name: SABANG.to_string(),
                wave_max_m: 2.5,
                vessel_max_wave_m: 1.5
            },
            Reason::NoticeDestination {
                destination_id: Uuid::from_u128(100)
            },
        ]
    );
}
