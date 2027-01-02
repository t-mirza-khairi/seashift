//! Tautan Opsi: token per Peserta per Kasus, nominal terkunci, dan Pilihan Peserta.

use axum::{
    Json,
    extract::{Path, State, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, types::Uuid};

use crate::{
    AppState, api_error,
    auth::token_hash,
    cases::CaseStatus,
    cash::{self, CancellationPolicy, CashError, ParticipantChoice, TripOptionKind},
    internal, invalid_input,
    reschedule::{format_wib, wib_date},
};

const DEFAULT_TEMPLATE: &str =
    "Halo {nama}, jadwal Trip Anda berubah karena kondisi cuaca atau pelayaran.";

#[derive(Debug)]
pub enum OptionLinkError {
    NotFound,
    DeadlinePassed,
    LinkSuperseded,
    ChoiceNotAllowed,
    RefundPaid,
    /// Data tersimpan yang seharusnya tidak mungkin; dilaporkan sebagai error server.
    InvalidData(&'static str),
    Cash(CashError),
    Db(sqlx::Error),
}

impl From<sqlx::Error> for OptionLinkError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(error)
    }
}

impl From<CashError> for OptionLinkError {
    fn from(error: CashError) -> Self {
        Self::Cash(error)
    }
}

/// UUID v4 berisi 122 bit acak dari OS, jadi token tidak bisa ditebak.
fn new_token() -> String {
    Uuid::new_v4().simple().to_string()
}

fn first_name(name: &str) -> &str {
    name.split_whitespace().next().unwrap_or(name)
}

fn build_message(template: &str, name: &str, token: &str, deadline: DateTime<Utc>) -> String {
    let app_url = std::env::var("APP_URL").unwrap_or_else(|_| "http://localhost:5173".into());
    let deadline = format_wib(deadline);
    format!(
        "{}\n\nSampaikan pilihan Anda sebelum {deadline} WIB:\n{}/opsi/{token}",
        template.replace("{nama}", first_name(name)),
        app_url.trim_end_matches('/'),
    )
}

async fn load_policy(
    conn: &mut PgConnection,
    operator_id: Uuid,
) -> Result<(CancellationPolicy, i32), OptionLinkError> {
    let (refund_pct, voucher_pct, valid_days, cancel_default_choice): (
        i32,
        i32,
        i32,
        ParticipantChoice,
    ) = sqlx::query_as(
        "SELECT weather_refund_pct, voucher_value_pct, voucher_valid_days, cancel_default_choice
         FROM cancellation_policies WHERE operator_id = $1",
    )
    .bind(operator_id)
    .fetch_one(conn)
    .await?;
    let pct = |value: i32| {
        u32::try_from(value)
            .map_err(|_| OptionLinkError::InvalidData("persentase kebijakan negatif"))
    };
    let policy = CancellationPolicy {
        weather_refund_pct: pct(refund_pct)?,
        voucher_value_pct: pct(voucher_pct)?,
        cancel_default_choice,
    };
    Ok((policy, valid_days))
}

fn option_kind(
    kind: &str,
    new_departure_at: Option<DateTime<Utc>>,
) -> Result<TripOptionKind, OptionLinkError> {
    match (kind, new_departure_at) {
        ("postpone", Some(at)) => Ok(TripOptionKind::Postpone {
            new_date: wib_date(at),
        }),
        ("swap_vessel", _) => Ok(TripOptionKind::SwapVessel),
        // Biaya Rute tidak memengaruhi pilihan maupun nominal Peserta.
        ("reroute", _) => Ok(TripOptionKind::Reroute { extra_cost: 0 }),
        ("cancel", _) => Ok(TripOptionKind::Cancel),
        _ => Err(OptionLinkError::InvalidData("jenis Opsi Trip tidak valid")),
    }
}

#[derive(sqlx::FromRow)]
struct Recipient {
    id: Uuid,
    name: String,
    whatsapp: String,
    amount_paid: i64,
    return_date: Option<NaiveDate>,
    kind: String,
    new_departure_at: Option<DateTime<Utc>>,
}

