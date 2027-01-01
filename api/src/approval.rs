use std::collections::HashSet;

use axum::{
    Json,
    extract::{
        Path, State,
        rejection::{JsonRejection, PathRejection},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, types::Uuid};

use crate::{
    AppState,
    agent::trace::CaseStatusEvent,
    api_error,
    cases::{
        CaseStatus,
        lifecycle::{self, ApprovalDetails, TransitionError},
    },
    internal, invalid_input,
    option_link::{self, OptionLinkError},
    reschedule::format_wib,
    session::SessionUser,
    tenant::Role,
};

const MAX_TEXT_CHARS: usize = 1000;

#[derive(Debug)]
pub enum ApprovalError {
    NotFound,
    OwnerOnly,
    WrongStatus,
    MissingOptions,
    InvalidInput(&'static str),
    /// Membawa keberangkatan efektif paling awal di Kasus.
    DeadlineTooLate(DateTime<Utc>),
    Links(OptionLinkError),
    Db(sqlx::Error),
}

impl From<sqlx::Error> for ApprovalError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(error)
    }
}

impl From<TransitionError> for ApprovalError {
    fn from(error: TransitionError) -> Self {
        match error {
            TransitionError::NotFound => Self::NotFound,
            TransitionError::WrongStatus(_) => Self::WrongStatus,
            TransitionError::MissingOptions => Self::MissingOptions,
            TransitionError::Db(error) => Self::Db(error),
        }
    }
}

