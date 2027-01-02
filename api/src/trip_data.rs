use std::{
    collections::{HashMap, HashSet},
    fmt,
};

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{PgConnection, PgExecutor, PgPool, types::Uuid};

use crate::{
    affected::{Destination, SailingNotice, Trip},
    weather::Warning,
};

#[derive(Debug)]
pub enum TripDataError {
    NotFound,
    IncompleteRoute { route_id: Uuid },
    InvalidTriggerData(String),
    Db(sqlx::Error),
}

impl From<sqlx::Error> for TripDataError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(error)
    }
}

impl fmt::Display for TripDataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("data Trip atau Kasus tidak ditemukan"),
            Self::IncompleteRoute { route_id } => {
                write!(f, "Destinasi Rute {route_id} tidak lengkap")
            }
            Self::InvalidTriggerData(msg) => f.write_str(msg),
            Self::Db(err) => write!(f, "kesalahan database: {err}"),
        }
    }
}

pub struct TriggerInputs {
    pub warnings: Option<Vec<Warning>>,
    pub notices: Vec<SailingNotice>,
}

pub struct RouteCandidate {
    pub id: Uuid,
    pub name: String,
    pub extra_cost: i64,
    pub trip: Trip,
}

type WarningRow = (String, String, f64, DateTime<Utc>, DateTime<Utc>);
type TriggerRow = (String, Option<Uuid>, Option<Uuid>, Option<Value>);
type NoticeRow = (Vec<Uuid>, Vec<String>, DateTime<Utc>, DateTime<Utc>);

pub async fn load_snapshot_warnings<'e>(
    executor: impl PgExecutor<'e>,
    snapshot_id: Uuid,
) -> Result<Vec<Warning>, sqlx::Error> {
    let rows: Vec<WarningRow> = sqlx::query_as(
        "SELECT w.sea_area_name, w.category, w.wave_max_m::float8, w.valid_from, w.valid_until
         FROM weather_warnings w
         JOIN weather_snapshots s ON s.id = w.snapshot_id
         WHERE w.snapshot_id = $1 AND s.ok",
    )
    .bind(snapshot_id)
    .fetch_all(executor)
    .await?;

    Ok(rows
        .into_iter()
        .map(
            |(sea_area_name, category, wave_max_m, valid_from, valid_until)| Warning {
                sea_area_name,
                category,
                wave_max_m,
                valid_from,
                valid_until,
            },
        )
        .collect())
}

/// Gabungan semua Pemicu Kasus. Masa berlakunya diperiksa per Trip oleh pemakai data ini.
/// Snapshot BMKG berisi seluruh peringatan saat itu, jadi hanya snapshot terbaru yang dipakai.
/// Simulasi Badai baru hanya menggantikan simulasi lama di Perairan yang sama. Maklumat ikut semua.
pub async fn load_trigger_inputs(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
) -> Result<TriggerInputs, TripDataError> {
    let triggers: Vec<TriggerRow> = sqlx::query_as(
        "SELECT t.kind, t.snapshot_id, t.notice_id, t.simulated_warnings
         FROM cases c
         JOIN triggers t ON t.operator_id = c.operator_id
         WHERE c.operator_id = $1 AND c.id = $2
           AND (t.id = c.trigger_id OR t.id IN (
               SELECT p.trigger_id FROM case_previous_triggers p
               WHERE p.operator_id = c.operator_id AND p.case_id = c.id))
         ORDER BY t.id = c.trigger_id DESC, t.created_at DESC, t.id",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_all(&mut *conn)
    .await?;
    if triggers.is_empty() {
        return Err(TripDataError::NotFound);
    }

    // None hanya untuk Simulasi Badai tanpa data peringatan.
    let mut warnings = Some(Vec::new());
    let mut notice_ids = Vec::new();
    let mut bmkg_loaded = false;
    let mut simulated_areas: HashSet<String> = HashSet::new();
    // Pemicu terbaru dibaca lebih dulu.
    for (kind, snapshot_id, notice_id, simulated_warnings) in triggers {
        let found: Option<Vec<Warning>> = if let Some(snapshot_id) = snapshot_id {
            if bmkg_loaded {
                continue;
            }
            bmkg_loaded = true;
            Some(load_snapshot_warnings(&mut *conn, snapshot_id).await?)
        } else if kind == "storm_simulation" {
            let mut simulated: Option<Vec<Warning>> = simulated_warnings
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| {
                    TripDataError::InvalidTriggerData(format!(
                        "gagal baca peringatan Simulasi Badai: {e}"
                    ))
                })?;
            if let Some(list) = &mut simulated {
                list.retain(|w| !simulated_areas.contains(&w.sea_area_name));
                simulated_areas.extend(list.iter().map(|w| w.sea_area_name.clone()));
            }
            simulated
        } else {
            notice_ids.extend(notice_id);
            continue;
        };
        warnings = warnings.zip(found).map(|(mut all, found)| {
            all.extend(found);
            all
        });
    }

    let rows: Vec<NoticeRow> = sqlx::query_as(
        "SELECT closed_destination_ids, closed_vessel_types, valid_from, valid_until
         FROM sailing_notices
         WHERE operator_id = $1 AND id = ANY($2) AND status = 'confirmed'
         ORDER BY valid_from, id",
    )
    .bind(operator_id)
    .bind(notice_ids)
    .fetch_all(&mut *conn)
    .await?;
    let notices = rows
        .into_iter()
        .map(
            |(closed_destination_ids, closed_vessel_types, valid_from, valid_until)| SailingNotice {
                closed_destination_ids,
                closed_vessel_types,
                valid_from,
                valid_until,
            },
        )
        .collect();

    Ok(TriggerInputs { warnings, notices })
}

