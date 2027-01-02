use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{Value, json};
use sqlx::types::Uuid;

use crate::{
    affected::Trip,
    agent::ToolOutput,
    reschedule::{
        self, ScheduledTrip, SpareVessel, SpareVesselQuery, TripStatus, Vessel, wib_date,
    },
    weather::Warning,
};

use super::{AgentTools, db_err, req_i64, req_uuid, tool_def};

type VesselRow = (Uuid, String, i32, f64);
type ScheduledTripRow = (Uuid, DateTime<Utc>, String);

#[derive(Debug)]
pub struct WeatherWindowArgs {
    pub trip_id: Uuid,
    pub search_days: u32,
}

#[derive(Debug)]
pub struct SpareVesselsArgs {
    pub date: NaiveDate,
    pub min_wave_m: f64,
    pub min_capacity: i32,
}

pub(super) fn weather_window_schema() -> Value {
    tool_def(
        "find_weather_window",
        "Cari tanggal yang tidak terdampak menurut data dan Kapal Trip kosong.",
        json!({
            "type": "object",
            "required": ["trip_id", "search_days"],
            "properties": {
                "trip_id": {"type": "string"},
                "search_days": {"type": "integer"}
            }
        }),
    )
}

pub(super) fn parse_weather_window(args: &Value) -> Result<WeatherWindowArgs, String> {
    let trip_id = req_uuid(args, "trip_id")?;
    let search_days = req_i64(args, "search_days", 1, 30)? as u32;
    Ok(WeatherWindowArgs {
        trip_id,
        search_days,
    })
}

pub(super) fn spare_vessels_schema() -> Value {
    tool_def(
        "check_spare_vessels",
        "Cari kapal cadangan milik Operator yang kosong. Isi min_capacity dengan participant_count Trip dari find_affected_trips.",
        json!({
            "type": "object",
            "required": ["date", "min_wave_m", "min_capacity"],
            "properties": {
                "date": {"type": "string"},
                "min_wave_m": {"type": "number"},
                "min_capacity": {"type": "integer"}
            }
        }),
    )
}

pub(super) fn parse_spare_vessels(args: &Value) -> Result<SpareVesselsArgs, String> {
    let raw_date = args
        .get("date")
        .and_then(Value::as_str)
        .ok_or("date wajib diisi")?;
    let date =
        NaiveDate::parse_from_str(raw_date, "%Y-%m-%d").map_err(|_| "date harus YYYY-MM-DD")?;
    let min_wave_m = args
        .get("min_wave_m")
        .and_then(Value::as_f64)
        .ok_or("min_wave_m harus angka")?;
    if !min_wave_m.is_finite() || min_wave_m < 0.0 {
        return Err("min_wave_m tidak valid".into());
    }
    let min_capacity = req_i64(args, "min_capacity", 1, 500)? as i32;
    Ok(SpareVesselsArgs {
        date,
        min_wave_m,
        min_capacity,
    })
}

fn parse_trip_status(raw: &str) -> Result<TripStatus, String> {
    match raw {
        "scheduled" => Ok(TripStatus::Scheduled),
        "postponed" => Ok(TripStatus::Postponed),
        "cancelled" => Ok(TripStatus::Cancelled),
        other => Err(format!("status Trip tidak dikenal: {other}")),
    }
}

pub(super) fn required_wave_m(trip: &Trip, warnings: &[Warning]) -> f64 {
    warnings
        .iter()
        .filter(|w| {
            w.valid_from <= trip.departure_at
                && trip.departure_at < w.valid_until
                && w.wave_max_m.is_finite()
                && trip
                    .destinations
                    .iter()
                    .any(|d| d.sea_area_name == w.sea_area_name)
        })
        .map(|w| w.wave_max_m)
        .fold(0.0_f64, f64::max)
}

/// Dipakai saat menawarkan tanggal dan saat memvalidasi `postpone`, supaya syaratnya sama.
pub(super) async fn trip_vessel_is_free(
    tools: &AgentTools,
    operator_id: Uuid,
    trip: &Trip,
    warnings: &[Warning],
    min_capacity: i32,
) -> Result<bool, String> {
    let spare = find_spare_vessels_for_operator(
        tools,
        operator_id,
        wib_date(trip.departure_at),
        required_wave_m(trip, warnings),
        min_capacity,
    )
    .await?;
    Ok(spare.iter().any(|v| v.vessel_id == trip.vessel_id))
}

