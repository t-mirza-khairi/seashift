//! Integrasi Google OAuth 2.0 untuk login dan daftar Owner. Bentuk endpoint: docs/openapi.yml.

use std::time::Duration;

use axum::{
    extract::{Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, types::Uuid};
use tower_sessions::Session;

use crate::{AppState, api_error, internal, invalid_input, session::SessionUser, tenant::Role};

const SESSION_OAUTH_KEY: &str = "google_oauth";
const OAUTH_STATE_MAX_AGE_SECS: i64 = 600;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_USERINFO_URL: &str = "https://openidconnect.googleapis.com/v1/userinfo";

#[derive(Clone)]
pub struct GoogleOAuthConfig {
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
    pub auth_url: String,
    pub token_url: String,
    pub userinfo_url: String,
    pub app_url: String,
}

impl GoogleOAuthConfig {
    pub fn from_env() -> Option<Self> {
        let client_id = non_empty_env("GOOGLE_CLIENT_ID")?;
        let client_secret = non_empty_env("GOOGLE_CLIENT_SECRET")?;
        let redirect_uri = non_empty_env("GOOGLE_REDIRECT_URI")?;
        let app_url = non_empty_env("APP_URL").unwrap_or_else(|| "http://localhost:5173".into());
        Some(Self {
            client_id,
            client_secret,
            redirect_uri,
            auth_url: GOOGLE_AUTH_URL.into(),
            token_url: GOOGLE_TOKEN_URL.into(),
            userinfo_url: GOOGLE_USERINFO_URL.into(),
            app_url,
        })
    }
}

#[derive(Serialize, Deserialize)]
struct OAuthPending {
    state: String,
    code_verifier: String,
    created_at: i64,
}

#[derive(Deserialize)]
pub struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct UserInfo {
    sub: String,
    email: String,
    email_verified: Option<bool>,
    name: Option<String>,
}

pub async fn start(State(state): State<AppState>, session: Session) -> Result<Response, Response> {
    let config = require_config(&state)?;
    let oauth_state = random_token();
    let code_verifier = random_token();
    let code_challenge = pkce_challenge(&code_verifier);

    let pending = OAuthPending {
        state: oauth_state.clone(),
        code_verifier,
        created_at: Utc::now().timestamp(),
    };
    session
        .insert(SESSION_OAUTH_KEY, pending)
        .await
        .map_err(internal)?;

    let separator = if config.auth_url.contains('?') { '&' } else { '?' };
    let redirect_url = format!(
        "{}{separator}client_id={}&redirect_uri={}&response_type=code&scope={}&state={}&code_challenge={}&code_challenge_method=S256",
        config.auth_url,
        encode_component(&config.client_id),
        encode_component(&config.redirect_uri),
        encode_component("openid email profile"),
        encode_component(&oauth_state),
        encode_component(&code_challenge),
    );
    Ok((StatusCode::FOUND, [(header::LOCATION, redirect_url)]).into_response())
}

pub async fn callback(
    State(state): State<AppState>,
    session: Session,
    Query(query): Query<CallbackQuery>,
) -> Result<Response, Response> {
    let config = require_config(&state)?;

    // Selalu hapus state dari sesi lebih dulu agar tidak bisa dipakai ulang.
    let pending = session
        .remove::<OAuthPending>(SESSION_OAUTH_KEY)
        .await
        .map_err(internal)?;
    let Some(pending) = pending else {
        return Err(invalid_state());
    };

    if query.error.is_some() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "oauth_error",
            "login Google dibatalkan atau ditolak",
        ));
    }

    let age = Utc::now().timestamp().saturating_sub(pending.created_at);
    let state_matches = query
        .state
        .as_deref()
        .is_some_and(|provided| constant_time_eq(provided.as_bytes(), pending.state.as_bytes()));
    if !state_matches || !(0..=OAUTH_STATE_MAX_AGE_SECS).contains(&age) {
        return Err(invalid_state());
    }

    let code = query
        .code
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty() && !c.contains(char::is_control))
        .ok_or_else(|| invalid_input("kode otorisasi Google tidak valid"))?;

    let token = exchange_code(config, code, &pending.code_verifier).await?;
    let userinfo = fetch_userinfo(config, &token.access_token).await?;

    let sub = userinfo.sub.trim();
    if sub.is_empty() || sub.contains(char::is_control) {
        return Err(api_error(
            StatusCode::BAD_GATEWAY,
            "oauth_userinfo_failed",
            "data akun Google tidak valid",
        ));
    }
    if userinfo.email_verified != Some(true) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "email_unverified",
            "email Google belum terverifikasi",
        ));
    }

    let email = crate::auth::valid_email(&userinfo.email)?;
    let operator_name = default_operator_name(userinfo.name.as_deref(), &email);
    let user = find_or_create_google_user(&state.pool, sub, &email, &operator_name).await?;

    let _me = crate::auth::sign_in(&state, &session, user).await?;
    let target = format!("{}/dashboard", config.app_url.trim_end_matches('/'));
    Ok((StatusCode::FOUND, [(header::LOCATION, target)]).into_response())
}

