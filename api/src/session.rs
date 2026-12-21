use axum::{
    extract::FromRequestParts,
    http::{StatusCode, request::Parts},
    response::Response,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, types::Uuid};
use tower_sessions::{Session, SessionManagerLayer, cookie::SameSite};
use tower_sessions_sqlx_store::PostgresStore;

use crate::{api_error, tenant::Role};

pub const SESSION_COOKIE: &str = "session";
pub const SESSION_USER_KEY: &str = "user";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionUser {
    pub user_id: Uuid,
    pub operator_id: Uuid,
    pub role: Role,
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

impl<S: Send + Sync> FromRequestParts<S> for SessionUser {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let session = Session::from_request_parts(parts, state).await.map_err(|_| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "session_unavailable",
                "layanan sesi tidak tersedia",
            )
        })?;

        match session.get::<SessionUser>(SESSION_USER_KEY).await {
            Ok(Some(user)) => Ok(user),
            Ok(None) => Err(api_error(
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "sesi login diperlukan",
            )),
            Err(_) => Err(api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "session_error",
                "gagal membaca sesi login",
            )),
        }
    }
}
