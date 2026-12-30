use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, State, rejection::PathRejection},
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{
    PgConnection, PgPool, Postgres, Transaction,
    types::{Json as SqlJson, Uuid},
};

use crate::{
    AppState,
    affected::{self, Destination, HORIZON_HOURS, Reason, SailingNotice, Trip},
    agent::{self, RunOutcome, ToolExecutor},
    api_error, followup, internal,
    llm::LlmClient,
    session::SessionUser,
    trace::CaseStatus,
    weather::Warning,
};

pub const DAILY_CASE_LIMIT: i64 = 20;

#[derive(Debug)]
pub enum OpenCaseError {
    SimulationRateLimited,
    DailyLimitReached,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for OpenCaseError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedCase {
    pub id: Uuid,
    pub operator_id: Uuid,
    pub trigger_id: Uuid,
    pub status: CaseStatus,
    pub trip_ids: Vec<Uuid>,
    pub updated: bool,
}

#[derive(Debug)]
pub enum RedraftError {
    NotFound,
    WrongStatus,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for RedraftError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(error)
    }
}

#[derive(sqlx::FromRow)]
struct ActiveCaseTrip {
    trip_id: Uuid,
    case_id: Uuid,
    status: CaseStatus,
    decision_kind: Option<String>,
}

async fn load_active_case_trips(
    conn: &mut PgConnection,
    operator_id: Uuid,
    affected_ids: &[Uuid],
) -> Result<HashMap<Uuid, ActiveCaseTrip>, sqlx::Error> {
    let rows: Vec<ActiveCaseTrip> = sqlx::query_as(
        "SELECT ct.trip_id, ct.case_id, c.status, o.kind AS decision_kind
                 FROM case_trips ct
                 JOIN cases c ON c.operator_id = ct.operator_id AND c.id = ct.case_id
                 LEFT JOIN trip_options o ON o.operator_id = ct.operator_id AND o.id = ct.decision_option_id
                 WHERE ct.operator_id = $1 AND ct.active AND ct.trip_id = ANY($2)
                 ORDER BY c.created_at, c.id
                 FOR UPDATE OF c"
    )
    .bind(operator_id)
    .bind(affected_ids)
    .fetch_all(&mut *conn)
    .await?;

    Ok(rows.into_iter().map(|r| (r.trip_id, r)).collect())
}

async fn reset_unapproved_case(
    tx: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
    trigger_id: Uuid,
    keep_trip_ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE case_trips
         SET active = false
         WHERE operator_id = $1 AND case_id = $2 AND active AND NOT (trip_id = ANY($3))",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(keep_trip_ids)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE case_trips
         SET decision_option_id = NULL, decided_by = NULL, decided_at = NULL
         WHERE operator_id = $1 AND case_id = $2",
    )
    .bind(operator_id)
    .bind(case_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM trip_options WHERE operator_id = $1 AND case_id = $2")
        .bind(operator_id)
        .bind(case_id)
        .execute(&mut *tx)
        .await?;

    sqlx::query(
        "UPDATE cases SET trigger_id = $3, status = 'draft', submitted_by = NULL
         WHERE operator_id = $1 AND id = $2",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(trigger_id)
    .execute(&mut *tx)
    .await?;

    Ok(())
}

enum TriggerSource {
    BmkgWarning(Uuid),
    StormSimulation,
    SailingNotice(Uuid),
}

#[derive(sqlx::FromRow)]
struct TripRow {
    id: Uuid,
    departure_at: DateTime<Utc>,
    vessel_id: Uuid,
    vessel_type: String,
    vessel_max_wave_m: f64,
    destination_ids: Vec<Uuid>,
}

async fn load_operator_trips(
    conn: &mut PgConnection,
    operator_id: Uuid,
    now: DateTime<Utc>,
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
    .bind(operator_id)
    .bind(now)
    .bind(horizon_end)
    .fetch_all(&mut *conn)
    .await?;

    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let dest: HashMap<Uuid, String> = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT d.id, s.name FROM destinations d
             JOIN sea_areas s ON s.code = d.sea_area_code WHERE d.operator_id = $1",
    )
    .bind(operator_id)
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .collect();

    Ok(rows
        .into_iter()
        .map(|r| Trip {
            id: r.id,
            departure_at: r.departure_at,
            vessel_id: r.vessel_id,
            vessel_type: r.vessel_type,
            vessel_max_wave_m: r.vessel_max_wave_m,
            destinations: r
                .destination_ids
                .into_iter()
                .filter_map(|id| {
                    dest.get(&id).map(|name| Destination {
                        id,
                        sea_area_name: name.clone(),
                    })
                })
                .collect(),
        })
        .collect())
}

