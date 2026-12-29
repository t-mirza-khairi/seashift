use crate::weather::Warning;
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
pub const HORIZON_HOURS: i64 = 72;

pub struct Destination {
    pub id: Uuid,
    pub sea_area_name: String,
}

pub struct Trip {
    pub id: Uuid,
    pub departure_at: DateTime<Utc>,
    pub vessel_id: Uuid,
    pub vessel_type: String,
    pub vessel_max_wave_m: f64,
    pub destinations: Vec<Destination>,
}

pub struct SailingNotice {
    pub closed_destination_ids: Vec<Uuid>,
    pub closed_vessel_types: Vec<String>,
    pub valid_from: DateTime<Utc>,
    pub valid_until: DateTime<Utc>,
}

/// Bentuk JSON-nya disimpan di `case_trips.affected_reasons` dan dikirim di detail Kasus.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    Wave {
        sea_area_name: String,
        wave_max_m: f64,
        vessel_max_wave_m: f64,
    },
    NoticeDestination {
        destination_id: Uuid,
    },
    NoticeVesselType {
        vessel_type: String,
    },
}

#[derive(Debug, PartialEq)]
pub struct AffectedTrip {
    pub trip_id: Uuid,
    pub departure_at: DateTime<Utc>,
    pub vessel_id: Uuid,
    pub reasons: Vec<Reason>,
}

pub fn find_affected_trips(
    trips: &[Trip],
    warnings: &[Warning],
    notices: &[SailingNotice],
    now: DateTime<Utc>,
) -> Vec<AffectedTrip> {
    let horizon_end = now + TimeDelta::hours(HORIZON_HOURS);
    let mut affected = Vec::new();

    for trip in trips {
        if trip.departure_at < now || trip.departure_at > horizon_end {
            continue;
        }
        let mut reasons = wave_reasons(trip, warnings);
        reasons.extend(notice_reasons(trip, notices));
        if !reasons.is_empty() {
            affected.push(AffectedTrip {
                trip_id: trip.id,
                departure_at: trip.departure_at,
                vessel_id: trip.vessel_id,
                reasons,
            });
        }
    }
    affected
}

pub fn is_trip_affected(trip: &Trip, warnings: &[Warning], notices: &[SailingNotice]) -> bool {
    !wave_reasons(trip, warnings).is_empty() || !notice_reasons(trip, notices).is_empty()
}

fn in_period(at: DateTime<Utc>, from: DateTime<Utc>, until: DateTime<Utc>) -> bool {
    from <= at && at < until
}

fn wave_reasons(trip: &Trip, warnings: &[Warning]) -> Vec<Reason> {
    let mut reasons = Vec::new();
    for warning in warnings {
        let in_trip_sea_area = trip
            .destinations
            .iter()
            .any(|d| d.sea_area_name == warning.sea_area_name);
        if in_trip_sea_area
            && in_period(trip.departure_at, warning.valid_from, warning.valid_until)
            && warning.wave_max_m > trip.vessel_max_wave_m
        {
            reasons.push(Reason::Wave {
                sea_area_name: warning.sea_area_name.clone(),
                wave_max_m: warning.wave_max_m,
                vessel_max_wave_m: trip.vessel_max_wave_m,
            });
        }
    }
    reasons
}

fn notice_reasons(trip: &Trip, notices: &[SailingNotice]) -> Vec<Reason> {
    let mut reasons = Vec::new();
    for notice in notices {
        if !in_period(trip.departure_at, notice.valid_from, notice.valid_until) {
            continue;
        }
        for destination in &trip.destinations {
            if notice.closed_destination_ids.contains(&destination.id) {
                reasons.push(Reason::NoticeDestination {
                    destination_id: destination.id,
                });
            }
        }
        if notice.closed_vessel_types.contains(&trip.vessel_type) {
            reasons.push(Reason::NoticeVesselType {
                vessel_type: trip.vessel_type.clone(),
            });
        }
    }
    reasons
}