fn require_config(state: &AppState) -> Result<&GoogleOAuthConfig, Response> {
    state.google_oauth.as_ref().ok_or_else(|| {
        api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "oauth_not_configured",
            "login Google belum dikonfigurasi di server",
        )
    })
}

async fn exchange_code(
    config: &GoogleOAuthConfig,
    code: &str,
    code_verifier: &str,
) -> Result<TokenResponse, Response> {
    let client = http_client()?;
    let body = format!(
        "grant_type=authorization_code&code={}&client_id={}&client_secret={}&redirect_uri={}&code_verifier={}",
        encode_component(code),
        encode_component(&config.client_id),
        encode_component(&config.client_secret),
        encode_component(&config.redirect_uri),
        encode_component(code_verifier),
    );
    let res = client
        .post(&config.token_url)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .await
        .map_err(|e| {
            // Jangan sertakan URL/body agar kode otorisasi dan client_secret tidak bocor ke log.
            eprintln!("google oauth token exchange gagal: {}", e.without_url());
            oauth_exchange_failed()
        })?;
    if !res.status().is_success() {
        eprintln!("google oauth token endpoint menjawab {}", res.status());
        return Err(oauth_exchange_failed());
    }
    let token: TokenResponse = res.json().await.map_err(|e| {
        eprintln!("google oauth token json gagal: {}", e.without_url());
        oauth_exchange_failed()
    })?;
    if token.access_token.trim().is_empty() {
        return Err(oauth_exchange_failed());
    }
    Ok(token)
}

async fn fetch_userinfo(
    config: &GoogleOAuthConfig,
    access_token: &str,
) -> Result<UserInfo, Response> {
    let client = http_client()?;
    let res = client
        .get(&config.userinfo_url)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| {
            eprintln!("google oauth userinfo gagal: {}", e.without_url());
            oauth_userinfo_failed()
        })?;
    if !res.status().is_success() {
        eprintln!("google oauth userinfo endpoint menjawab {}", res.status());
        return Err(oauth_userinfo_failed());
    }
    res.json().await.map_err(|e| {
        eprintln!("google oauth userinfo json gagal: {}", e.without_url());
        oauth_userinfo_failed()
    })
}

