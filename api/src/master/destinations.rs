use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use super::{
    ApiResult, Created, Id, Input, Saved, check_name, delete_row, in_use, not_found, write_error,
};
use crate::{AppState, internal, invalid_input, session::SessionUser};

const UNKNOWN_SEA_AREA: &str = "Perairan BMKG tidak dikenal";

async fn resolve_sea_area_code(pool: &PgPool, raw: &str) -> ApiResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(invalid_input(UNKNOWN_SEA_AREA));
    }

    if let Some(code) = sqlx::query_scalar::<_, String>(
        "SELECT code FROM sea_areas WHERE code = $1 OR name = $1 LIMIT 1",
    )
    .bind(trimmed)
    .fetch_optional(pool)
    .await
    .map_err(internal)?
    {
        return Ok(code);
    }

    let bmkg_name: Option<String> = sqlx::query_scalar(
        "SELECT sea_area_name FROM weather_warnings WHERE sea_area_name = $1 LIMIT 1",
    )
    .bind(trimmed)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    if let Some(name) = bmkg_name {
        sqlx::query("INSERT INTO sea_areas (code, name) VALUES ($1, $1) ON CONFLICT DO NOTHING")
            .bind(&name)
            .execute(pool)
            .await
            .map_err(internal)?;

        if let Some(code) = sqlx::query_scalar::<_, String>(
            "SELECT code FROM sea_areas WHERE code = $1 OR name = $1 LIMIT 1",
        )
        .bind(&name)
        .fetch_optional(pool)
        .await
        .map_err(internal)?
        {
            return Ok(code);
        }
    }

    Err(invalid_input(UNKNOWN_SEA_AREA))
}

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct DestinationInput {
    name: String,
    sea_area_code: String,
}

pub async fn list_destinations(
    State(state): State<AppState>,
    user: SessionUser,
) -> ApiResult<Json<Vec<Saved<DestinationInput>>>> {
    sqlx::query_as(
        "SELECT id, name, sea_area_code FROM destinations WHERE operator_id = $1 ORDER BY name, id",
    )
    .bind(user.operator_id)
    .fetch_all(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}

pub async fn create_destination(
    State(state): State<AppState>,
    user: SessionUser,
    Input(input): Input<DestinationInput>,
) -> ApiResult<Created<Saved<DestinationInput>>> {
    check_name(&input.name)?;
    let sea_area_code = resolve_sea_area_code(&state.pool, &input.sea_area_code).await?;
    let saved = sqlx::query_as(
        "INSERT INTO destinations (operator_id, name, sea_area_code)
         VALUES ($1, trim($2), $3) RETURNING id, name, sea_area_code",
    )
    .bind(user.operator_id)
    .bind(input.name)
    .bind(sea_area_code)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| write_error(e, UNKNOWN_SEA_AREA))?;
    Ok((StatusCode::CREATED, Json(saved)))
}

pub async fn update_destination(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
    Input(input): Input<DestinationInput>,
) -> ApiResult<Json<Saved<DestinationInput>>> {
    check_name(&input.name)?;
    let sea_area_code = resolve_sea_area_code(&state.pool, &input.sea_area_code).await?;
    sqlx::query_as(
        "UPDATE destinations SET name = trim($3), sea_area_code = $4
         WHERE operator_id = $1 AND id = $2 RETURNING id, name, sea_area_code",
    )
    .bind(user.operator_id)
    .bind(id)
    .bind(input.name)
    .bind(sea_area_code)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| write_error(e, UNKNOWN_SEA_AREA))?
    .map(Json)
    .ok_or_else(not_found)
}

pub async fn delete_destination(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
) -> ApiResult<StatusCode> {
    // shortcut: isi array destination_ids tanpa foreign key, jadi Rute yang disimpan tepat bersamaan bisa lolos; pakai tabel relasi kalau itu terjadi
    let used: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM routes WHERE operator_id = $1 AND $2 = ANY(destination_ids))",
    )
    .bind(user.operator_id)
    .bind(id)
    .fetch_one(&state.pool)
    .await
    .map_err(internal)?;
    if used {
        return Err(in_use());
    }
    let sql = "DELETE FROM destinations WHERE operator_id = $1 AND id = $2";
    delete_row(&state.pool, sql, user.operator_id, id).await
}