async fn open_case_in_tx(
    tx: &mut PgConnection,
    operator_id: Uuid,
    source: TriggerSource,
    warnings: &[Warning],
    notices: &[SailingNotice],
    now: DateTime<Utc>,
) -> Result<Option<OpenedCase>, OpenCaseError> {
    // Kunci baris Operator sebelum membaca Trip, supaya perubahan Trip yang baru di-commit ikut
    // terbaca. Kunci yang sama membuat cek batas pemakaian aman dari request paralel.
    sqlx::query("SELECT id FROM operators WHERE id = $1 FOR UPDATE")
        .bind(operator_id)
        .execute(&mut *tx)
        .await?;

    let trips = load_operator_trips(&mut *tx, operator_id, now).await?;
    let affected = affected::find_affected_trips(&trips, warnings, notices, now);
    if matches!(source, TriggerSource::BmkgWarning(_)) && affected.is_empty() {
        return Ok(None);
    }

    if matches!(source, TriggerSource::StormSimulation) {
        let recently_simulated: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1 FROM triggers
                WHERE operator_id = $1
                  AND kind = 'storm_simulation'
                  AND created_at > now() - interval '1 minute'
            )",
        )
        .bind(operator_id)
        .fetch_one(&mut *tx)
        .await?;
        if recently_simulated {
            return Err(OpenCaseError::SimulationRateLimited);
        }
    }

    let cases_today: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM cases
         WHERE operator_id = $1
           AND created_at >= date_trunc('day', now() AT TIME ZONE 'Asia/Jakarta') AT TIME ZONE 'Asia/Jakarta'",
    )
    .bind(operator_id)
    .fetch_one(&mut *tx)
    .await?;
    if cases_today >= DAILY_CASE_LIMIT {
        return Err(OpenCaseError::DailyLimitReached);
    }

    if affected.is_empty() {
        return Ok(None);
    }

    let trigger_id: Option<Uuid> = match source {
        TriggerSource::BmkgWarning(snapshot_id) => {
            sqlx::query_scalar(
                "INSERT INTO triggers (operator_id, kind, snapshot_id)
             VALUES ($1, 'bmkg_warning', $2)
             ON CONFLICT (operator_id, snapshot_id) WHERE snapshot_id IS NOT NULL DO NOTHING
             RETURNING id",
            )
            .bind(operator_id)
            .bind(snapshot_id)
            .fetch_optional(&mut *tx)
            .await?
        }
        TriggerSource::StormSimulation => {
            let serialized = serde_json::to_value(warnings).unwrap_or_else(|_| serde_json::json!([]));
            Some(
                sqlx::query_scalar(
                    "INSERT INTO triggers (operator_id, kind, simulated_warnings)
                 VALUES ($1, 'storm_simulation', $2) RETURNING id",
                )
                .bind(operator_id)
                .bind(serialized)
                .fetch_one(&mut *tx)
                .await?,
            )
        }
        TriggerSource::SailingNotice(notice_id) => Some(
            sqlx::query_scalar(
                "INSERT INTO triggers (operator_id, kind, notice_id)
             VALUES ($1, 'sailing_notice', $2) RETURNING id",
            )
            .bind(operator_id)
            .bind(notice_id)
            .fetch_one(&mut *tx)
            .await?,
        ),
    };
    let Some(trigger_id) = trigger_id else {
        return Ok(None);
    };

    let affected_ids: Vec<Uuid> = affected.iter().map(|item| item.trip_id).collect();
    let active_map = load_active_case_trips(&mut *tx, operator_id, &affected_ids).await?;
    let mut target_unapproved: Option<Uuid> = None;
    let mut to_deactivate: Vec<(Uuid, Uuid)> = Vec::new();
    let mut trip_ids: Vec<Uuid> = Vec::new();

    for &trip_id in &affected_ids {
        match active_map.get(&trip_id) {
            None => trip_ids.push(trip_id),
            Some(act)
                if matches!(
                    act.status,
                    CaseStatus::Draft | CaseStatus::Submitted | CaseStatus::Rejected
                ) =>
            {
                let target = *target_unapproved.get_or_insert(act.case_id);
                if act.case_id == target {
                    trip_ids.push(trip_id);
                }
            }
            Some(act)
                if matches!(
                    act.status,
                    CaseStatus::Approved | CaseStatus::AwaitingResponses | CaseStatus::Done
                ) && act.decision_kind.as_deref() == Some("postpone") =>
            {
                to_deactivate.push((act.case_id, trip_id));
                trip_ids.push(trip_id);
            }
            Some(_) => {}
        }
    }
    if trip_ids.is_empty() {
        return Ok(None);
    }

    for (old_case_id, trip_id) in to_deactivate {
        sqlx::query(
            "UPDATE case_trips SET active = false
             WHERE operator_id = $1 AND case_id = $2 AND trip_id = $3 AND active",
        )
        .bind(operator_id)
        .bind(old_case_id)
        .bind(trip_id)
        .execute(&mut *tx)
        .await?;
    }

    let (case_id, updated) = match target_unapproved {
        Some(existing_id) => {
            reset_unapproved_case(&mut *tx, operator_id, existing_id, trigger_id, &trip_ids)
                .await?;
            (existing_id, true)
        }
        None => {
            let new_id: Uuid = sqlx::query_scalar(
                "INSERT INTO cases (operator_id, trigger_id, status)
                 VALUES ($1, $2, 'draft') RETURNING id",
            )
            .bind(operator_id)
            .bind(trigger_id)
            .fetch_one(&mut *tx)
            .await?;
            (new_id, false)
        }
    };

    for item in affected.iter().filter(|a| trip_ids.contains(&a.trip_id)) {
        sqlx::query(
            "INSERT INTO case_trips (case_id, trip_id, operator_id, active,
                                     original_vessel_id, original_route_id, affected_reasons)
             SELECT $1, t.id, t.operator_id, true, t.vessel_id, t.route_id, $4
             FROM trips t WHERE t.operator_id = $3 AND t.id = $2
             ON CONFLICT (case_id, trip_id) DO UPDATE
             SET active = true, decision_option_id = NULL, decided_by = NULL, decided_at = NULL,
                 original_vessel_id = EXCLUDED.original_vessel_id,
                 original_route_id = EXCLUDED.original_route_id,
                 affected_reasons = EXCLUDED.affected_reasons",
        )
        .bind(case_id)
        .bind(item.trip_id)
        .bind(operator_id)
        .bind(SqlJson(&item.reasons))
        .execute(&mut *tx)
        .await?;
    }
    Ok(Some(OpenedCase {
        id: case_id,
        operator_id,
        trigger_id,
        status: CaseStatus::Draft,
        trip_ids,
        updated,
    }))
}

