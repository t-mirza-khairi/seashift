//! Tindak lanjut Kasus: Outbox, Kewajiban Refund, dan Voucher.
//! Seashift hanya mencatat; pesan dan uang dikirim manusia di luar sistem (ADR 0002).

use axum::{
    Json,
    extract::{
        Path, Query, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};

use crate::{
    AppState, api_error, cash::ParticipantChoice, internal, invalid_input, session::SessionUser,
    tenant::Role,
};

type RowId = Result<Path<Uuid>, PathRejection>;

fn not_found() -> Response {
    api_error(StatusCode::NOT_FOUND, "not_found", "data tidak ditemukan")
}

fn parse_id(id: RowId) -> Result<Uuid, Response> {
    id.map(|Path(id)| id).map_err(|_| not_found())
}

/// Tautan yang membuka WhatsApp dengan teks terisi; tombol kirim tetap ditekan manusia.
fn wa_url(whatsapp: &str, body: &str) -> Result<String, Response> {
    let url =
        reqwest::Url::parse_with_params(&format!("https://wa.me/{whatsapp}"), &[("text", body)])
            .map_err(internal)?;
    // Encoder menulis spasi sebagai "+"; "+" asli sudah menjadi %2B, jadi penggantian ini aman.
    Ok(url.as_str().replace('+', "%20"))
}

#[derive(Deserialize)]
pub struct OutboxFilter {
    case_id: Option<Uuid>,
}

#[derive(Serialize)]
pub struct OutboxMessage {
    id: Uuid,
    participant_name: String,
    kind: String,
    wa_url: String,
    body: String,
    sent_at: Option<DateTime<Utc>>,
    choice: Option<ParticipantChoice>,
    chosen_at: Option<DateTime<Utc>>,
    is_default: bool,
}

#[derive(sqlx::FromRow)]
struct OutboxRow {
    id: Uuid,
    participant_name: String,
    kind: String,
    whatsapp: String,
    body: String,
    sent_at: Option<DateTime<Utc>>,
    choice: Option<ParticipantChoice>,
    chosen_at: Option<DateTime<Utc>>,
    is_default: bool,
}

pub(crate) async fn fetch_outbox_messages(
    pool: &PgPool,
    operator_id: Uuid,
    case_id: Option<Uuid>,
) -> Result<Vec<OutboxMessage>, Response> {
    let rows: Vec<OutboxRow> = sqlx::query_as(
        "SELECT m.id, p.name AS participant_name, m.kind, m.whatsapp, m.body, m.sent_at,
                l.choice, l.chosen_at, COALESCE(l.is_default, false) AS is_default
         FROM outbox_messages m
         JOIN participants p ON p.operator_id = m.operator_id AND p.id = m.participant_id
         LEFT JOIN option_links l
                ON l.operator_id = m.operator_id
               AND l.case_id = m.case_id
               AND l.participant_id = m.participant_id
         WHERE m.operator_id = $1 AND ($2::uuid IS NULL OR m.case_id = $2)
         ORDER BY m.sent_at IS NOT NULL, p.name, m.id",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_all(pool)
    .await
    .map_err(internal)?;
    rows.into_iter()
        .map(|row| {
            Ok(OutboxMessage {
                id: row.id,
                participant_name: row.participant_name,
                kind: row.kind,
                wa_url: wa_url(&row.whatsapp, &row.body)?,
                body: row.body,
                sent_at: row.sent_at,
                choice: row.choice,
                chosen_at: row.chosen_at,
                is_default: row.is_default,
            })
        })
        .collect()
}

pub async fn list_outbox(
    State(state): State<AppState>,
    user: SessionUser,
    filter: Result<Query<OutboxFilter>, QueryRejection>,
) -> Result<Json<Vec<OutboxMessage>>, Response> {
    let Query(filter) = filter.map_err(|_| invalid_input("case_id tidak valid"))?;
    fetch_outbox_messages(&state.pool, user.operator_id, filter.case_id)
        .await
        .map(Json)
}

/// Menandai dua kali tidak mengubah waktu dan pelaku yang pertama.
pub async fn mark_sent(
    State(state): State<AppState>,
    user: SessionUser,
    id: RowId,
) -> Result<Json<Value>, Response> {
    let sent_at: DateTime<Utc> = sqlx::query_scalar(
        "UPDATE outbox_messages
         SET sent_at = COALESCE(sent_at, $3), sent_by = COALESCE(sent_by, $4)
         WHERE operator_id = $1 AND id = $2
         RETURNING sent_at",
    )
    .bind(user.operator_id)
    .bind(parse_id(id)?)
    .bind(Utc::now())
    .bind(user.user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?
    .ok_or_else(not_found)?;
    Ok(Json(json!({"sent_at": sent_at})))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct RefundObligation {
    id: Uuid,
    case_id: Uuid,
    participant_name: String,
    amount: i64,
    paid_at: Option<DateTime<Utc>>,
}

pub async fn list_refunds(
    State(state): State<AppState>,
    user: SessionUser,
) -> Result<Json<Vec<RefundObligation>>, Response> {
    sqlx::query_as(
        "SELECT r.id, r.case_id, p.name AS participant_name, r.amount, r.paid_at
         FROM refund_obligations r
         JOIN participants p ON p.operator_id = r.operator_id AND p.id = r.participant_id
         WHERE r.operator_id = $1
         ORDER BY r.paid_at IS NOT NULL, p.name, r.id",
    )
    .bind(user.operator_id)
    .fetch_all(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}

/// Hanya Owner, karena menandai lunas berarti uang sudah ditransfer di luar sistem.
pub async fn mark_paid(
    State(state): State<AppState>,
    user: SessionUser,
    id: RowId,
) -> Result<Json<Value>, Response> {
    if user.role != Role::Owner {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "owner_only",
            "hanya Owner yang bisa menandai Kewajiban Refund lunas",
        ));
    }
    let paid_at: DateTime<Utc> = sqlx::query_scalar(
        "UPDATE refund_obligations
         SET paid_at = COALESCE(paid_at, $3), paid_by = COALESCE(paid_by, $4)
         WHERE operator_id = $1 AND id = $2
         RETURNING paid_at",
    )
    .bind(user.operator_id)
    .bind(parse_id(id)?)
    .bind(Utc::now())
    .bind(user.user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?
    .ok_or_else(not_found)?;
    Ok(Json(json!({"paid_at": paid_at})))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Voucher {
    code: String,
    participant_name: String,
    amount: i64,
    valid_until: NaiveDate,
}

pub async fn list_vouchers(
    State(state): State<AppState>,
    user: SessionUser,
) -> Result<Json<Vec<Voucher>>, Response> {
    sqlx::query_as(
        "SELECT v.code, p.name AS participant_name, v.amount, v.valid_until
         FROM vouchers v
         JOIN participants p ON p.operator_id = v.operator_id AND p.id = v.participant_id
         WHERE v.operator_id = $1
         ORDER BY p.name, v.id",
    )
    .bind(user.operator_id)
    .fetch_all(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}