/// Dipanggil di dalam transaksi approval, jadi Kasus tidak pernah disetujui tanpa tautan.
/// `case_participants` melewati Peserta yang sudah refund atau mengambil Voucher di Kasus lain.
pub async fn issue_links(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
    deadline: DateTime<Utc>,
    template: Option<&str>,
) -> Result<(), OptionLinkError> {
    let (policy, valid_days) = load_policy(conn, operator_id).await?;
    let valid_until = wib_date(deadline)
        .checked_add_signed(TimeDelta::days(i64::from(valid_days)))
        .ok_or(OptionLinkError::InvalidData(
            "masa berlaku Voucher di luar jangkauan",
        ))?;
    let recipients: Vec<Recipient> = sqlx::query_as(
        "SELECT cp.participant_id AS id, cp.name, cp.whatsapp, cp.amount_paid, cp.return_date,
                o.kind, o.new_departure_at
         FROM case_participants cp
         JOIN case_trips ct ON ct.operator_id = cp.operator_id AND ct.case_id = cp.case_id
              AND ct.trip_id = cp.trip_id
         JOIN trip_options o ON o.operator_id = ct.operator_id AND o.id = ct.decision_option_id
         WHERE cp.operator_id = $1 AND cp.case_id = $2",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_all(&mut *conn)
    .await?;

    for person in recipients {
        let kind = option_kind(&person.kind, person.new_departure_at)?;
        let token = new_token();
        sqlx::query(
            "INSERT INTO option_links (token_hash, operator_id, case_id, participant_id, allowed_choices,
                 refund_amount, voucher_amount, voucher_valid_until, default_choice, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        )
        .bind(token_hash(&token))
        .bind(operator_id)
        .bind(case_id)
        .bind(person.id)
        .bind(cash::allowed_choices(kind, person.return_date))
        .bind(cash::refund_amount(person.amount_paid, &policy)?)
        .bind(cash::voucher_value(person.amount_paid, &policy)?)
        .bind(valid_until)
        .bind(cash::default_choice(kind, person.return_date, &policy))
        .bind(deadline)
        .execute(&mut *conn)
        .await?;
        sqlx::query(
            "INSERT INTO outbox_messages (operator_id, case_id, participant_id, kind, whatsapp, body)
             VALUES ($1, $2, $3, 'initial', $4, $5)",
        )
        .bind(operator_id)
        .bind(case_id)
        .bind(person.id)
        .bind(&person.whatsapp)
        .bind(build_message(template.unwrap_or(DEFAULT_TEMPLATE), &person.name, &token, deadline))
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

#[derive(sqlx::FromRow)]
struct LinkRow {
    name: String,
    kind: String,
    new_departure_at: Option<DateTime<Utc>>,
    allowed_choices: Vec<ParticipantChoice>,
    refund_amount: i64,
    voucher_amount: i64,
    expires_at: DateTime<Utc>,
    choice: Option<ParticipantChoice>,
    is_default: bool,
    trip_active: bool,
    case_status: CaseStatus,
}

pub async fn view(pool: &PgPool, token: &str) -> Result<Value, OptionLinkError> {
    let row: LinkRow = sqlx::query_as(
        "SELECT p.name, o.kind, o.new_departure_at, l.allowed_choices, l.refund_amount,
                l.voucher_amount, l.expires_at, l.choice, l.is_default,
                ct.active AS trip_active, c.status AS case_status
         FROM option_links l
         JOIN cases c ON c.operator_id = l.operator_id AND c.id = l.case_id
         JOIN participants p ON p.operator_id = l.operator_id AND p.id = l.participant_id
         JOIN case_trips ct ON ct.operator_id = l.operator_id AND ct.case_id = l.case_id AND ct.trip_id = p.trip_id
         JOIN trip_options o ON o.operator_id = ct.operator_id AND o.id = ct.decision_option_id
         WHERE l.token_hash = $1",
    )
    .bind(token_hash(token))
    .fetch_optional(pool)
    .await?
    .ok_or(OptionLinkError::NotFound)?;
    // Kasus `done` tetap boleh dilihat agar Peserta bisa membaca hasil akhir/Pilihan Bawaan,
    // tetapi tautan dari Trip yang sudah pindah Kasus (`active = false`) langsung 410 Gone.
    if !row.trip_active
        || !matches!(
            row.case_status,
            CaseStatus::AwaitingResponses | CaseStatus::Done
        )
    {
        return Err(OptionLinkError::LinkSuperseded);
    }
    Ok(json!({
        "first_name": first_name(&row.name),
        "decision": {"kind": row.kind, "new_departure_at": row.new_departure_at},
        "allowed_choices": row.allowed_choices,
        "refund_amount": row.refund_amount,
        "voucher_amount": row.voucher_amount,
        "deadline": row.expires_at,
        "current_choice": row.choice,
        "is_default": row.is_default,
    }))
}

#[derive(sqlx::FromRow)]
struct LockedLink {
    operator_id: Uuid,
    case_id: Uuid,
    participant_id: Uuid,
    allowed_choices: Vec<ParticipantChoice>,
    refund_amount: i64,
    voucher_amount: i64,
    voucher_valid_until: NaiveDate,
    expires_at: DateTime<Utc>,
    default_choice: ParticipantChoice,
    is_default: bool,
}

/// Baris Kasus, `case_trips`, dan tautan dikunci berurutan agar klik bersamaan dan perpindahan Kasus tidak balapan.
pub async fn choose(
    pool: &PgPool,
    token: &str,
    choice: ParticipantChoice,
    now: DateTime<Utc>,
) -> Result<(), OptionLinkError> {
    let hash = token_hash(token);
    let mut tx = pool.begin().await?;
    let (operator_id, case_id, trip_id): (Uuid, Uuid, Uuid) = sqlx::query_as(
        "SELECT l.operator_id, l.case_id, p.trip_id
         FROM option_links l
         JOIN participants p ON p.operator_id = l.operator_id AND p.id = l.participant_id
         WHERE l.token_hash = $1",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(OptionLinkError::NotFound)?;
    // Urutan kunci `cases` -> `case_trips` -> `option_links` selaras dengan `open_case` dan `close_case`.
    let (case_status, trip_active): (CaseStatus, bool) = sqlx::query_as(
        "SELECT c.status, ct.active
         FROM cases c
         JOIN case_trips ct ON ct.operator_id = c.operator_id AND ct.case_id = c.id
         WHERE c.operator_id = $1 AND c.id = $2 AND ct.trip_id = $3
         FOR SHARE OF c, ct",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(trip_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(OptionLinkError::NotFound)?;
    if !trip_active {
        return Err(OptionLinkError::LinkSuperseded);
    }
    if case_status != CaseStatus::AwaitingResponses {
        return Err(OptionLinkError::DeadlinePassed);
    }
    let link: LockedLink = sqlx::query_as(
        "SELECT operator_id, case_id, participant_id, allowed_choices, refund_amount,
                voucher_amount, voucher_valid_until, expires_at, default_choice, is_default
         FROM option_links WHERE token_hash = $1 FOR UPDATE",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(OptionLinkError::NotFound)?;
    // is_default menahan permintaan yang datang tepat sebelum tenggat tetapi baru mendapat kunci sesudahnya.
    if link.is_default || link.expires_at <= now {
        return Err(OptionLinkError::DeadlinePassed);
    }
    if !link.allowed_choices.contains(&choice) {
        return Err(OptionLinkError::ChoiceNotAllowed);
    }
    clear_records(&mut tx, &link).await?;
    sqlx::query("UPDATE option_links SET choice = $2, chosen_at = $3 WHERE token_hash = $1")
        .bind(&hash)
        .bind(choice)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    record_choice(&mut tx, &link, choice).await?;
    tx.commit().await?;
    Ok(())
}

/// Dipanggil di dalam transaksi penutupan Kasus. Trip yang sudah pindah ke Kasus baru dilewati.
pub(crate) async fn apply_defaults(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), OptionLinkError> {
    let unanswered: Vec<LockedLink> = sqlx::query_as(
        "SELECT l.operator_id, l.case_id, l.participant_id, l.allowed_choices, l.refund_amount,
                l.voucher_amount, l.voucher_valid_until, l.expires_at, l.default_choice, l.is_default
         FROM option_links l
         JOIN participants p ON p.operator_id = l.operator_id AND p.id = l.participant_id
         JOIN case_trips ct ON ct.operator_id = l.operator_id AND ct.case_id = l.case_id
              AND ct.trip_id = p.trip_id AND ct.active
         WHERE l.operator_id = $1 AND l.case_id = $2 AND l.choice IS NULL
         FOR UPDATE OF l",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_all(&mut *conn)
    .await?;

    for link in unanswered {
        sqlx::query(
            "UPDATE option_links SET choice = default_choice, is_default = true, chosen_at = $4
             WHERE operator_id = $1 AND case_id = $2 AND participant_id = $3",
        )
        .bind(operator_id)
        .bind(case_id)
        .bind(link.participant_id)
        .bind(now)
        .execute(&mut *conn)
        .await?;
        record_choice(conn, &link, link.default_choice).await?;
    }
    Ok(())
}

/// Hapus dulu, baru cek sisa: baris yang masih ada berarti sudah ditandai lunas.
async fn clear_records(conn: &mut PgConnection, link: &LockedLink) -> Result<(), OptionLinkError> {
    for sql in [
        "DELETE FROM refund_obligations
         WHERE operator_id = $1 AND case_id = $2 AND participant_id = $3 AND paid_at IS NULL",
        "DELETE FROM vouchers WHERE operator_id = $1 AND case_id = $2 AND participant_id = $3",
    ] {
        sqlx::query(sql)
            .bind(link.operator_id)
            .bind(link.case_id)
            .bind(link.participant_id)
            .execute(&mut *conn)
            .await?;
    }
    let paid: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM refund_obligations
         WHERE operator_id = $1 AND case_id = $2 AND participant_id = $3)",
    )
    .bind(link.operator_id)
    .bind(link.case_id)
    .bind(link.participant_id)
    .fetch_one(conn)
    .await?;
    if paid {
        Err(OptionLinkError::RefundPaid)
    } else {
        Ok(())
    }
}

async fn record_choice(
    conn: &mut PgConnection,
    link: &LockedLink,
    choice: ParticipantChoice,
) -> Result<(), OptionLinkError> {
    let query = match choice {
        ParticipantChoice::Join => return Ok(()),
        ParticipantChoice::Refund => sqlx::query(
            "INSERT INTO refund_obligations (operator_id, case_id, participant_id, amount)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(link.operator_id)
        .bind(link.case_id)
        .bind(link.participant_id)
        .bind(link.refund_amount),
        ParticipantChoice::Voucher => sqlx::query(
            "INSERT INTO vouchers (operator_id, case_id, participant_id, amount, code, valid_until)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(link.operator_id)
        .bind(link.case_id)
        .bind(link.participant_id)
        .bind(link.voucher_amount)
        .bind(format!("SS-{}", new_token()[..10].to_uppercase()))
        .bind(link.voucher_valid_until),
    };
    query.execute(conn).await?;
    Ok(())
}

impl IntoResponse for OptionLinkError {
    fn into_response(self) -> Response {
        match self {
            Self::NotFound => {
                api_error(StatusCode::NOT_FOUND, "not_found", "tautan tidak ditemukan")
            }
            Self::DeadlinePassed => api_error(
                StatusCode::GONE,
                "deadline_passed",
                "Tenggat Jawaban sudah lewat",
            ),
            Self::LinkSuperseded => api_error(
                StatusCode::GONE,
                "link_superseded",
                "Tautan Opsi sudah tidak berlaku karena Trip dipindahkan ke Kasus baru",
            ),
            Self::ChoiceNotAllowed => api_error(
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_choice",
                "pilihan ini tidak tersedia",
            ),
            Self::RefundPaid => api_error(
                StatusCode::CONFLICT,
                "refund_paid",
                "refund sudah ditransfer, pilihan tidak bisa diganti",
            ),
            Self::InvalidData(message) => internal(message),
            Self::Cash(error) => internal(format!("{error:?}")),
            Self::Db(error) => internal(error),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceInput {
    choice: ParticipantChoice,
}

pub async fn show_link(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<Value>, OptionLinkError> {
    Ok(Json(view(&state.pool, &token).await?))
}

pub async fn choose_option(
    State(state): State<AppState>,
    Path(token): Path<String>,
    body: Result<Json<ChoiceInput>, JsonRejection>,
) -> Result<Json<Value>, Response> {
    let Json(input) = body.map_err(|_| invalid_input("isi request tidak valid"))?;
    choose(&state.pool, &token, input.choice, state.clock.now())
        .await
        .map_err(IntoResponse::into_response)?;
    Ok(Json(json!({"choice": input.choice})))
}
