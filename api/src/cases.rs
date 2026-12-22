use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};
use sqlx::{PgPool, types::Uuid};

use crate::{
    affected::{self, Destination, HORIZON_HOURS, Trip},
    trace::CaseStatus,
    weather::Warning
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedCase {
    pub id: Uuid,
    pub operator_id: Uuid,
    pub trigger_id: Uuid,
    pub status: CaseStatus,
    pub trip_ids: Vec<Uuid>
}

enum TriggerSource {
    BmkgWarning(Uuid),
    StormSimulation
}

#[derive(sqlx::FromRow)]
struct  TripRow {
    id: Uuid,
    departure_at: DateTime<Utc>,
    vessel_id: Uuid,
    vessel_type: String,
    vessel_max_wave_m: f64,
    destination_ids: Vec<Uuid>
}

async fn load_operator_trips(
    pool: &PgPool,
    operator_id: Uuid,
    now: DateTime<Utc>
) -> Result<Vec<Trip>, sqlx::Error> {
    let horizon_end = now + TimeDelta::hours(HORIZON_HOURS);
    let rows: Vec<TripRow> = sqlx::query_as(
        "SELECT t.id, t.departure_at, t.vessel_id, v.vessel_type,
                        v.max_wave_m::float8 AS vessel_max_wave_m, r.destination_ids
                 FROM trips t
                 JOIN vessels v ON v.operator_id = t.operator_id AND v.id = t.vessel_id
                 JOIN routes r ON r.operator_id = t.operator_id AND r.id = t.route_id
                 WHERE t.operator_id = $1 AND t.status <> 'cancelled'
                   AND t.departure_at >= $2 AND t.departure_at <= $3
                 ORDER BY t.departure_at, t.id",
    )
    .bind(operator_id).bind(now).bind(horizon_end)
    .fetch_all(pool).await?;

    if rows.is_empty(){
        return Ok(Vec::new())
    }

    let dest: HashMap<Uuid, String> = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT d.id, s.name FROM destinations d JOIN sea_areas s ON s.code = d.sea_area_code WHERE d.operator_id = $1",
    )
    .bind(operator_id).fetch_all(pool).await?
    .into_iter().collect();

    Ok(rows.into_iter().map(|r| Trip {
        id: r.id,
        departure_at: r.departure_at,
        vessel_id: r.vessel_id,
        vessel_type: r.vessel_type,
        vessel_max_wave_m: r.vessel_max_wave_m,
        destinations: r.destination_ids.into_iter().filter_map(|id| {
        dest.get(&id).map(|name| Destination { id, sea_area_name: name.clone() })
    }).collect(),
    }).collect()
    )
}

async fn open_case_for_operator(
    pool: &PgPool,
    operator_id: Uuid,
    source: TriggerSource,
    warnings: &[Warning],
    now: DateTime<Utc>
) -> Result<Option<OpenedCase>, sqlx::Error> {
    let trips = load_operator_trips(pool, operator_id, now).await?;
    let affected = affected::find_affected_trips(&trips, warnings, &[], now);
    if affected.is_empty() {
        return Ok(None);
    }

    let mut tx = pool.begin().await?;
    let trigger_id: Option<Uuid> = match source {
        TriggerSource::BmkgWarning(snapshot_id) => sqlx::query_scalar(
            "INSERT INTO triggers (operator_id, kind, snapshot_id)
             VALUES ($1, 'bmkg_warning', $2)
             ON CONFLICT (operator_id, snapshot_id) WHERE snapshot_id IS NOT NULL DO NOTHING
             RETURNING id",
        ).bind(operator_id).bind(snapshot_id).fetch_optional(&mut *tx).await?,
        TriggerSource::StormSimulation => Some(sqlx::query_scalar(
            "INSERT INTO triggers (operator_id, kind)
             VALUES ($1, 'storm_simulation') RETURNING id",
        ).bind(operator_id).fetch_one(&mut *tx).await?),
    };
    let Some(trigger_id) = trigger_id else {
        return Ok(None);
    };

    let case_id: Uuid = sqlx::query_scalar(
        "INSERT INTO cases (operator_id, trigger_id, status)
                 VALUES ($1, $2, 'draft') RETURNING id",
    ).bind(operator_id).bind(trigger_id).fetch_one(&mut *tx).await?;


    let mut trip_ids = Vec::new();
    for item in affected {
        let inserted: Option<Uuid> = sqlx::query_scalar(
            "INSERT INTO case_trips (case_id, trip_id, operator_id, active)
             VALUES ($1, $2, $3, true)
             ON CONFLICT (trip_id) WHERE active DO NOTHING
             RETURNING trip_id",
        ).bind(case_id).bind(item.trip_id).bind(operator_id).fetch_optional(&mut *tx).await?;
        if let Some(id) = inserted {
            trip_ids.push(id);
        }
    }
    if trip_ids.is_empty() {
        tx.rollback().await?;
        return Ok(None);
    }
    tx.commit().await?;
    Ok(Some(OpenedCase { id: case_id, operator_id, trigger_id, status: CaseStatus::Draft, trip_ids }))
}

pub async fn open_cases_for_snapshot(
    pool: &PgPool,
    snapshot_id: Uuid,
    now: DateTime<Utc>
) -> Result<Vec<OpenedCase>, sqlx::Error> {
    let raw_warnings: Vec<(String, String, f64, DateTime<Utc>, DateTime<Utc>)> = sqlx::query_as(
        "SELECT w.sea_area_name, w.category, w.wave_max_m::float8, w.valid_from, w.valid_until
                 FROM weather_warnings w
                 JOIN weather_snapshots s ON s.id = w.snapshot_id
                 WHERE w.snapshot_id = $1 AND s.ok"
    )
    .bind(snapshot_id).fetch_all(pool).await?;

    if raw_warnings.is_empty() {
        return Ok(Vec::new());
    }

    let warnings: Vec<Warning> = raw_warnings
        .into_iter()
        .map(|(sea_area_name, category, wave_max_m, valid_from, valid_until)| Warning {
            sea_area_name, category, wave_max_m, valid_from, valid_until,
        })
        .collect();

    let horizon_end = now + TimeDelta::hours(HORIZON_HOURS);
    let operator_ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT operator_id FROM trips
         WHERE status <> 'cancelled' AND departure_at >= $1 AND departure_at <= $2
         ORDER BY operator_id",
    )
    .bind(now)
    .bind(horizon_end)
    .fetch_all(pool)
    .await?;

    let mut opened = Vec::new();
    for operator_id in operator_ids {
        if let Some(case) = open_case_for_operator(pool, operator_id, TriggerSource::BmkgWarning(snapshot_id),
            &warnings, now).await? {
                opened.push(case);
         }
    }
    Ok(opened)
}

pub async fn open_case_for_simulation(
    pool: &PgPool,
    operator_id: Uuid,
    warnings: &[Warning],
    now: DateTime<Utc>
) -> Result<Option<OpenedCase>, sqlx::Error> {
    if warnings.is_empty() {
        return Ok(None)
    }
    open_case_for_operator(pool, operator_id, TriggerSource::StormSimulation, warnings, now).await
}
