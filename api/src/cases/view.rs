use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, State, rejection::PathRejection},
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Uuid;

use super::{CaseOutcome, CaseStatus, OutcomeError, case_outcome};
use crate::{
    AppState, affected::Reason, api_error, internal, options::followup, session::SessionUser,
};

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
                (SELECT count(*) FROM case_participants cp
                 WHERE cp.operator_id = ct.operator_id AND cp.case_id = ct.case_id
                   AND cp.trip_id = ct.trip_id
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

pub async fn get_case_outcome(
    State(state): State<AppState>,
    user: SessionUser,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<CaseOutcome>, Response> {
    let not_found = || api_error(StatusCode::NOT_FOUND, "not_found", "Kasus tidak ditemukan");
    let Path(case_id) = id.map_err(|_| not_found())?;

    match case_outcome(&state.pool, user.operator_id, case_id).await {
        Ok(outcome) => Ok(Json(outcome)),
        Err(OutcomeError::NotFound) => Err(not_found()),
        Err(OutcomeError::NotApproved) => Err(api_error(
            StatusCode::CONFLICT,
            "not_approved",
            "Kasus belum disetujui, jadi belum punya hasil",
        )),
        Err(OutcomeError::Cash(error)) => Err(internal(format!("hasil Kasus: {error:?}"))),
        Err(OutcomeError::Db(error)) => Err(internal(error)),
    }
}
