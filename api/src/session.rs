use std::time::Duration;

use axum::{
    extract::FromRequestParts,
    http::{StatusCode, request::Parts},
    response::Response,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, types::Uuid};
use tokio::time::{MissedTickBehavior, interval};
use tower_sessions::{ExpiredDeletion, Session, SessionManagerLayer, cookie::SameSite};
use tower_sessions_sqlx_store::PostgresStore;

use crate::{
    AppState, api_error, internal,
    tenant::{Role, Tenant},
};

pub const SESSION_COOKIE: &str = "session";
pub const SESSION_USER_KEY: &str = "user";
pub const CLEANUP_INTERVAL: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionUser {
    pub user_id: Uuid,
    pub operator_id: Uuid,
    pub role: Role,
    /// Salinan `users.session_version` saat login. Sesi sebelum kolom ini ada terbaca 0, jadi ditolak.
    #[serde(default)]
    pub session_version: i32,
}

pub fn layer(pool: PgPool) -> SessionManagerLayer<PostgresStore> {
    // shortcut: cookie Secure default false karena HTTPS belum aktif (docs/deploy.md), ubah ke default true saat TLS terpasang
    let secure = std::env::var("COOKIE_SECURE").is_ok_and(|v| v == "1" || v == "true");
    SessionManagerLayer::new(PostgresStore::new(pool))
        .with_name(SESSION_COOKIE)
        .with_http_only(true)
        .with_same_site(SameSite::Lax)
        .with_secure(secure)
}

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::Error> {
    PostgresStore::new(pool.clone())
        .migrate()
        .await
        .map_err(|e| sqlx::Error::Protocol(format!("gagal migrasi tabel sesi: {e}")))
}

pub async fn delete_expired(pool: &PgPool) -> Result<(), sqlx::Error> {
    PostgresStore::new(pool.clone())
        .delete_expired()
        .await
        .map_err(|e| sqlx::Error::Protocol(format!("gagal menghapus sesi kedaluwarsa: {e}")))
}

pub async fn run_cleanup(pool: PgPool, period: Duration) {
    let mut ticker = interval(period);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        ticker.tick().await;
        if let Err(e) = delete_expired(&pool).await {
            eprintln!("pembersihan sesi gagal: {e}");
        }
    }
}

impl FromRequestParts<AppState> for SessionUser {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let session = Session::from_request_parts(parts, state).await.map_err(|_| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "session_unavailable",
                "layanan sesi tidak tersedia",
            )
        })?;

        let user = session.get::<SessionUser>(SESSION_USER_KEY).await.map_err(|_| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "session_error",
                "gagal membaca sesi login",
            )
        })?;
        let unauthorized = || {
            api_error(
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "sesi login diperlukan",
            )
        };
        let user = user.ok_or_else(unauthorized)?;

        // Versi berbeda berarti kata sandi atau email sudah diganti sejak sesi ini dibuat.
        let current = Tenant::new(state.pool.clone(), user.operator_id)
            .session_version(user.user_id)
            .await
            .map_err(internal)?;
        if current != Some(user.session_version) {
            return Err(unauthorized());
        }
        Ok(user)
    }
}