// Field asing (termasuk nominal) ditolak, bukan diabaikan diam-diam.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub trip_id: Uuid,
    pub trip_option_id: Uuid,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApproveInput {
    pub decisions: Vec<Decision>,
    pub response_deadline: DateTime<Utc>,
    pub message_template: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RejectInput {
    pub note: String,
}

fn require_owner(user: &SessionUser) -> Result<(), ApprovalError> {
    match user.role {
        Role::Owner => Ok(()),
        Role::AdminOps => Err(ApprovalError::OwnerOnly),
    }
}

fn clean_text<'a>(raw: &'a str, message: &'static str) -> Result<&'a str, ApprovalError> {
    let text = raw.trim();
    if text.is_empty() || text.chars().count() > MAX_TEXT_CHARS {
        return Err(ApprovalError::InvalidInput(message));
    }
    Ok(text)
}

pub async fn submit(
    pool: &PgPool,
    user: SessionUser,
    case_id: Uuid,
) -> Result<CaseStatus, ApprovalError> {
    let mut tx = pool.begin().await?;
    let status = lifecycle::submit(&mut tx, user.operator_id, case_id, user.user_id).await?;
    tx.commit().await?;
    Ok(status)
}

async fn save_decisions(
    conn: &mut PgConnection,
    user: SessionUser,
    case_id: Uuid,
    decisions: &[Decision],
    now: DateTime<Utc>,
) -> Result<(), ApprovalError> {
    let active_trips: HashSet<Uuid> = sqlx::query_scalar(
        "SELECT trip_id FROM case_trips WHERE operator_id = $1 AND case_id = $2 AND active",
    )
    .bind(user.operator_id)
    .bind(case_id)
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .collect();
    let decided: HashSet<Uuid> = decisions.iter().map(|d| d.trip_id).collect();
    if decided != active_trips || decisions.len() != active_trips.len() {
        return Err(ApprovalError::InvalidInput(
            "setiap Trip di Kasus wajib punya tepat satu Keputusan Trip",
        ));
    }

    for decision in decisions {
        let updated = sqlx::query(
            "UPDATE case_trips ct
             SET decision_option_id = o.id, decided_by = $5, decided_at = $6
             FROM trip_options o
             WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.trip_id = $3 AND ct.active
               AND o.operator_id = ct.operator_id AND o.case_id = ct.case_id
               AND o.trip_id = ct.trip_id AND o.id = $4",
        )
        .bind(user.operator_id)
        .bind(case_id)
        .bind(decision.trip_id)
        .bind(decision.trip_option_id)
        .bind(user.user_id)
        .bind(now)
        .execute(&mut *conn)
        .await?;
        if updated.rows_affected() != 1 {
            return Err(ApprovalError::InvalidInput(
                "Opsi Trip bukan milik Trip tersebut",
            ));
        }

        sqlx::query(
            "UPDATE trips t
             SET departure_at = COALESCE(o.new_departure_at, t.departure_at),
               vessel_id = COALESCE(o.new_vessel_id, t.vessel_id),
               route_id = COALESCE(o.new_route_id, t.route_id),
               status = CASE o.kind
                 WHEN 'postpone' THEN 'postponed'
                 WHEN 'cancel' THEN 'cancelled'
                 ELSE t.status
                END
             FROM trip_options o
             WHERE t.operator_id = $1 AND t.id = $2
               AND o.operator_id = t.operator_id AND o.case_id = $3
               AND o.trip_id = t.id AND o.id = $4",
        )
        .bind(user.operator_id)
        .bind(decision.trip_id)
        .bind(case_id)
        .bind(decision.trip_option_id)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Dipanggil setelah `save_decisions`, jadi `trips` sudah berisi keberangkatan efektif:
/// tunda memakai jadwal baru, ganti kapal dan alih rute jadwal semula, batal tidak membatasi.
async fn require_deadline_before_departure(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
    deadline: DateTime<Utc>,
) -> Result<(), ApprovalError> {
    let earliest: Option<DateTime<Utc>> = sqlx::query_scalar(
        "SELECT min(t.departure_at)
         FROM case_trips ct
         JOIN trips t ON t.operator_id = ct.operator_id AND t.id = ct.trip_id
         WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.active AND t.status <> 'cancelled'",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_one(conn)
    .await?;
    match earliest {
        Some(departure) if deadline >= departure => Err(ApprovalError::DeadlineTooLate(departure)),
        _ => Ok(()),
    }
}

pub async fn approve(
    pool: &PgPool,
    user: SessionUser,
    case_id: Uuid,
    input: &ApproveInput,
    now: DateTime<Utc>,
) -> Result<CaseStatus, ApprovalError> {
    require_owner(&user)?;
    if input.response_deadline <= now {
        return Err(ApprovalError::InvalidInput(
            "Tenggat Jawaban harus di masa depan",
        ));
    }
    let template = input
        .message_template
        .as_deref()
        .map(|t| clean_text(t, "teks pesan wajib 1 sampai 1000 karakter"))
        .transpose()?;

    let mut tx = pool.begin().await?;
    lifecycle::lock_for_review(&mut tx, user.operator_id, case_id).await?;
    save_decisions(&mut tx, user, case_id, &input.decisions, now).await?;
    require_deadline_before_departure(&mut tx, user.operator_id, case_id, input.response_deadline)
        .await?;
    let status = lifecycle::mark_awaiting_responses(
        &mut tx,
        user.operator_id,
        case_id,
        ApprovalDetails {
            approved_by: user.user_id,
            approved_at: now,
            response_deadline: input.response_deadline,
            message_template: template,
        },
    )
    .await?;
    option_link::issue_links(
        &mut tx,
        user.operator_id,
        case_id,
        input.response_deadline,
        template,
    )
    .await
    .map_err(ApprovalError::Links)?;
    tx.commit().await?;
    Ok(status)
}

pub async fn reject(
    pool: &PgPool,
    user: SessionUser,
    case_id: Uuid,
    note: &str,
) -> Result<CaseStatus, ApprovalError> {
    require_owner(&user)?;
    let note = clean_text(note, "catatan penolakan wajib 1 sampai 1000 karakter")?;

    let mut tx = pool.begin().await?;
    let next = lifecycle::reject(&mut tx, user.operator_id, case_id, note).await?;
    tx.commit().await?;
    Ok(next)
}

impl IntoResponse for ApprovalError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found", "Kasus tidak ditemukan"),
            Self::OwnerOnly => (
                StatusCode::FORBIDDEN,
                "owner_only",
                "hanya Owner yang bisa menyetujui atau menolak Kasus",
            ),
            Self::WrongStatus => (
                StatusCode::CONFLICT,
                "wrong_case_status",
                "status Kasus tidak mengizinkan tindakan ini",
            ),
            Self::MissingOptions => (
                StatusCode::CONFLICT,
                "case_not_submittable",
                "setiap Trip di Kasus wajib punya Opsi Trip",
            ),
            Self::InvalidInput(message) => return invalid_input(message),
            Self::DeadlineTooLate(departure) => {
                return invalid_input(&format!(
                    "Tenggat Jawaban harus sebelum keberangkatan paling awal di Kasus, yaitu {} WIB",
                    format_wib(departure)
                ));
            }
            Self::Links(error) => return error.into_response(),
            Self::Db(error) => return internal(error),
        };
        api_error(status, code, message)
    }
}

type CaseId = Result<Path<Uuid>, PathRejection>;

fn parse_id(id: CaseId) -> Result<Uuid, ApprovalError> {
    id.map(|Path(case_id)| case_id)
        .map_err(|_| ApprovalError::NotFound)
}

fn parse_body<T>(body: Result<Json<T>, JsonRejection>) -> Result<T, ApprovalError> {
    body.map(|Json(input)| input)
        .map_err(|_| ApprovalError::InvalidInput("isi request tidak valid"))
}

fn status_reply(
    state: &AppState,
    user: SessionUser,
    case_id: Uuid,
    status: CaseStatus,
) -> Json<Value> {
    let reason = (status == CaseStatus::NeedsManualHandling)
        .then(|| "Owner menolak draf dua kali".to_string());
    state.trace_hub.publish_status(
        user.operator_id,
        CaseStatusEvent {
            case_id,
            status,
            reason,
        },
    );
    Json(json!({"status": status}))
}

pub async fn submit_case(
    State(state): State<AppState>,
    user: SessionUser,
    id: CaseId,
) -> Result<Json<Value>, ApprovalError> {
    let case_id = parse_id(id)?;
    let status = submit(&state.pool, user, case_id).await?;
    Ok(status_reply(&state, user, case_id, status))
}

pub async fn approve_case(
    State(state): State<AppState>,
    user: SessionUser,
    id: CaseId,
    body: Result<Json<ApproveInput>, JsonRejection>,
) -> Result<Json<Value>, ApprovalError> {
    require_owner(&user)?;
    let case_id = parse_id(id)?;
    let input = parse_body(body)?;
    let status = approve(&state.pool, user, case_id, &input, state.clock.now()).await?;
    Ok(status_reply(&state, user, case_id, status))
}

pub async fn reject_case(
    State(state): State<AppState>,
    user: SessionUser,
    id: CaseId,
    body: Result<Json<RejectInput>, JsonRejection>,
) -> Result<Json<Value>, ApprovalError> {
    require_owner(&user)?;
    let case_id = parse_id(id)?;
    let input = parse_body(body)?;
    let status = reject(&state.pool, user, case_id, &input.note).await?;
    let reply = status_reply(&state, user, case_id, status);
    if status == CaseStatus::Rejected {
        state.runner.enqueue(user.operator_id, case_id);
    }
    Ok(reply)
}
