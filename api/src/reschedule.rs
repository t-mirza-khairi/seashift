use std::collections::HashSet;

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use sqlx::types::Uuid;

use crate::affected::{SailingNotice, Trip};
use crate::weather::Warning;

pub const MAX_SEARCH_DAYS: u32 = 30;
pub const NO_WARNING_WAVE_MAX_M: f64 = 1.25;
pub(crate) const WIB_OFFSET_HOURS: i64 = 7;

#[derive(Debug, PartialEq)]
pub enum RescheduleError {
    InvalidSearchDays,
    InvalidWaveLimit,
    InvalidCapacity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeatherWindow {
    pub date: NaiveDate,
    pub wave_max_m: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vessel {
    pub id: Uuid,
    pub operator_id: Uuid,
    pub name: String,
    pub capacity: i32,
    pub max_wave_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TripStatus {
    Scheduled,
    Postponed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledTrip {
    pub operator_id: Uuid,
    pub vessel_id: Uuid,
    pub departure_at: DateTime<Utc>,
    pub status: TripStatus,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpareVesselQuery {
    pub operator_id: Uuid,
    pub date: NaiveDate,
    pub min_wave_m: f64,
    pub min_capacity: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpareVessel {
    pub vessel_id: Uuid,
    pub name: String,
    pub max_wave_m: f64,
    pub capacity: i32,
}

/// Tanggal dan jam WIB untuk teks yang dibaca pengguna.
pub(crate) fn format_wib(at: DateTime<Utc>) -> String {
    (at + TimeDelta::hours(WIB_OFFSET_HOURS))
        .format("%d-%m-%Y %H:%M")
        .to_string()
}

pub(crate) fn wib_date(at: DateTime<Utc>) -> NaiveDate {
    (at + TimeDelta::hours(WIB_OFFSET_HOURS)).date_naive()
}

fn in_period(at: DateTime<Utc>, from: DateTime<Utc>, until: DateTime<Utc>) -> bool {
    from <= at && at < until
}

fn blocked_by_notice(trip: &Trip, notices: &[SailingNotice], at: DateTime<Utc>) -> bool {
    notices.iter().any(|notice| {
        in_period(at, notice.valid_from, notice.valid_until)
            && (notice.closed_vessel_types.contains(&trip.vessel_type)
                || trip
                    .destinations
                    .iter()
                    .any(|dest| notice.closed_destination_ids.contains(&dest.id)))
    })
}

fn window_wave_at(trip: &Trip, warnings: &[Warning], at: DateTime<Utc>) -> Option<f64> {
    let mut max_wave: Option<f64> = None;

    for warning in warnings {
        let same_area = trip
            .destinations
            .iter()
            .any(|dest| dest.sea_area_name == warning.sea_area_name);
        if !same_area || !in_period(at, warning.valid_from, warning.valid_until) {
            continue;
        }
        if !warning.wave_max_m.is_finite() || warning.wave_max_m > trip.vessel_max_wave_m {
            return None;
        }
        max_wave = Some(max_wave.map_or(warning.wave_max_m, |cur| cur.max(warning.wave_max_m)));
    }

    Some(max_wave.unwrap_or(NO_WARNING_WAVE_MAX_M))
}

pub fn find_weather_windows(
    trip: &Trip,
    warnings: &[Warning],
    notices: &[SailingNotice],
    search_days: u32,
    now: DateTime<Utc>,
) -> Result<Vec<WeatherWindow>, RescheduleError> {
    if search_days == 0 || search_days > MAX_SEARCH_DAYS {
        return Err(RescheduleError::InvalidSearchDays);
    }
    if !trip.vessel_max_wave_m.is_finite() || trip.vessel_max_wave_m < 0.0 {
        return Err(RescheduleError::InvalidWaveLimit);
    }

    let mut windows = Vec::new();
    for day in 1..=i64::from(search_days) {
        let candidate_at = trip.departure_at + TimeDelta::days(day);
        if candidate_at < now || blocked_by_notice(trip, notices, candidate_at) {
            continue;
        }
        if let Some(wave_max_m) = window_wave_at(trip, warnings, candidate_at) {
            windows.push(WeatherWindow {
                date: wib_date(candidate_at),
                wave_max_m,
            });
        }
    }

    Ok(windows)
}

pub fn find_spare_vessels(
    query: SpareVesselQuery,
    vessels: &[Vessel],
    scheduled_trips: &[ScheduledTrip],
) -> Result<Vec<SpareVessel>, RescheduleError> {
    if !query.min_wave_m.is_finite() || query.min_wave_m < 0.0 {
        return Err(RescheduleError::InvalidWaveLimit);
    }
    if query.min_capacity <= 0 {
        return Err(RescheduleError::InvalidCapacity);
    }

    let busy: HashSet<Uuid> = scheduled_trips
        .iter()
        .filter(|trip| {
            trip.operator_id == query.operator_id
                && trip.status != TripStatus::Cancelled
                && wib_date(trip.departure_at) == query.date
        })
        .map(|trip| trip.vessel_id)
        .collect();

    let mut spare: Vec<SpareVessel> = vessels
        .iter()
        .filter(|vessel| {
            vessel.operator_id == query.operator_id
                && !busy.contains(&vessel.id)
                && vessel.max_wave_m.is_finite()
                && vessel.max_wave_m >= query.min_wave_m
                && vessel.capacity >= query.min_capacity
        })
        .map(|vessel| SpareVessel {
            vessel_id: vessel.id,
            name: vessel.name.clone(),
            max_wave_m: vessel.max_wave_m,
            capacity: vessel.capacity,
        })
        .collect();

    spare.sort_by(|a, b| {
        a.max_wave_m
            .total_cmp(&b.max_wave_m)
            .then_with(|| a.capacity.cmp(&b.capacity))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.vessel_id.cmp(&b.vessel_id))
    });

    Ok(spare)
}