async fn find_or_create_google_user(
    pool: &PgPool,
    google_sub: &str,
    email: &str,
    operator_name: &str,
) -> Result<SessionUser, Response> {
    let mut tx = pool.begin().await.map_err(internal)?;

    if let Some((user_id, operator_id, role)) = sqlx::query_as::<_, (Uuid, Uuid, Role)>(
        "SELECT id, operator_id, role FROM users WHERE google_sub = $1",
    )
    .bind(google_sub)
    .fetch_optional(&mut *tx)
    .await
    .map_err(internal)?
    {
        tx.commit().await.map_err(internal)?;
        return Ok(SessionUser {
            user_id,
            operator_id,
            role,
        });
    }

    if let Some((user_id, operator_id, role, existing_sub)) =
        sqlx::query_as::<_, (Uuid, Uuid, Role, Option<String>)>(
            "SELECT id, operator_id, role, google_sub FROM users WHERE email = $1 FOR UPDATE",
        )
        .bind(email)
        .fetch_optional(&mut *tx)
        .await
        .map_err(internal)?
    {
        match existing_sub {
            None => {
                sqlx::query(
                    "UPDATE users SET google_sub = $3
                     WHERE operator_id = $1 AND id = $2 AND google_sub IS NULL",
                )
                .bind(operator_id)
                .bind(user_id)
                .bind(google_sub)
                .execute(&mut *tx)
                .await
                .map_err(map_account_conflict)?;
            }
            Some(ref current) if current == google_sub => {}
            Some(_) => return Err(account_conflict()),
        }
        tx.commit().await.map_err(internal)?;
        return Ok(SessionUser {
            user_id,
            operator_id,
            role,
        });
    }

    let operator_id: Uuid =
        sqlx::query_scalar("INSERT INTO operators (name) VALUES ($1) RETURNING id")
            .bind(operator_name)
            .fetch_one(&mut *tx)
            .await
            .map_err(internal)?;
    sqlx::query("INSERT INTO cancellation_policies (operator_id) VALUES ($1)")
        .bind(operator_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (operator_id, email, password_hash, google_sub, role)
         VALUES ($1, $2, NULL, $3, $4) RETURNING id",
    )
    .bind(operator_id)
    .bind(email)
    .bind(google_sub)
    .bind(Role::Owner)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_account_conflict)?;

    tx.commit().await.map_err(internal)?;
    Ok(SessionUser {
        user_id,
        operator_id,
        role: Role::Owner,
    })
}

fn map_account_conflict(err: sqlx::Error) -> Response {
    match err.as_database_error() {
        Some(db) if db.is_unique_violation() => account_conflict(),
        _ => internal(err),
    }
}

fn account_conflict() -> Response {
    api_error(
        StatusCode::CONFLICT,
        "account_conflict",
        "email sudah terhubung dengan akun Google lain",
    )
}

fn invalid_state() -> Response {
    api_error(
        StatusCode::BAD_REQUEST,
        "invalid_state",
        "state OAuth tidak valid atau sudah kedaluwarsa",
    )
}

fn oauth_exchange_failed() -> Response {
    api_error(
        StatusCode::BAD_GATEWAY,
        "oauth_exchange_failed",
        "gagal menukar kode otorisasi Google",
    )
}

fn oauth_userinfo_failed() -> Response {
    api_error(
        StatusCode::BAD_GATEWAY,
        "oauth_userinfo_failed",
        "gagal membaca profil akun Google",
    )
}

fn http_client() -> Result<reqwest::Client, Response> {
    reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(internal)
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Dua UUID v4 menghasilkan 244 bit acak dari OS dan 64 karakter hex aman untuk PKCE.
fn random_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn default_operator_name(raw_name: Option<&str>, email: &str) -> String {
    let clean = |s: &str| {
        s.chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .trim()
            .to_string()
    };
    if let Some(name) = raw_name.map(clean).filter(|n| !n.is_empty()) {
        return name;
    }
    email
        .split_once('@')
        .map(|(local, _)| clean(local))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Operator".into())
}

/// Percent-encoding RFC 3986 agar parameter query dan body form tidak perlu crate tambahan.
fn encode_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(hex_upper(byte >> 4));
            out.push(hex_upper(byte & 0x0f));
        }
    }
    out
}

fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => unreachable!(),
    }
}