#[derive(sqlx::FromRow)]
struct TripRow {
    id: Uuid,
    route_id: Uuid,
    departure_at: DateTime<Utc>,
    vessel_id: Uuid,
    vessel_type: String,
    vessel_max_wave_m: f64,
    destination_ids: Vec<Uuid>,
}

async fn load_destination_sea_areas<'e>(
    executor: impl PgExecutor<'e>,
    operator_id: Uuid,
) -> Result<HashMap<Uuid, String>, sqlx::Error> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT d.id, s.name
         FROM destinations d
         JOIN sea_areas s ON s.code = d.sea_area_code
         WHERE d.operator_id = $1",
    )
    .bind(operator_id)
    .fetch_all(executor)
    .await?;
    Ok(rows.into_iter().collect())
}

fn resolve_destinations(
    route_id: Uuid,
    destination_ids: &[Uuid],
    sea_areas: &HashMap<Uuid, String>,
) -> Result<Vec<Destination>, TripDataError> {
    if destination_ids.is_empty() {
        return Err(TripDataError::IncompleteRoute { route_id });
    }
    let mut destinations = Vec::with_capacity(destination_ids.len());
    for &id in destination_ids {
        let Some(name) = sea_areas.get(&id) else {
            return Err(TripDataError::IncompleteRoute { route_id });
        };
        destinations.push(Destination {
            id,
            sea_area_name: name.clone(),
        });
    }
    Ok(destinations)
}

fn build_trip(row: TripRow, sea_areas: &HashMap<Uuid, String>) -> Result<Trip, TripDataError> {
    let destinations = resolve_destinations(row.route_id, &row.destination_ids, sea_areas)?;
    Ok(Trip {
        id: row.id,
        departure_at: row.departure_at,
        vessel_id: row.vessel_id,
        vessel_type: row.vessel_type,
        vessel_max_wave_m: row.vessel_max_wave_m,
        destinations,
    })
}

fn build_trips(
    rows: Vec<TripRow>,
    sea_areas: &HashMap<Uuid, String>,
) -> Result<Vec<Trip>, TripDataError> {
    rows.into_iter()
        .map(|row| build_trip(row, sea_areas))
        .collect()
}

pub async fn load_operator_trips(
    conn: &mut PgConnection,
    operator_id: Uuid,
    from: DateTime<Utc>,
    until: DateTime<Utc>,
) -> Result<Vec<Trip>, TripDataError> {
    let rows: Vec<TripRow> = sqlx::query_as(
        "SELECT t.id, t.route_id, t.departure_at, t.vessel_id, v.vessel_type,
                v.max_wave_m::float8 AS vessel_max_wave_m, r.destination_ids
         FROM trips t
         JOIN vessels v ON v.operator_id = t.operator_id AND v.id = t.vessel_id
         JOIN routes r ON r.operator_id = t.operator_id AND r.id = t.route_id
         WHERE t.operator_id = $1 AND t.status <> 'cancelled'
           AND t.departure_at >= $2 AND t.departure_at <= $3
         ORDER BY t.departure_at, t.id",
    )
    .bind(operator_id)
    .bind(from)
    .bind(until)
    .fetch_all(&mut *conn)
    .await?;

    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let sea_areas = load_destination_sea_areas(&mut *conn, operator_id).await?;
    build_trips(rows, &sea_areas)
}

