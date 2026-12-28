use chrono::{DateTime, NaiveDate, TimeDelta, TimeZone, Utc};
use seashift::affected::{Destination, SailingNotice, Trip};
use seashift::reschedule::{
    MAX_SEARCH_DAYS, NO_WARNING_WAVE_MAX_M, RescheduleError, ScheduledTrip, SpareVessel,
    SpareVesselQuery, TripStatus, Vessel, WeatherWindow, find_spare_vessels, find_weather_windows,
};
use seashift::weather::Warning;
use sqlx::types::Uuid;

const SABANG: &str = "Perairan Sabang Banda Aceh";
const ACEH_BESAR: &str = "Perairan Aceh Besar";

fn wib(year: i32, month: u32, day: u32, hour: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(year, month, day, hour, 0, 0).unwrap() - TimeDelta::hours(7)
}

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn trip(departure_at: DateTime<Utc>, vessel_max_wave_m: f64) -> Trip {
    Trip {
        id: Uuid::from_u128(1),
        departure_at,
        vessel_id: Uuid::from_u128(10),
        vessel_type: "open_deck".into(),
        vessel_max_wave_m,
        destinations: vec![Destination {
            id: Uuid::from_u128(100),
            sea_area_name: SABANG.into(),
        }],
    }
}

fn vessel(id: u128, operator_id: Uuid, name: &str, capacity: i32, max_wave_m: f64) -> Vessel {
    Vessel {
        id: Uuid::from_u128(id),
        operator_id,
        name: name.into(),
        capacity,
        max_wave_m,
    }
}

#[test]
fn weather_window_skips_warning_and_returns_nearest_first() {
    let t = trip(wib(2027, 1, 10, 8), 1.5);
    let w = [Warning {
        sea_area_name: SABANG.into(),
        category: "sedang".into(),
        wave_max_m: 2.5,
        valid_from: wib(2027, 1, 10, 7),
        valid_until: wib(2027, 1, 12, 7),
    }];

    let got = find_weather_windows(&t, &w, &[], 3, wib(2027, 1, 10, 7)).unwrap();

    assert_eq!(
        got,
        vec![
            WeatherWindow {
                date: date(2027, 1, 12),
                wave_max_m: NO_WARNING_WAVE_MAX_M,
            },
            WeatherWindow {
                date: date(2027, 1, 13),
                wave_max_m: NO_WARNING_WAVE_MAX_M,
            },
        ]
    );
}

#[test]
fn weather_window_empty_when_all_days_covered_by_warning() {
    let t = trip(wib(2027, 1, 10, 8), 1.5);
    let w = [Warning {
        sea_area_name: SABANG.into(),
        category: "tinggi".into(),
        wave_max_m: 4.0,
        valid_from: wib(2027, 1, 10, 7),
        valid_until: wib(2027, 1, 15, 7),
    }];

    assert_eq!(
        find_weather_windows(&t, &w, &[], 3, wib(2027, 1, 10, 7)),
        Ok(vec![])
    );
}

#[test]
fn weather_window_allows_equal_wave_limit_and_valid_until_boundary() {
    let t = trip(wib(2027, 1, 10, 7), 2.5);
    let w = [
        Warning {
            sea_area_name: SABANG.into(),
            category: "tinggi".into(),
            wave_max_m: 4.0,
            valid_from: wib(2027, 1, 10, 7),
            valid_until: wib(2027, 1, 12, 7),
        },
        Warning {
            sea_area_name: SABANG.into(),
            category: "sedang".into(),
            wave_max_m: 2.5,
            valid_from: wib(2027, 1, 12, 7),
            valid_until: wib(2027, 1, 13, 7),
        },
    ];

    let got = find_weather_windows(&t, &w, &[], 3, wib(2027, 1, 10, 7)).unwrap();

    assert_eq!(
        got,
        vec![
            WeatherWindow {
                date: date(2027, 1, 12),
                wave_max_m: 2.5,
            },
            WeatherWindow {
                date: date(2027, 1, 13),
                wave_max_m: NO_WARNING_WAVE_MAX_M,
            },
        ]
    );
}

#[test]
fn weather_window_skips_closed_destination_and_vessel_type_notices() {
    let t = trip(wib(2027, 1, 10, 8), 2.5);
    let n = [
        SailingNotice {
            closed_destination_ids: vec![Uuid::from_u128(100)],
            closed_vessel_types: vec![],
            valid_from: wib(2027, 1, 10, 7),
            valid_until: wib(2027, 1, 12, 7),
        },
        SailingNotice {
            closed_destination_ids: vec![],
            closed_vessel_types: vec!["open_deck".into()],
            valid_from: wib(2027, 1, 12, 7),
            valid_until: wib(2027, 1, 13, 7),
        },
    ];

    let got = find_weather_windows(&t, &[], &n, 3, wib(2027, 1, 10, 7)).unwrap();

    assert_eq!(
        got,
        vec![WeatherWindow {
            date: date(2027, 1, 13),
            wave_max_m: NO_WARNING_WAVE_MAX_M,
        }]
    );
}

