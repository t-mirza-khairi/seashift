use axum::{Json, extract::State, http::StatusCode};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, types::Uuid};

use super::{
    ApiResult, BAD_NAME, Created, Id, Input, Saved, delete_row, name_ok, not_found, sql_state,
    write_error,
};
use crate::{AppState, internal, invalid_input, session::SessionUser};

const UNKNOWN_TRIP: &str = "Trip tidak ditemukan";

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct ParticipantInput {
    pub(crate) name: String,
    pub(crate) whatsapp: String,
    pub(crate) amount_paid: i64,
    pub(crate) return_date: Option<NaiveDate>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Participant {
    trip_id: Uuid,
    #[serde(flatten)]
    #[sqlx(flatten)]
    saved: Saved<ParticipantInput>,
}

impl ParticipantInput {
    /// Alasan dikembalikan sebagai teks karena impor CSV melaporkannya per baris.
    pub(crate) fn validate(&self) -> Result<(), &'static str> {
        let whatsapp_ok = self.whatsapp.strip_prefix("62").is_some_and(|rest| {
            (8..=13).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_digit())
        });
        if !name_ok(&self.name) {
            Err(BAD_NAME)
        } else if !whatsapp_ok {
            Err("nomor WA harus diawali 62 lalu 8 sampai 13 angka")
        } else if self.amount_paid < 0 {
            Err("amount_paid tidak boleh negatif")
        } else {
            Ok(())
        }
    }
}

pub async fn list_participants(
    State(state): State<AppState>,
    user: SessionUser,
    Id(trip_id): Id,
) -> ApiResult<Json<Vec<Participant>>> {
    let trip_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM trips WHERE operator_id = $1 AND id = $2)",
    )
    .bind(user.operator_id)
    .bind(trip_id)
    .fetch_one(&state.pool)
    .await
    .map_err(internal)?;
    if !trip_exists {
        return Err(not_found());
    }
    sqlx::query_as(
        "SELECT id, trip_id, name, whatsapp, amount_paid, return_date
         FROM participants WHERE operator_id = $1 AND trip_id = $2 ORDER BY name, id",
    )
    .bind(user.operator_id)
    .bind(trip_id)
    .fetch_all(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}

pub(crate) async fn insert_participant(
    conn: &mut PgConnection,
    operator_id: Uuid,
    trip_id: Uuid,
    input: ParticipantInput,
) -> Result<Participant, sqlx::Error> {
    sqlx::query_as(
        "INSERT INTO participants (operator_id, trip_id, name, whatsapp, amount_paid, return_date)
         VALUES ($1, $2, trim($3), $4, $5, $6)
         RETURNING id, trip_id, name, whatsapp, amount_paid, return_date",
    )
    .bind(operator_id)
    .bind(trip_id)
    .bind(input.name)
    .bind(input.whatsapp)
    .bind(input.amount_paid)
    .bind(input.return_date)
    .fetch_one(conn)
    .await
}

pub async fn create_participant(
    State(state): State<AppState>,
    user: SessionUser,
    Id(trip_id): Id,
    Input(input): Input<ParticipantInput>,
) -> ApiResult<Created<Participant>> {
    input.validate().map_err(invalid_input)?;
    let mut conn = state.pool.acquire().await.map_err(internal)?;
    let saved = insert_participant(&mut conn, user.operator_id, trip_id, input)
        .await
        // Foreign key (operator_id, trip_id) gagal: Trip di path tidak ada di Operator ini.
        .map_err(|e| match sql_state(&e).as_str() {
            "23503" => not_found(),
            _ => write_error(e, UNKNOWN_TRIP),
        })?;
    Ok((StatusCode::CREATED, Json(saved)))
}

pub async fn update_participant(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
    Input(input): Input<ParticipantInput>,
) -> ApiResult<Json<Participant>> {
    input.validate().map_err(invalid_input)?;
    sqlx::query_as(
        "UPDATE participants SET name = trim($3), whatsapp = $4, amount_paid = $5, return_date = $6
         WHERE operator_id = $1 AND id = $2
         RETURNING id, trip_id, name, whatsapp, amount_paid, return_date",
    )
    .bind(user.operator_id)
    .bind(id)
    .bind(input.name)
    .bind(input.whatsapp)
    .bind(input.amount_paid)
    .bind(input.return_date)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| write_error(e, UNKNOWN_TRIP))?
    .map(Json)
    .ok_or_else(not_found)
}

pub async fn delete_participant(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
) -> ApiResult<StatusCode> {
    let sql = "DELETE FROM participants WHERE operator_id = $1 AND id = $2";
    delete_row(&state.pool, sql, user.operator_id, id).await
}
