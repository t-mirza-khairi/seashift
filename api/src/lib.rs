pub mod affected;
pub mod agent;
pub mod approval;
pub mod auth;
pub mod cases;
pub mod cash;
pub mod clock;
pub mod import;
pub mod master;
pub mod notice;
pub mod options;
pub mod profile;
pub mod reschedule;
pub mod seed;
pub mod session;
pub mod storage;
pub mod tenant;
pub mod triggers;
pub mod trip_data;
pub mod weather;

use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::{ConnectInfo, DefaultBodyLimit, MatchedPath, Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
};
use chrono::{DateTime, Utc};
use object_store::ObjectStore;
use serde_json::{Value, json};
use sqlx::PgPool;

pub const AUTH_RATE_LIMIT: usize = 20;
const AUTH_RATE_WINDOW: Duration = Duration::from_secs(60);
const MAX_TRACKED_IPS: usize = 10_000;

const ROUTE_AUTH_LOGIN: &str = "/api/auth/login";
const ROUTE_AUTH_GOOGLE_CALLBACK: &str = "/api/auth/google/callback";
const ROUTE_ME_EMAIL: &str = "/api/me/email";
const ROUTE_ME_PASSWORD: &str = "/api/me/password";
const ROUTE_CASE_APPROVE: &str = "/api/cases/{id}/approve";
const ROUTE_CASE_REJECT: &str = "/api/cases/{id}/reject";

#[derive(Clone, Default)]
struct AuthRateLimiter {
    entries: Arc<Mutex<HashMap<IpAddr, VecDeque<Instant>>>>,
}

impl AuthRateLimiter {
    fn check(&self, ip: IpAddr, now: Instant) -> Result<(), u64> {
        let mut map = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let prune = |times: &mut VecDeque<Instant>| {
            while times
                .front()
                .is_some_and(|t| now.saturating_duration_since(*t) >= AUTH_RATE_WINDOW)
            {
                times.pop_front();
            }
        };

        if !map.contains_key(&ip) && map.len() >= MAX_TRACKED_IPS {
            map.retain(|_, times| {
                prune(times);
                !times.is_empty()
            });
            if map.len() >= MAX_TRACKED_IPS {
                return Err(AUTH_RATE_WINDOW.as_secs());
            }
        }

        let times = map.entry(ip).or_default();
        prune(times);
        if times.len() >= AUTH_RATE_LIMIT {
            let oldest = *times.front().unwrap();
            let remaining = AUTH_RATE_WINDOW
                .saturating_sub(now.saturating_duration_since(oldest))
                .as_secs()
                .max(1);
            return Err(remaining);
        }
        times.push_back(now);
        Ok(())
    }
}

fn is_trusted_proxy(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private(),
        IpAddr::V6(v6) => v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00,
    }
}

fn client_ip(req: &Request) -> IpAddr {
    let peer = req.extensions().get::<ConnectInfo<SocketAddr>>().map(|info| info.0.ip());
    // Hanya percaya X-Forwarded-For jika peer adalah proxy internal (Caddy/Docker) atau tidak ada peer (test oneshot).
    let trust_forwarded = peer.is_none_or(is_trusted_proxy);
    if trust_forwarded
        && let Some(ip) = req
            .headers()
            .get_all("x-forwarded-for")
            .iter()
            .rev()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.rsplit(','))
            .find_map(|part| part.trim().parse::<IpAddr>().ok())
    {
        return ip;
    }
    peer.unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
}

async fn auth_rate_limit(
    State(limiter): State<AuthRateLimiter>,
    req: Request,
    next: Next,
) -> Response {
    if let Err(retry_after) = limiter.check(client_ip(&req), Instant::now()) {
        let mut res = api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "terlalu banyak permintaan autentikasi, coba lagi sebentar",
        );
        if let Ok(val) = HeaderValue::from_str(&retry_after.to_string()) {
            res.headers_mut().insert(header::RETRY_AFTER, val);
        }
        return res;
    }
    next.run(req).await
}

