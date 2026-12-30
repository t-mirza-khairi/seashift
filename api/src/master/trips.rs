use axum::{Json, extract::State, http::StatusCode};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, types::Uuid};

use super::{ApiResult, Created, Id, Input, check, check_name, delete_row, not_found, write_error};
use crate::{AppState, api_error, cases, internal, session::SessionUser};

const UNKNOWN_ROUTE_OR_VESSEL: &str = "Rute atau Kapal tidak ditemukan";

const SELECT_TRIP: &str = "
    SELECT id, route_id, vessel_id, departure_at, status,
        (SELECT coalesce(
            json_agg(json_build_object('name', name, 'amount', amount, 'refundable', refundable)
                ORDER BY name, id), '[]')
         FROM vendor_costs
         WHERE vendor_costs.operator_id = trips.operator_id AND trip_id = trips.id) AS vendor_costs
    FROM trips WHERE operator_id = $1";

#[derive(Serialize, Deserialize)]
pub struct VendorCost {
    name: String,
    amount: i64,
    refundable: bool,
}

#[derive(Deserialize)]
pub struct TripInput {
    route_id: Uuid,
    vessel_id: Uuid,
    departure_at: DateTime<Utc>,
    /// Saat PUT, `None` berarti Biaya Vendor yang tersimpan tidak diubah.
    vendor_costs: Option<Vec<VendorCost>>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Trip {
    id: Uuid,
    route_id: Uuid,
    vessel_id: Uuid,
    departure_at: DateTime<Utc>,
    status: String,
    #[sqlx(json)]
    vendor_costs: Vec<VendorCost>,
}

impl TripInput {
    fn validate(&self) -> ApiResult<()> {
        for cost in self.vendor_costs.iter().flatten() {
            check_name(&cost.name)?;
            check(cost.amount >= 0, "amount Biaya Vendor tidak boleh negatif")?;
        }
        Ok(())
    }
}

async fn insert_vendor_costs(
    conn: &mut PgConnection,
    operator_id: Uuid,
    trip_id: Uuid,
    costs: Vec<VendorCost>,
) -> ApiResult<()> {
    for cost in costs {
        sqlx::query(
            "INSERT INTO vendor_costs (operator_id, trip_id, name, amount, refundable)
             VALUES ($1, $2, trim($3), $4, $5)",
        )
        .bind(operator_id)
        .bind(trip_id)
        .bind(cost.name)
        .bind(cost.amount)
        .bind(cost.refundable)
        .execute(&mut *conn)
        .await
        .map_err(internal)?;
    }
    Ok(())
}

async fn load_trip(conn: &mut PgConnection, operator_id: Uuid, id: Uuid) -> ApiResult<Json<Trip>> {
    sqlx::query_as(&format!("{SELECT_TRIP} AND id = $2"))
        .bind(operator_id)
        .bind(id)
        .fetch_one(conn)
        .await
        .map(Json)
        .map_err(internal)
}

pub async fn list_trips(
    State(state): State<AppState>,
    user: SessionUser,
) -> ApiResult<Json<Vec<Trip>>> {
    sqlx::query_as(&format!("{SELECT_TRIP} ORDER BY departure_at, id"))
        .bind(user.operator_id)
        .fetch_all(&state.pool)
        .await
        .map(Json)
        .map_err(internal)
}

pub(crate) async fn insert_trip(
    conn: &mut PgConnection,
    operator_id: Uuid,
    route_id: Uuid,
    vessel_id: Uuid,
    departure_at: DateTime<Utc>,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(operator_id)
    .bind(route_id)
    .bind(vessel_id)
    .bind(departure_at)
    .fetch_one(conn)
    .await
}

pub async fn create_trip(
    State(state): State<AppState>,
    user: SessionUser,
    Input(input): Input<TripInput>,
) -> ApiResult<Created<Trip>> {
    input.validate()?;
    let mut tx = state.pool.begin().await.map_err(internal)?;
    let id: Uuid = insert_trip(
        &mut tx,
        user.operator_id,
        input.route_id,
        input.vessel_id,
        input.departure_at,
    )
    .await
    .map_err(|e| write_error(e, UNKNOWN_ROUTE_OR_VESSEL))?;
    let costs = input.vendor_costs.unwrap_or_default();
    insert_vendor_costs(&mut tx, user.operator_id, id, costs).await?;
    let trip = load_trip(&mut tx, user.operator_id, id).await?;
    tx.commit().await.map_err(internal)?;
    Ok((StatusCode::CREATED, trip))
}

async fn reject_if_in_case(
    conn: &mut PgConnection,
    operator_id: Uuid,
    trip_id: Uuid,
) -> ApiResult<()> {
    if cases::trip_is_locked(conn, operator_id, trip_id)
        .await
        .map_err(internal)?
    {
        return Err(api_error(
            StatusCode::CONFLICT,
            "trip_in_case",
            "Trip sedang ditangani Kasus, jadi belum bisa diubah",
        ));
    }
    Ok(())
}

pub async fn update_trip(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
    Input(input): Input<TripInput>,
) -> ApiResult<Json<Trip>> {
    input.validate()?;
    let mut tx = state.pool.begin().await.map_err(internal)?;
    reject_if_in_case(&mut tx, user.operator_id, id).await?;
    let updated = sqlx::query(
        "UPDATE trips SET route_id = $3, vessel_id = $4, departure_at = $5
         WHERE operator_id = $1 AND id = $2",
    )
    .bind(user.operator_id)
    .bind(id)
    .bind(input.route_id)
    .bind(input.vessel_id)
    .bind(input.departure_at)
    .execute(&mut *tx)
    .await
    .map_err(|e| write_error(e, UNKNOWN_ROUTE_OR_VESSEL))?;
    if updated.rows_affected() == 0 {
        return Err(not_found());
    }
    if let Some(costs) = input.vendor_costs {
        sqlx::query("DELETE FROM vendor_costs WHERE operator_id = $1 AND trip_id = $2")
            .bind(user.operator_id)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
        insert_vendor_costs(&mut tx, user.operator_id, id, costs).await?;
    }
    let trip = load_trip(&mut tx, user.operator_id, id).await?;
    tx.commit().await.map_err(internal)?;
    Ok(trip)
}

pub async fn delete_trip(
    State(state): State<AppState>,
    user: SessionUser,
    Id(id): Id,
) -> ApiResult<StatusCode> {
    let sql = "DELETE FROM trips WHERE operator_id = $1 AND id = $2";
    delete_row(&state.pool, sql, user.operator_id, id).await
}
