use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;

use super::{
    ApiResult, Created, Id, Input, MAX_RUPIAH, Saved, check, check_name, delete_row, not_found,
};
use crate::{AppState, internal, session::SessionUser, tenant::Tenant};

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct RouteInput {
    name: String,
    destination_ids: Vec<Uuid>,
    extra_cost: i64,
}

impl RouteInput {
    async fn validate(&self, state: &AppState, user: SessionUser) -> ApiResult<()> {
        check_name(&self.name)?;
        check(self.extra_cost >= 0, "extra_cost tidak boleh negatif")?;
        check(
            self.extra_cost <= MAX_RUPIAH,
            "extra_cost melewati batas maksimal",
        )?;
        check(!self.destination_ids.is_empty(), "Rute wajib memuat minimal satu Destinasi")?;
        let owned = Tenant::new(state.pool.clone(), user.operator_id)
            .owns_destinations(&self.destination_ids)
            .await
            .map_err(internal)?;
        check(owned, "ada Destinasi yang tidak ditemukan")
    }
}

pub async fn list_routes(
    State(state): State<AppState>,
    user: SessionUser,
) -> ApiResult<Json<Vec<Saved<RouteInput>>>> {
    sqlx::query_as(
        "SELECT id, name, destination_ids, extra_cost
         FROM routes WHERE operator_id = $1 ORDER BY name, id",
    )
    .bind(user.operator_id)
    .fetch_all(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}

pub async fn create_route(
    State(state): State<AppState>,
    user: SessionUser,
    Input(input): Input<RouteInput>,
) -> ApiResult<Created<Saved<RouteInput>>> {
    input.validate(&state, user).await?;
    let saved = sqlx::query_as(
        "INSERT INTO routes (operator_id, name, destination_ids, extra_cost)
         VALUES ($1, trim($2), $3, $4) RETURNING id, name, destination_ids, extra_cost",
    )
    .bind(user.operator_id)
    .bind(input.name)
    .bind(input.destination_ids)
    .bind(input.extra_cost)
    .fetch_one(&state.pool)
    .await
    .map_err(internal)?;
    Ok((StatusCode::CREATED, Json(saved)))
}

pub async fn update_route(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
    Input(input): Input<RouteInput>,
) -> ApiResult<Json<Saved<RouteInput>>> {
    input.validate(&state, user).await?;
    sqlx::query_as(
        "UPDATE routes SET name = trim($3), destination_ids = $4, extra_cost = $5
         WHERE operator_id = $1 AND id = $2 RETURNING id, name, destination_ids, extra_cost",
    )
    .bind(user.operator_id)
    .bind(id)
    .bind(input.name)
    .bind(input.destination_ids)
    .bind(input.extra_cost)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?
    .map(Json)
    .ok_or_else(not_found)
}

pub async fn delete_route(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
) -> ApiResult<StatusCode> {
    let sql = "DELETE FROM routes WHERE operator_id = $1 AND id = $2";
    delete_row(&state.pool, sql, user.operator_id, id).await
}