pub async fn load_case_trips(
    pool: &PgPool,
    operator_id: Uuid,
    case_id: Uuid,
    from: DateTime<Utc>,
    until: DateTime<Utc>,
) -> Result<Vec<Trip>, TripDataError> {
    let rows: Vec<TripRow> = sqlx::query_as(
        "SELECT t.id, t.route_id, t.departure_at, t.vessel_id, v.vessel_type,
                v.max_wave_m::float8 AS vessel_max_wave_m, r.destination_ids
         FROM case_trips ct
         JOIN trips t ON t.operator_id = ct.operator_id AND t.id = ct.trip_id
         JOIN vessels v ON v.operator_id = t.operator_id AND v.id = t.vessel_id
         JOIN routes r ON r.operator_id = t.operator_id AND r.id = t.route_id
         WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.active
           AND t.status <> 'cancelled'
           AND t.departure_at >= $3 AND t.departure_at <= $4
         ORDER BY t.departure_at, t.id",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(from)
    .bind(until)
    .fetch_all(pool)
    .await?;

    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let sea_areas = load_destination_sea_areas(pool, operator_id).await?;
    build_trips(rows, &sea_areas)
}

pub async fn load_active_trip(
    pool: &PgPool,
    operator_id: Uuid,
    case_id: Uuid,
    trip_id: Uuid,
) -> Result<Trip, TripDataError> {
    let row: TripRow = sqlx::query_as(
        "SELECT t.id, t.route_id, t.departure_at, t.vessel_id, v.vessel_type,
                v.max_wave_m::float8 AS vessel_max_wave_m, r.destination_ids
         FROM case_trips ct
         JOIN trips t ON t.operator_id = ct.operator_id AND t.id = ct.trip_id
         JOIN vessels v ON v.operator_id = t.operator_id AND v.id = t.vessel_id
         JOIN routes r ON r.operator_id = t.operator_id AND r.id = t.route_id
         WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.trip_id = $3
           AND ct.active AND t.status <> 'cancelled'",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(trip_id)
    .fetch_optional(pool)
    .await?
    .ok_or(TripDataError::NotFound)?;

    let sea_areas = load_destination_sea_areas(pool, operator_id).await?;
    build_trip(row, &sea_areas)
}

type ActiveTripVesselRow = (Uuid, DateTime<Utc>, Uuid, String, f64);
type RouteRow = (Uuid, String, Vec<Uuid>, i64);

/// Rute kandidat yang Destinasinya tidak lengkap dilewati agar tidak ditawarkan sebagai Rute yang tidak terdampak menurut data.
pub async fn load_alternative_routes(
    pool: &PgPool,
    operator_id: Uuid,
    case_id: Uuid,
    trip_id: Uuid,
) -> Result<Vec<RouteCandidate>, TripDataError> {
    let (current_route_id, departure_at, vessel_id, vessel_type, vessel_max_wave_m): ActiveTripVesselRow =
        sqlx::query_as(
            "SELECT t.route_id, t.departure_at, t.vessel_id, v.vessel_type, v.max_wave_m::float8
             FROM case_trips ct
             JOIN trips t ON t.operator_id = ct.operator_id AND t.id = ct.trip_id
             JOIN vessels v ON v.operator_id = t.operator_id AND v.id = t.vessel_id
             WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.trip_id = $3
               AND ct.active AND t.status <> 'cancelled'",
        )
        .bind(operator_id)
        .bind(case_id)
        .bind(trip_id)
        .fetch_optional(pool)
        .await?
        .ok_or(TripDataError::NotFound)?;

    let rows: Vec<RouteRow> = sqlx::query_as(
        "SELECT id, name, destination_ids, extra_cost
         FROM routes
         WHERE operator_id = $1 AND id <> $2
         ORDER BY extra_cost, name, id",
    )
    .bind(operator_id)
    .bind(current_route_id)
    .fetch_all(pool)
    .await?;

    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let sea_areas = load_destination_sea_areas(pool, operator_id).await?;
    let mut candidates = Vec::new();
    for (id, name, dest_ids, extra_cost) in rows {
        let Ok(destinations) = resolve_destinations(id, &dest_ids, &sea_areas) else {
            continue;
        };
        candidates.push(RouteCandidate {
            id,
            name,
            extra_cost,
            trip: Trip {
                id: trip_id,
                departure_at,
                vessel_id,
                vessel_type: vessel_type.clone(),
                vessel_max_wave_m,
                destinations,
            },
        });
    }
    Ok(candidates)
}
