use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};

use super::{ApiResult, Input, check};
use crate::{AppState, api_error, internal, session::SessionUser, tenant::Role};

/// Batas atas nilai Voucher (300%) agar insentif tetap wajar dan tidak memicu overflow di `cash.rs`.
pub const MAX_VOUCHER_VALUE_PCT: i32 = 300;
/// Batas atas masa berlaku Voucher (10 tahun) agar penjumlahan tanggal tidak keluar jangkauan.
pub const MAX_VOUCHER_VALID_DAYS: i32 = 3650;

#[derive(Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum CancelDefaultChoice {
    Voucher,
    Refund,
}

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct CancellationPolicy {
    weather_refund_pct: i32,
    voucher_value_pct: i32,
    voucher_valid_days: i32,
    cancel_default_choice: CancelDefaultChoice,
}

pub async fn get_policy(
    State(state): State<AppState>,
    user: SessionUser,
) -> ApiResult<Json<CancellationPolicy>> {
    sqlx::query_as(
        "SELECT weather_refund_pct, voucher_value_pct, voucher_valid_days, cancel_default_choice
         FROM cancellation_policies WHERE operator_id = $1",
    )
    .bind(user.operator_id)
    .fetch_one(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}

pub async fn update_policy(
    State(state): State<AppState>,
    user: SessionUser,
    Input(input): Input<CancellationPolicy>,
) -> ApiResult<Json<CancellationPolicy>> {
    if user.role != Role::Owner {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "owner_only",
            "hanya Owner yang bisa mengubah Kebijakan Pembatalan",
        ));
    }
    let refund_ok = (0..=100).contains(&input.weather_refund_pct);
    check(refund_ok, "weather_refund_pct harus antara 0 dan 100")?;
    let voucher_pct_ok = (0..=MAX_VOUCHER_VALUE_PCT).contains(&input.voucher_value_pct);
    check(voucher_pct_ok, "voucher_value_pct harus antara 0 dan 300")?;
    let valid_days_ok = (1..=MAX_VOUCHER_VALID_DAYS).contains(&input.voucher_valid_days);
    check(valid_days_ok, "voucher_valid_days harus antara 1 dan 3650")?;
    sqlx::query_as(
        "UPDATE cancellation_policies SET weather_refund_pct = $2, voucher_value_pct = $3,
             voucher_valid_days = $4, cancel_default_choice = $5
         WHERE operator_id = $1
         RETURNING weather_refund_pct, voucher_value_pct, voucher_valid_days, cancel_default_choice",
    )
    .bind(user.operator_id)
    .bind(input.weather_refund_pct)
    .bind(input.voucher_value_pct)
    .bind(input.voucher_valid_days)
    .bind(input.cancel_default_choice)
    .fetch_one(&state.pool)
    .await
    .map(Json)
    .map_err(internal)
}
