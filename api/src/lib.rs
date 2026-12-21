pub mod tenant;
pub mod weather;
pub mod agent;

use axum::{Router, extract::State, http::StatusCode, routing::get};
use sqlx::PgPool;

pub fn app(pool: PgPool) -> Router {
    Router::new().route("/health", get(health)).with_state(pool)
}

async fn health(State(pool): State<PgPool>) -> StatusCode {
    match sqlx::query("SELECT 1").execute(&pool).await {
        Ok(_) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}
