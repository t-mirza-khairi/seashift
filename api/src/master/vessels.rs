use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};

use super::{ApiResult, Created, Id, Input, Saved, check, check_name, delete_row, not_found, write_error};
use crate::{AppState, internal, session::SessionUser};

#[derive(Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum VesselType {
    OpenDeck,
    Cabin,
    Speedboat,
}

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct VesselInput {
    name: String,
    vessel_type: VesselType,
    capacity: i32,
    max_wave_m: f64,
}

impl VesselInput {
    fn validate(&self) -> ApiResult<()> {
        check_name(&self.name)?;
        check(self.capacity > 0, "capacity minimal 1")?;
        check((0.0..=99.99).contains(&self.max_wave_m), "max_wave_m harus antara 0 dan 99,99")
    }
}

pub async fn list_vessels(
    State(state): State<AppState>,
    user: SessionUser,
) -> ApiResult<Json<Vec<Saved<VesselInput>>>> {
    sqlx::query_as(
        "SELECT id, name, vessel_type, capacity, max_wave_m::float8 AS max_wave_m
         FROM vessels WHERE operator_id = $1 ORDER BY name, id",
    )
    .bind(user.operator_id)
    .fetch_all(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}

pub async fn create_vessel(
    State(state): State<AppState>,
    user: SessionUser,
    Input(input): Input<VesselInput>,
) -> ApiResult<Created<Saved<VesselInput>>> {
    input.validate()?;
    let saved = sqlx::query_as(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
         VALUES ($1, trim($2), $3, $4, $5::numeric)
         RETURNING id, name, vessel_type, capacity, max_wave_m::float8 AS max_wave_m",
    )
    .bind(user.operator_id)
    .bind(input.name)
    .bind(input.vessel_type)
    .bind(input.capacity)
    .bind(input.max_wave_m)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| write_error(e, "Operator tidak ditemukan"))?;
    Ok((StatusCode::CREATED, Json(saved)))
}

pub async fn update_vessel(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
    Input(input): Input<VesselInput>,
) -> ApiResult<Json<Saved<VesselInput>>> {
    input.validate()?;
    sqlx::query_as(
        "UPDATE vessels SET name = trim($3), vessel_type = $4, capacity = $5, max_wave_m = $6::numeric
         WHERE operator_id = $1 AND id = $2
         RETURNING id, name, vessel_type, capacity, max_wave_m::float8 AS max_wave_m",
    )
    .bind(user.operator_id)
    .bind(id)
    .bind(input.name)
    .bind(input.vessel_type)
    .bind(input.capacity)
    .bind(input.max_wave_m)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| write_error(e, "Operator tidak ditemukan"))?
    .map(Json)
    .ok_or_else(not_found)
}

pub async fn delete_vessel(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
) -> ApiResult<StatusCode> {
    let sql = "DELETE FROM vessels WHERE operator_id = $1 AND id = $2";
    delete_row(&state.pool, sql, user.operator_id, id).await
}