async fn open_case_for_operator(
    pool: &PgPool,
    operator_id: Uuid,
    source: TriggerSource,
    warnings: &[Warning],
    now: DateTime<Utc>,
) -> Result<Option<OpenedCase>, OpenCaseError> {
    let mut tx = pool.begin().await?;
    let opened = open_case_in_tx(&mut tx, operator_id, source, warnings, &[], now).await?;
    if opened.is_some() {
        tx.commit().await?;
    } else {
        tx.rollback().await?;
    }
    Ok(opened)
}

pub(crate) async fn open_case_for_notice_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    operator_id: Uuid,
    notice_id: Uuid,
    notice: &SailingNotice,
    now: DateTime<Utc>,
) -> Result<Option<OpenedCase>, OpenCaseError> {
    open_case_in_tx(
        tx,
        operator_id,
        TriggerSource::SailingNotice(notice_id),
        &[],
        std::slice::from_ref(notice),
        now,
    )
    .await
}

pub async fn open_cases_for_snapshot(
    pool: &PgPool,
    snapshot_id: Uuid,
    now: DateTime<Utc>,
) -> Result<Vec<OpenedCase>, sqlx::Error> {
    let raw_warnings: Vec<(String, String, f64, DateTime<Utc>, DateTime<Utc>)> = sqlx::query_as(
        "SELECT w.sea_area_name, w.category, w.wave_max_m::float8, w.valid_from, w.valid_until
                 FROM weather_warnings w
                 JOIN weather_snapshots s ON s.id = w.snapshot_id
                 WHERE w.snapshot_id = $1 AND s.ok",
    )
    .bind(snapshot_id)
    .fetch_all(pool)
    .await?;

    if raw_warnings.is_empty() {
        return Ok(Vec::new());
    }

    let warnings: Vec<Warning> = raw_warnings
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
        match open_case_for_operator(
            pool,
            operator_id,
            TriggerSource::BmkgWarning(snapshot_id),
            &warnings,
            now,
        )
        .await
        {
            Ok(Some(case)) => opened.push(case),
            Ok(None)
            | Err(OpenCaseError::DailyLimitReached | OpenCaseError::SimulationRateLimited) => {}
            Err(OpenCaseError::Db(e)) => return Err(e),
        }
    }
    Ok(opened)
}

