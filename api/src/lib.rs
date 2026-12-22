pub mod affected;
pub mod agent;
pub mod auth;
pub mod session;
pub mod storage;
pub mod tenant;
pub mod trace;
pub mod weather;
pub mod notice;

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::json;
use sqlx::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub trace_hub: trace::TraceHub,
}

pub fn api_error(status: StatusCode, code: &str, message: &str) -> Response {
    (
        status,
        Json(json!({"error": {"code": code, "message": message}})),
    )
        .into_response()
}

pub fn app(pool: PgPool) -> Router {
    app_with_hub(pool, trace::TraceHub::new())
}

pub fn app_with_hub(pool: PgPool, trace_hub: trace::TraceHub) -> Router {
    let state = AppState {
        pool: pool.clone(),
        trace_hub,
    };
    Router::new()
        .route("/health", get(health))
        .route("/api/auth/register", post(auth::register))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/join", post(auth::join))
        .route("/api/invitations", post(auth::invite))
        .route("/api/me", get(auth::me))
        .route("/api/cases/{id}/events", get(trace::case_events))
        .with_state(state)
        .layer(session::layer(pool))
}

async fn health(State(state): State<AppState>) -> StatusCode {
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}