#[test]
fn weather_window_checks_all_trip_destinations_and_ignores_other_sea_areas() {
    let mut t = trip(wib(2027, 1, 10, 8), 1.5);
    t.destinations.push(Destination {
        id: Uuid::from_u128(101),
        sea_area_name: ACEH_BESAR.into(),
    });
    let w = [
        Warning {
            sea_area_name: "Perairan Gebe".into(),
            category: "sangat_tinggi".into(),
            wave_max_m: 6.0,
            valid_from: wib(2027, 1, 10, 7),
            valid_until: wib(2027, 1, 15, 7),
        },
        Warning {
            sea_area_name: ACEH_BESAR.into(),
            category: "sedang".into(),
            wave_max_m: 2.5,
            valid_from: wib(2027, 1, 10, 7),
            valid_until: wib(2027, 1, 12, 7),
        },
    ];

    let got = find_weather_windows(&t, &w, &[], 2, wib(2027, 1, 10, 7)).unwrap();

    assert_eq!(
        got,
        vec![WeatherWindow {
            date: date(2027, 1, 12),
            wave_max_m: NO_WARNING_WAVE_MAX_M,
        }]
    );
}

#[test]
fn weather_window_uses_wib_date_and_skips_past_candidates() {
    let t = trip(wib(2027, 1, 8, 6), 1.5);
    let got = find_weather_windows(&t, &[], &[], 3, wib(2027, 1, 10, 5)).unwrap();

    assert_eq!(
        got,
        vec![
            WeatherWindow {
                date: date(2027, 1, 10),
                wave_max_m: NO_WARNING_WAVE_MAX_M,
            },
            WeatherWindow {
                date: date(2027, 1, 11),
                wave_max_m: NO_WARNING_WAVE_MAX_M,
            },
        ]
    );
}

#[test]
fn weather_window_validates_search_days_and_wave_limit() {
    let t = trip(wib(2027, 1, 10, 8), 1.5);
    assert_eq!(
        find_weather_windows(&t, &[], &[], 0, wib(2027, 1, 10, 7)),
        Err(RescheduleError::InvalidSearchDays)
    );
    assert_eq!(
        find_weather_windows(&t, &[], &[], MAX_SEARCH_DAYS + 1, wib(2027, 1, 10, 7)),
        Err(RescheduleError::InvalidSearchDays)
    );
    assert_eq!(
        find_weather_windows(
            &trip(wib(2027, 1, 10, 8), -0.1),
            &[],
            &[],
            1,
            wib(2027, 1, 10, 7)
        ),
        Err(RescheduleError::InvalidWaveLimit)
    );
    assert_eq!(
        find_weather_windows(
            &trip(wib(2027, 1, 10, 8), f64::NAN),
            &[],
            &[],
            1,
            wib(2027, 1, 10, 7)
        ),
        Err(RescheduleError::InvalidWaveLimit)
    );
}

#[test]
fn spare_vessel_filters_operator_schedule_wave_capacity_and_sorts_deterministically() {
    let op_a = Uuid::from_u128(1000);
    let op_b = Uuid::from_u128(2000);

    let vessels = [
        vessel(1, op_a, "KM Terpakai", 20, 3.5),
        vessel(2, op_a, "KM Gelombang Kurang", 20, 2.0),
        vessel(3, op_a, "KM Sempit", 11, 3.0),
        vessel(4, op_a, "KM Besar", 25, 4.0),
        vessel(5, op_a, "KM Pas", 12, 2.5),
        vessel(6, op_a, "KM Tunda Terpakai", 20, 3.0),
        vessel(7, op_a, "KM Kosong Hari Ini", 20, 3.0),
        vessel(8, op_b, "KM Operator Lain", 30, 4.0),
    ];
    let trips = [
        ScheduledTrip {
            operator_id: op_a,
            vessel_id: Uuid::from_u128(1),
            departure_at: wib(2027, 1, 10, 8),
            status: TripStatus::Scheduled,
        },
        ScheduledTrip {
            operator_id: op_a,
            vessel_id: Uuid::from_u128(6),
            departure_at: wib(2027, 1, 10, 14),
            status: TripStatus::Postponed,
        },
        ScheduledTrip {
            operator_id: op_a,
            vessel_id: Uuid::from_u128(7),
            departure_at: wib(2027, 1, 11, 8),
            status: TripStatus::Scheduled,
        },
    ];
    let query = SpareVesselQuery {
        operator_id: op_a,
        date: date(2027, 1, 10),
        min_wave_m: 2.5,
        min_capacity: 12,
    };

    let got = find_spare_vessels(query, &vessels, &trips).unwrap();

    assert_eq!(
        got,
        vec![
            SpareVessel {
                vessel_id: Uuid::from_u128(5),
                name: "KM Pas".into(),
                max_wave_m: 2.5,
                capacity: 12,
            },
            SpareVessel {
                vessel_id: Uuid::from_u128(7),
                name: "KM Kosong Hari Ini".into(),
                max_wave_m: 3.0,
                capacity: 20,
            },
            SpareVessel {
                vessel_id: Uuid::from_u128(4),
                name: "KM Besar".into(),
                max_wave_m: 4.0,
                capacity: 25,
            },
        ]
    );
}