pub async fn open_case_for_simulation(
    pool: &PgPool,
    operator_id: Uuid,
    warnings: &[Warning],
    now: DateTime<Utc>,
) -> Result<Option<OpenedCase>, OpenCaseError> {
    if warnings.is_empty() {
        return Ok(None);
    }
    open_case_for_operator(
        pool,
        operator_id,
        TriggerSource::StormSimulation,
        warnings,
        now,
    )
    .await
}

pub(crate) async fn all_active_trips_have_options(
    pool: &PgPool,
    operator_id: Uuid,
    case_id: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) > 0 AND bool_and(EXISTS (
             SELECT 1 FROM trip_options o
             WHERE o.operator_id = ct.operator_id
               AND o.case_id = ct.case_id
               AND o.trip_id = ct.trip_id))
         FROM case_trips ct
         WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.active",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_one(pool)
    .await
}

pub async fn redraft_on_trigger(
    pool: &PgPool,
    llm: &impl LlmClient,
    tools: &impl ToolExecutor,
    operator_id: Uuid,
    case_id: Uuid,
) -> Result<CaseStatus, RedraftError> {
    let status: CaseStatus =
        sqlx::query_scalar("SELECT status FROM cases WHERE operator_id = $1 AND id = $2")
            .bind(operator_id)
            .bind(case_id)
            .fetch_optional(pool)
            .await?
            .ok_or(RedraftError::NotFound)?;
    if status != CaseStatus::Draft {
        return Err(RedraftError::WrongStatus);
    }

    let prompt = "Ada Pemicu baru sebelum Kasus ini disetujui Owner. Cek ulang Trip Terdampak dengan find_affected_trips, susun ulang Opsi Trip beserta Simulasi Kasnya, lalu simpan dengan submit_for_approval.";
    let outcome = agent::run_agent(pool, llm, tools, operator_id, case_id, prompt).await?;

    let complete = all_active_trips_have_options(pool, operator_id, case_id).await?;

    if !matches!(outcome, RunOutcome::Done { .. }) || !complete {
        sqlx::query(
            "UPDATE cases SET status = $3 WHERE operator_id = $1 AND id = $2 AND status = $4",
        )
        .bind(operator_id)
        .bind(case_id)
        .bind(CaseStatus::NeedsManualHandling)
        .bind(CaseStatus::Draft)
        .execute(pool)
        .await?;
        return Ok(CaseStatus::NeedsManualHandling);
    }
    Ok(CaseStatus::Draft)
}

#[derive(Serialize, sqlx::FromRow)]
pub struct CaseSummary {
    id: Uuid,
    status: CaseStatus,
    trigger_kind: String,
    trip_count: i64,
    trip_names: Vec<String>,
    next_departure_at: Option<DateTime<Utc>>,
    last_trigger_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
}

pub async fn list_cases(
    State(state): State<AppState>,
    user: SessionUser,
) -> Result<Json<Vec<CaseSummary>>, Response> {
    // `cases.trigger_id` selalu menunjuk Pemicu terakhir. Nama Trip memakai Rute saat Kasus dibuka,
    // sama seperti `get_case`.
    let rows: Vec<CaseSummary> = sqlx::query_as(
        "SELECT c.id, c.status, tg.kind AS trigger_kind,
                count(ct.trip_id) AS trip_count,
                coalesce(
                    array_agg(r.name ORDER BY t.departure_at, t.id) FILTER (WHERE r.id IS NOT NULL),
                    '{}'
                ) AS trip_names,
                min(t.departure_at) AS next_departure_at,
                tg.created_at AS last_trigger_at,
                c.created_at
         FROM cases c
         JOIN triggers tg ON tg.operator_id = c.operator_id AND tg.id = c.trigger_id
         LEFT JOIN case_trips ct ON ct.operator_id = c.operator_id AND ct.case_id = c.id AND ct.active
         LEFT JOIN trips t ON t.operator_id = c.operator_id AND t.id = ct.trip_id
         LEFT JOIN routes r ON r.operator_id = c.operator_id
                           AND r.id = coalesce(ct.original_route_id, t.route_id)
         WHERE c.operator_id = $1
         GROUP BY c.id, c.status, tg.kind, tg.created_at, c.created_at
         ORDER BY c.created_at DESC, c.id DESC",
    )
    .bind(user.operator_id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal)?;
    Ok(Json(rows))
}

#[derive(Serialize)]
pub struct CaseDetail {
    id: Uuid,
    status: CaseStatus,
    response_deadline: Option<DateTime<Utc>>,
    trips: Vec<CaseTripDetail>,
    messages: Vec<followup::OutboxMessage>,
}

