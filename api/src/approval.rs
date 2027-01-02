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
    AppState, affected,
    agent::trace::CaseStatusEvent,
    api_error,
    cases::{
        self, CaseStatus, RedraftError,
        lifecycle::{self, ApprovalDetails, TransitionError},
    },
    internal, invalid_input,
    options::link::{self, OptionLinkError},
    reschedule::format_wib,
    session::SessionUser,
    tenant::Role,
    trip_data::{self, TripDataError},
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
    /// Keputusan Trip tidak lagi memenuhi syarat menurut data terbaru; pesannya menyebut Trip dan Kapal.
    DecisionOutdated(String),
    NoAffectedTrips,
    LlmUnconfigured,
    TripData(TripDataError),
    Links(OptionLinkError),
    Db(sqlx::Error),
}

impl From<sqlx::Error> for ApprovalError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(error)
    }
}

impl From<TripDataError> for ApprovalError {
    fn from(error: TripDataError) -> Self {
        Self::TripData(error)
    }
}

impl From<RedraftError> for ApprovalError {
    fn from(error: RedraftError) -> Self {
        match error {
            RedraftError::Transition(error) => error.into(),
            RedraftError::NoAffectedTrips => Self::NoAffectedTrips,
            RedraftError::TripData(error) => error.into(),
        }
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

#[derive(sqlx::FromRow)]
struct DecidedTrip {
    trip_id: Uuid,
    route_name: String,
    departure_at: DateTime<Utc>,
    vessel_name: String,
    capacity: i32,
    /// Peserta semua Trip yang berangkat bersama di Kapal ini, termasuk Trip ini sendiri.
    passenger_count: i64,
    /// Rute Trip lain yang memakai Kapal ini pada hari WIB yang sama, tetapi Rute atau jamnya berbeda.
    conflicting_route: Option<String>,
}

/// Dipanggil setelah `save_decisions`, jadi `trips` sudah berisi Kapal, Rute, dan jadwal hasil semua
/// keputusan. Bentrok dengan Trip lain dan bentrok di dalam Kasus ini terlihat dari query yang sama.
/// Trip dengan Rute dan jam yang sama boleh berbagi Kapal selama total Pesertanya muat. Durasi Trip
/// tidak tersimpan, jadi Trip lain di hari yang sama dianggap bentrok.
/// Error di sini membatalkan transaksi, jadi tidak ada yang tersimpan.
async fn require_decisions_still_valid(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
) -> Result<(), ApprovalError> {
    let decided: Vec<DecidedTrip> = sqlx::query_as(
        "SELECT t.id AS trip_id, r.name AS route_name, t.departure_at,
                v.name AS vessel_name, v.capacity,
                (SELECT count(*)
                 FROM trips shared
                 JOIN participants p ON p.operator_id = shared.operator_id AND p.trip_id = shared.id
                 WHERE shared.operator_id = t.operator_id AND shared.vessel_id = t.vessel_id
                   AND shared.route_id = t.route_id AND shared.departure_at = t.departure_at
                   AND shared.status <> 'cancelled'
                   AND NOT EXISTS (
                       SELECT 1 FROM option_links l
                       WHERE l.operator_id = p.operator_id AND l.participant_id = p.id
                         AND l.choice IN ('refund', 'voucher'))
                ) AS passenger_count,
                (SELECT other_route.name
                 FROM trips other
                 JOIN routes other_route ON other_route.operator_id = other.operator_id
                      AND other_route.id = other.route_id
                 WHERE other.operator_id = t.operator_id AND other.vessel_id = t.vessel_id
                   AND other.id <> t.id AND other.status <> 'cancelled'
                   AND (other.route_id <> t.route_id OR other.departure_at <> t.departure_at)
                   AND (other.departure_at AT TIME ZONE 'Asia/Jakarta')::date
                       = (t.departure_at AT TIME ZONE 'Asia/Jakarta')::date
                 ORDER BY other.departure_at, other.id
                 LIMIT 1
                ) AS conflicting_route
         FROM case_trips ct
         JOIN trips t ON t.operator_id = ct.operator_id AND t.id = ct.trip_id
         JOIN vessels v ON v.operator_id = t.operator_id AND v.id = t.vessel_id
         JOIN routes r ON r.operator_id = t.operator_id AND r.id = t.route_id
         WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.active AND t.status <> 'cancelled'
         ORDER BY t.departure_at, t.id",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_all(&mut *conn)
    .await?;

    let (Some(first), Some(last)) = (decided.first(), decided.last()) else {
        return Ok(());
    };
    let inputs = trip_data::load_trigger_inputs(&mut *conn, operator_id, case_id).await?;
    let warnings = inputs.warnings.unwrap_or_default();
    let trips = trip_data::load_operator_trips(
        &mut *conn,
        operator_id,
        first.departure_at,
        last.departure_at,
    )
    .await?;

    for item in decided {
        let problem = if let Some(other) = item.conflicting_route {
            format!(
                "Kapal itu sudah dipakai Trip {other} pada hari yang sama dengan Rute atau jam berbeda"
            )
        } else if i64::from(item.capacity) < item.passenger_count {
            format!(
                "kapasitasnya {} orang, sedangkan total Peserta di keberangkatan itu {}",
                item.capacity, item.passenger_count
            )
        } else if trips
            .iter()
            .any(|t| t.id == item.trip_id && affected::is_trip_affected(t, &warnings, &inputs.notices))
        {
            "Trip itu masih terdampak menurut data Pemicu dan batas Kapal terbaru".to_string()
        } else {
            continue;
        };
        return Err(ApprovalError::DecisionOutdated(format!(
            "Trip {} ({} WIB) tidak bisa memakai Kapal {}: {problem}. Pilih opsi lain atau tolak draf ini.",
            item.route_name,
            format_wib(item.departure_at),
            item.vessel_name,
        )));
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
    // Persetujuan satu Operator berjalan bergantian, jadi dua Kasus tidak bisa merebut Kapal yang sama.
    // NO KEY supaya foreign key ke Operator dari transaksi lain, misalnya pilihan Peserta, tidak tertahan.
    // Urutan kunci Operator, Kasus, lalu Trip sama dengan pembukaan Kasus.
    sqlx::query("SELECT id FROM operators WHERE id = $1 FOR NO KEY UPDATE")
        .bind(user.operator_id)
        .execute(&mut *tx)
        .await?;
    lifecycle::lock_for_review(&mut tx, user.operator_id, case_id).await?;
    save_decisions(&mut tx, user, case_id, &input.decisions, now).await?;
    require_decisions_still_valid(&mut tx, user.operator_id, case_id).await?;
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
    link::issue_links(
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
            Self::DecisionOutdated(message) => {
                return api_error(StatusCode::CONFLICT, "decision_outdated", &message);
            }
            Self::NoAffectedTrips => (
                StatusCode::CONFLICT,
                "no_affected_trips",
                "tidak ada lagi Trip di Kasus ini yang terdampak menurut data",
            ),
            Self::LlmUnconfigured => (
                StatusCode::SERVICE_UNAVAILABLE,
                "llm_unconfigured",
                "layanan AI belum dikonfigurasi (LLM_API_KEY kosong)",
            ),
            Self::TripData(error) => return internal(error),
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

/// Owner dan Admin Ops boleh meminta agen menyusun ulang; persetujuannya tetap hanya milik Owner.
pub async fn redraft_case(
    State(state): State<AppState>,
    user: SessionUser,
    id: CaseId,
) -> Result<Json<Value>, ApprovalError> {
    let case_id = parse_id(id)?;
    // Tanpa agen, Kasus akan tertahan sebagai draf kosong.
    if state.runner.llm().is_none() {
        return Err(ApprovalError::LlmUnconfigured);
    }
    cases::redraft_manual_case(&state.pool, user.operator_id, case_id, state.clock.now()).await?;
    let reply = status_reply(&state, user, case_id, CaseStatus::Draft);
    state.runner.enqueue(user.operator_id, case_id);
    Ok(reply)
}