#[test]
fn spare_vessel_empty_when_no_vessel_available_for_operator() {
    let op_a = Uuid::from_u128(1000);
    let op_b = Uuid::from_u128(2000);

    let vessels = [
        vessel(1, op_a, "KM Sibuk", 20, 3.0),
        vessel(2, op_b, "KM Tetangga", 30, 4.0),
    ];
    let trips = [ScheduledTrip {
        operator_id: op_a,
        vessel_id: Uuid::from_u128(1),
        departure_at: wib(2027, 1, 10, 8),
        status: TripStatus::Scheduled,
    }];
    let query = SpareVesselQuery {
        operator_id: op_a,
        date: date(2027, 1, 10),
        min_wave_m: 2.5,
        min_capacity: 12,
    };

    assert_eq!(find_spare_vessels(query, &vessels, &trips), Ok(vec![]));
}

#[test]
fn spare_vessel_ignores_cancelled_trip_and_uses_wib_date() {
    let op_a = Uuid::from_u128(1000);
    let vessels = [
        vessel(1, op_a, "KM Batal", 20, 3.0),
        vessel(2, op_a, "KM Pagi", 20, 3.0),
    ];
    let trips = [
        ScheduledTrip {
            operator_id: op_a,
            vessel_id: Uuid::from_u128(1),
            departure_at: wib(2027, 1, 10, 8),
            status: TripStatus::Cancelled,
        },
        ScheduledTrip {
            operator_id: op_a,
            vessel_id: Uuid::from_u128(2),
            departure_at: wib(2027, 1, 10, 6),
            status: TripStatus::Scheduled,
        },
    ];

    let on_jan_10 = find_spare_vessels(
        SpareVesselQuery {
            operator_id: op_a,
            date: date(2027, 1, 10),
            min_wave_m: 2.5,
            min_capacity: 12,
        },
        &vessels,
        &trips,
    )
    .unwrap();
    assert_eq!(on_jan_10.len(), 1);
    assert_eq!(on_jan_10[0].vessel_id, Uuid::from_u128(1));

    let on_jan_09 = find_spare_vessels(
        SpareVesselQuery {
            operator_id: op_a,
            date: date(2027, 1, 9),
            min_wave_m: 2.5,
            min_capacity: 12,
        },
        &vessels,
        &trips,
    )
    .unwrap();
    assert_eq!(on_jan_09.len(), 2);
}

#[test]
fn spare_vessel_validates_wave_limit_and_capacity() {
    let op_a = Uuid::from_u128(1000);
    let base = SpareVesselQuery {
        operator_id: op_a,
        date: date(2027, 1, 10),
        min_wave_m: 2.5,
        min_capacity: 12,
    };

    assert_eq!(
        find_spare_vessels(
            SpareVesselQuery {
                min_wave_m: -0.1,
                ..base
            },
            &[],
            &[]
        ),
        Err(RescheduleError::InvalidWaveLimit)
    );
    assert_eq!(
        find_spare_vessels(
            SpareVesselQuery {
                min_wave_m: f64::NAN,
                ..base
            },
            &[],
            &[]
        ),
        Err(RescheduleError::InvalidWaveLimit)
    );
    assert_eq!(
        find_spare_vessels(
            SpareVesselQuery {
                min_capacity: 0,
                ..base
            },
            &[],
            &[]
        ),
        Err(RescheduleError::InvalidCapacity)
    );
    assert_eq!(
        find_spare_vessels(
            SpareVesselQuery {
                min_capacity: -5,
                ..base
            },
            &[],
            &[]
        ),
        Err(RescheduleError::InvalidCapacity)
    );
}