#[derive(Serialize, sqlx::FromRow)]
struct CaseTripDetail {
    trip_id: Uuid,
    departure_at: DateTime<Utc>,
    route_name: String,
    vessel_name: String,
    #[sqlx(json)]
    destinations: Vec<DestinationOut>,
    participant_count: i64,
    #[sqlx(json)]
    reasons: Vec<Reason>,
    #[sqlx(skip)]
    options: Vec<TripOptionOut>,
    decision: Option<Uuid>,
}

#[derive(Serialize, Deserialize)]
struct DestinationOut {
    id: Uuid,
    name: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct TripOptionOut {
    id: Uuid,
    #[serde(skip_serializing)]
    trip_id: Uuid,
    kind: String,
    summary: String,
    new_departure_at: Option<DateTime<Utc>>,
    new_vessel_id: Option<Uuid>,
    new_vessel_name: Option<String>,
    new_route_id: Option<Uuid>,
    new_route_name: Option<String>,
    cash_simulation: Value,
}

pub async fn get_case(
    State(state): State<AppState>,
    user: SessionUser,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<CaseDetail>, Response> {
    let Path(case_id) =
        id.map_err(|_| api_error(StatusCode::NOT_FOUND, "not_found", "Kasus tidak ditemukan"))?;

    let header: Option<(CaseStatus, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT status, response_deadline FROM cases WHERE operator_id = $1 AND id = $2",
    )
    .bind(user.operator_id)
    .bind(case_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?;

    let Some((status, response_deadline)) = header else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "not_found",
            "Kasus tidak ditemukan",
        ));
    };

    // Rute dan Kapal diambil dari keadaan saat Kasus dibuka; `trips` sudah berubah setelah disetujui.
    let mut trips: Vec<CaseTripDetail> = sqlx::query_as(
        "SELECT ct.trip_id, t.departure_at, r.name AS route_name, v.name AS vessel_name,
                (SELECT coalesce(
                     jsonb_agg(jsonb_build_object('id', d.id, 'name', d.name) ORDER BY stop.position),
                     '[]')
                 FROM unnest(r.destination_ids) WITH ORDINALITY AS stop (id, position)
                 JOIN destinations d ON d.operator_id = ct.operator_id AND d.id = stop.id
                ) AS destinations,
                (SELECT count(*) FROM participants p
                 WHERE p.operator_id = ct.operator_id AND p.trip_id = ct.trip_id
                ) AS participant_count,
                coalesce(ct.affected_reasons, '[]') AS reasons,
                ct.decision_option_id AS decision
         FROM case_trips ct
         JOIN trips t ON t.operator_id = ct.operator_id AND t.id = ct.trip_id
         JOIN routes r ON r.operator_id = ct.operator_id
                      AND r.id = coalesce(ct.original_route_id, t.route_id)
         JOIN vessels v ON v.operator_id = ct.operator_id
                       AND v.id = coalesce(ct.original_vessel_id, t.vessel_id)
         WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.active
         ORDER BY t.departure_at ASC, ct.trip_id ASC",
    )
    .bind(user.operator_id)
    .bind(case_id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal)?;

    let option_rows: Vec<TripOptionOut> = sqlx::query_as(
        "SELECT o.id, o.trip_id, o.kind, o.summary, o.new_departure_at, o.cash_simulation,
                o.new_vessel_id, v.name AS new_vessel_name,
                o.new_route_id, r.name AS new_route_name
         FROM trip_options o
         LEFT JOIN vessels v ON v.operator_id = o.operator_id AND v.id = o.new_vessel_id
         LEFT JOIN routes r ON r.operator_id = o.operator_id AND r.id = o.new_route_id
         WHERE o.operator_id = $1 AND o.case_id = $2
         ORDER BY array_position(ARRAY['postpone', 'swap_vessel', 'reroute', 'cancel'], o.kind),
                  o.new_departure_at, v.name, r.name, o.id",
    )
    .bind(user.operator_id)
    .bind(case_id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal)?;

    let mut options_by_trip: HashMap<Uuid, Vec<TripOptionOut>> = HashMap::new();
    for opt in option_rows {
        options_by_trip.entry(opt.trip_id).or_default().push(opt);
    }

    for trip in &mut trips {
        trip.options = options_by_trip.remove(&trip.trip_id).unwrap_or_default();
    }

    let messages =
        followup::fetch_outbox_messages(&state.pool, user.operator_id, Some(case_id)).await?;

    Ok(Json(CaseDetail {
        id: case_id,
        status,
        response_deadline,
        trips,
        messages,
    }))
}
