pub mod affected;
pub mod agent;
pub mod approval;
pub mod auth;
pub mod cases;
pub mod cash;
pub mod clock;
pub mod deadline;
pub mod followup;
pub mod google_auth;
pub mod import;
pub mod master;
pub mod notice;
pub mod option_link;
pub mod profile;
pub mod reschedule;
pub mod seed;
pub mod session;
pub mod storage;
pub mod tenant;
pub mod triggers;
pub mod trip_data;
pub mod weather;

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
};
use object_store::ObjectStore;
use serde_json::json;
use sqlx::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub trace_hub: agent::trace::TraceHub,
    pub google_oauth: Option<google_auth::GoogleOAuthConfig>,
    pub clock: Arc<dyn clock::Clock>,
    pub runner: agent::runner::CaseRunner,
    pub notice_store: Option<Arc<dyn ObjectStore>>,
}

pub fn api_error(status: StatusCode, code: &str, message: &str) -> Response {
    (
        status,
        Json(json!({"error": {"code": code, "message": message}})),
    )
        .into_response()
}

pub(crate) fn invalid_input(message: &str) -> Response {
    api_error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_input", message)
}

pub(crate) fn internal(error: impl std::fmt::Display) -> Response {
    eprintln!("api: {error}");
    api_error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal_error",
        "terjadi kesalahan di server",
    )
}

pub fn app(pool: PgPool) -> Router {
    app_with_hub(pool, agent::trace::TraceHub::new())
}

pub fn app_with_hub(pool: PgPool, trace_hub: agent::trace::TraceHub) -> Router {
    app_with_clock(pool, trace_hub, Arc::new(clock::SystemClock))
}

pub fn app_with_clock(
    pool: PgPool,
    trace_hub: agent::trace::TraceHub,
    clock: Arc<dyn clock::Clock>,
) -> Router {
    build_app(
        pool,
        trace_hub,
        google_auth::GoogleOAuthConfig::from_env(),
        clock,
    )
}

pub fn app_with_google_oauth(
    pool: PgPool,
    google_oauth: Option<google_auth::GoogleOAuthConfig>,
) -> Router {
    build_app(
        pool,
        agent::trace::TraceHub::new(),
        google_oauth,
        Arc::new(clock::SystemClock),
    )
}

fn build_app(
    pool: PgPool,
    trace_hub: agent::trace::TraceHub,
    google_oauth: Option<google_auth::GoogleOAuthConfig>,
    clock: Arc<dyn clock::Clock>,
) -> Router {
    let runner = agent::runner::CaseRunner::with_clock(
        pool.clone(),
        None,
        trace_hub.clone(),
        clock.clone(),
    );
    build_app_with_services(pool, trace_hub, google_oauth, clock, runner, None)
}

pub fn app_with_services(
    pool: PgPool,
    trace_hub: agent::trace::TraceHub,
    google_oauth: Option<google_auth::GoogleOAuthConfig>,
    runner: agent::runner::CaseRunner,
    notice_store: Option<Arc<dyn ObjectStore>>,
) -> Router {
    build_app_with_services(
        pool,
        trace_hub,
        google_oauth,
        Arc::new(clock::SystemClock),
        runner,
        notice_store,
    )
}

fn build_app_with_services(
    pool: PgPool,
    trace_hub: agent::trace::TraceHub,
    google_oauth: Option<google_auth::GoogleOAuthConfig>,
    clock: Arc<dyn clock::Clock>,
    runner: agent::runner::CaseRunner,
    notice_store: Option<Arc<dyn ObjectStore>>,
) -> Router {
    let state = AppState {
        pool: pool.clone(),
        trace_hub,
        google_oauth,
        clock,
        runner,
        notice_store,
    };
    Router::new()
        .route("/health", get(health))
        .route("/api/auth/register", post(auth::register))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/join", post(auth::join))
        .route("/api/auth/demo-login", post(auth::demo_login))
        .route("/api/auth/demo-switch", post(auth::demo_switch))
        .route("/api/auth/google", get(google_auth::start))
        .route("/api/auth/google/callback", get(google_auth::callback))
        .route("/api/invitations", post(auth::invite))
        .route("/api/me", get(auth::me).patch(profile::update_display_name))
        .route("/api/me/email", put(profile::update_email))
        .route("/api/me/password", put(profile::update_password))
        .route("/api/operator", patch(profile::update_operator_name))
        .route("/api/operator/users", get(profile::list_operator_users))
        .route(
            "/api/vessels",
            get(master::list_vessels).post(master::create_vessel),
        )
        .route(
            "/api/vessels/{id}",
            put(master::update_vessel).delete(master::delete_vessel),
        )
        .route(
            "/api/destinations",
            get(master::list_destinations).post(master::create_destination),
        )
        .route(
            "/api/destinations/{id}",
            put(master::update_destination).delete(master::delete_destination),
        )
        .route(
            "/api/routes",
            get(master::list_routes).post(master::create_route),
        )
        .route(
            "/api/routes/{id}",
            put(master::update_route).delete(master::delete_route),
        )
        .route(
            "/api/trips",
            get(master::list_trips).post(master::create_trip),
        )
        .route(
            "/api/trips/{id}",
            put(master::update_trip).delete(master::delete_trip),
        )
        .route(
            "/api/trips/{id}/participants",
            get(master::list_participants).post(master::create_participant),
        )
        .route(
            "/api/participants/{id}",
            put(master::update_participant).delete(master::delete_participant),
        )
        .route("/api/import/csv", post(import::import_csv))
        .route(
            "/api/cancellation-policy",
            get(master::get_policy).put(master::update_policy),
        )
        .route("/api/weather/latest", get(weather::latest_weather))
        .route("/api/sea-areas", get(weather::list_sea_areas))
        .route("/api/storm-simulations", post(triggers::simulate_storm))
        .route(
            "/api/sailing-notices",
            post(notice::upload_sailing_notice)
                .layer(DefaultBodyLimit::max(notice::MAX_NOTICE_BYTES + 1024 * 1024)),
        )
        .route(
            "/api/sailing-notices/{id}/confirm",
            post(triggers::confirm_sailing_notice),
        )
        .route("/api/cases", get(cases::list_cases))
        .route("/api/cases/{id}", get(cases::get_case))
        .route("/api/cases/{id}/submit", post(approval::submit_case))
        .route("/api/cases/{id}/approve", post(approval::approve_case))
        .route("/api/cases/{id}/reject", post(approval::reject_case))
        .route("/api/outbox", get(followup::list_outbox))
        .route("/api/outbox/{id}/sent", post(followup::mark_sent))
        .route("/api/refund-obligations", get(followup::list_refunds))
        .route(
            "/api/refund-obligations/{id}/paid",
            post(followup::mark_paid),
        )
        .route("/api/vouchers", get(followup::list_vouchers))
        .route("/api/opsi/{token}", get(option_link::show_link))
        .route(
            "/api/opsi/{token}/choice",
            put(option_link::choose_option),
        )
        .route("/api/cases/{id}/events", get(agent::trace::case_events))
        .with_state(state)
        .layer(session::layer(pool))
}

async fn health(State(state): State<AppState>) -> StatusCode {
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}