/// Susun catatan audit JSON untuk event keamanan penting; selalu memakai template rute agar token/secret tidak bocor.
pub fn security_audit_record(
    now: DateTime<Utc>,
    method: &Method,
    matched_path: &str,
    status: StatusCode,
    ip: IpAddr,
) -> Option<Value> {
    let (level, event) = match (method, matched_path, status) {
        (_, ROUTE_AUTH_LOGIN, StatusCode::UNAUTHORIZED) => ("warn", "auth.login_failed"),
        (_, ROUTE_AUTH_GOOGLE_CALLBACK, s) if s.is_client_error() || s.is_server_error() => {
            ("warn", "auth.google_failed")
        }
        (_, _, StatusCode::TOO_MANY_REQUESTS) => ("warn", "security.rate_limited"),
        (_, _, StatusCode::UNAUTHORIZED) => ("warn", "auth.unauthorized"),
        (_, _, StatusCode::FORBIDDEN) => ("warn", "auth.forbidden"),
        (m, ROUTE_ME_EMAIL, s) if *m == Method::PUT && s.is_success() => {
            ("info", "credential.email_changed")
        }
        (m, ROUTE_ME_EMAIL, s)
            if *m == Method::PUT
                && matches!(s, StatusCode::UNPROCESSABLE_ENTITY | StatusCode::CONFLICT) =>
        {
            ("warn", "credential.email_change_failed")
        }
        (m, ROUTE_ME_PASSWORD, s) if *m == Method::PUT && s.is_success() => {
            ("info", "credential.password_changed")
        }
        (m, ROUTE_ME_PASSWORD, s)
            if *m == Method::PUT
                && matches!(s, StatusCode::UNPROCESSABLE_ENTITY | StatusCode::CONFLICT) =>
        {
            ("warn", "credential.password_change_failed")
        }
        (m, ROUTE_CASE_APPROVE, s) if *m == Method::POST && s.is_success() => {
            ("info", "case.approved")
        }
        (m, ROUTE_CASE_REJECT, s) if *m == Method::POST && s.is_success() => {
            ("info", "case.rejected")
        }
        _ => return None,
    };
    Some(json!({
        "ts": now.to_rfc3339(),
        "level": level,
        "event": event,
        "method": method.as_str(),
        "path": matched_path,
        "status": status.as_u16(),
        "client_ip": ip.to_string(),
    }))
}

async fn security_audit(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let method = req.method().clone();
    let matched_path = req
        .extensions()
        .get::<MatchedPath>()
        .map(|p| p.as_str().to_owned())
        .unwrap_or_else(|| "<unmatched>".to_string());
    let ip = client_ip(&req);
    let res = next.run(req).await;
    if let Some(record) = security_audit_record(state.clock.now(), &method, &matched_path, res.status(), ip) {
        eprintln!("{record}");
    }
    res
}

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub trace_hub: agent::trace::TraceHub,
    pub google_oauth: Option<auth::google::GoogleOAuthConfig>,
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
        auth::google::GoogleOAuthConfig::from_env(),
        clock,
    )
}

pub fn app_with_google_oauth(
    pool: PgPool,
    google_oauth: Option<auth::google::GoogleOAuthConfig>,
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
    google_oauth: Option<auth::google::GoogleOAuthConfig>,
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
    google_oauth: Option<auth::google::GoogleOAuthConfig>,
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
    google_oauth: Option<auth::google::GoogleOAuthConfig>,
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
    let auth_limiter = AuthRateLimiter::default();
    let auth_routes = Router::new()
        .route("/api/auth/register", post(auth::register))
        .route(ROUTE_AUTH_LOGIN, post(auth::login))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/join", post(auth::join))
        .route("/api/auth/demo-login", post(auth::demo_login))
        .route("/api/auth/demo-switch", post(auth::demo_switch))
        .route("/api/auth/demo-reset", post(auth::demo_reset))
        .route("/api/auth/google", get(auth::google::start))
        .route(ROUTE_AUTH_GOOGLE_CALLBACK, get(auth::google::callback))
        .route_layer(middleware::from_fn_with_state(auth_limiter, auth_rate_limit));

    Router::new()
        .route("/health", get(health))
        .merge(auth_routes)
        .route("/api/invitations", post(auth::invite))
        .route("/api/me", get(auth::me).patch(profile::update_display_name))
        .route(ROUTE_ME_EMAIL, put(profile::update_email))
        .route(ROUTE_ME_PASSWORD, put(profile::update_password))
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
        .route("/api/cases/{id}/outcome", get(cases::get_case_outcome))
        .route("/api/cases/{id}/submit", post(approval::submit_case))
        .route(ROUTE_CASE_APPROVE, post(approval::approve_case))
        .route(ROUTE_CASE_REJECT, post(approval::reject_case))
        .route("/api/cases/{id}/redraft", post(approval::redraft_case))
        .route("/api/outbox", get(options::followup::list_outbox))
        .route("/api/outbox/{id}/sent", post(options::followup::mark_sent))
        .route("/api/refund-obligations", get(options::followup::list_refunds))
        .route(
            "/api/refund-obligations/{id}/paid",
            post(options::followup::mark_paid),
        )
        .route("/api/vouchers", get(options::followup::list_vouchers))
        .route("/api/opsi/{token}", get(options::link::show_link))
        .route(
            "/api/opsi/{token}/choice",
            put(options::link::choose_option),
        )
        .route("/api/cases/{id}/events", get(agent::trace::case_events))
        .route_layer(middleware::from_fn_with_state(state.clone(), security_audit))
        .with_state(state)
        .layer(session::layer(pool))
}

async fn health(State(state): State<AppState>) -> StatusCode {
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}