pub(super) async fn find_spare_vessels_for_operator(
    tools: &AgentTools,
    operator_id: Uuid,
    date: NaiveDate,
    min_wave_m: f64,
    min_capacity: i32,
) -> Result<Vec<SpareVessel>, String> {
    let v_rows: Vec<VesselRow> = sqlx::query_as(
        "SELECT id, name, capacity, max_wave_m::float8 FROM vessels WHERE operator_id = $1",
    )
    .bind(operator_id)
    .fetch_all(&tools.pool)
    .await
    .map_err(|e| db_err("muat daftar Kapal", e))?;

    let t_rows: Vec<ScheduledTripRow> =
        sqlx::query_as("SELECT vessel_id, departure_at, status FROM trips WHERE operator_id = $1")
            .bind(operator_id)
            .fetch_all(&tools.pool)
            .await
            .map_err(|e| db_err("muat daftar Trip", e))?;

    let vessels: Vec<Vessel> = v_rows
        .into_iter()
        .map(|(id, name, capacity, max_wave_m)| Vessel {
            id,
            operator_id,
            name,
            capacity,
            max_wave_m,
        })
        .collect();
    let scheduled_trips: Vec<ScheduledTrip> = t_rows
        .into_iter()
        .map(|(vessel_id, departure_at, status)| {
            Ok(ScheduledTrip {
                operator_id,
                vessel_id,
                departure_at,
                status: parse_trip_status(&status)?,
            })
        })
        .collect::<Result<_, String>>()?;

    let query = SpareVesselQuery {
        operator_id,
        date,
        min_wave_m,
        min_capacity,
    };
    reschedule::find_spare_vessels(query, &vessels, &scheduled_trips)
        .map_err(|e| format!("gagal cari Kapal cadangan: {e:?}"))
}

pub(super) async fn find_weather_window(
    tools: &AgentTools,
    operator_id: Uuid,
    case_id: Uuid,
    args: WeatherWindowArgs,
) -> Result<ToolOutput, String> {
    let mut trip = tools
        .load_active_trip(operator_id, case_id, args.trip_id)
        .await?;
    let (warnings, notices) = tools.load_trigger_inputs(operator_id, case_id).await?;

    let windows = reschedule::find_weather_windows(
        &trip,
        &warnings,
        &notices,
        args.search_days,
        tools.now,
    )
    .map_err(|e| format!("gagal cari weather window: {e:?}"))?;

    let min_capacity = tools
        .count_trip_participants(operator_id, case_id, args.trip_id)
        .await?;
    let mut items: Vec<Value> = Vec::new();
    // shortcut: dua query per tanggal (maks 30), gabungkan jika data Operator membesar.
    for w in windows {
        // Geser Trip ke tanggal calon, jam keberangkatannya tetap.
        trip.departure_at += w.date - wib_date(trip.departure_at);
        if trip_vessel_is_free(tools, operator_id, &trip, &warnings, min_capacity).await? {
            items.push(json!({
                "date": w.date.format("%Y-%m-%d").to_string(),
                "wave_max_m": w.wave_max_m
            }));
        }
    }

    Ok(ToolOutput {
        args_summary: format!("Trip {}, cari {} hari", args.trip_id, args.search_days),
        result_summary: format!("{} tanggal tidak terdampak dan Kapal kosong", items.len()),
        output: json!({"windows": items}),
    })
}

pub(super) async fn check_spare_vessels(
    tools: &AgentTools,
    operator_id: Uuid,
    args: SpareVesselsArgs,
) -> Result<ToolOutput, String> {
    let vessels = find_spare_vessels_for_operator(
        tools,
        operator_id,
        args.date,
        args.min_wave_m,
        args.min_capacity,
    )
    .await?;

    let items: Vec<Value> = vessels
        .iter()
        .map(|v| {
            json!({
                "vessel_id": v.vessel_id,
                "name": v.name,
                "max_wave_m": v.max_wave_m,
                "capacity": v.capacity
            })
        })
        .collect();

    Ok(ToolOutput {
        args_summary: format!(
            "{}, batas >= {} m, kapasitas >= {}",
            args.date, args.min_wave_m, args.min_capacity
        ),
        result_summary: format!("{} Kapal cadangan tersedia", items.len()),
        output: json!({"vessels": items}),
    })
}
