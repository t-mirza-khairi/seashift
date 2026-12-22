//! Daftar, login, logout, `/me`, dan undangan Admin Ops. Bentuk request/response: docs/openapi.yml.

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{Duration, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, types::Uuid};
use tower_sessions::Session;

use crate::{
    AppState, api_error,
    session::{SESSION_USER_KEY, SessionUser},
    tenant::{Role, Tenant},
};

const MIN_PASSWORD_CHARS: usize = 8;
const INVITE_VALID_DAYS: i64 = 7;

type Body<T> = Result<Json<T>, JsonRejection>;

#[derive(Deserialize)]
pub struct RegisterBody {
    email: String,
    password: String,
    operator_name: String,
}

#[derive(Deserialize)]
pub struct Credentials {
    email: String,
    password: String,
}

#[derive(Deserialize)]
pub struct JoinBody {
    token: String,
    email: String,
    password: String,
}

pub async fn register(
    State(state): State<AppState>,
    session: Session,
    body: Body<RegisterBody>,
) -> Result<Response, Response> {
    let Json(body) = body.map_err(invalid_body)?;
    let email = valid_email(&body.email)?;
    let operator_name = body.operator_name.trim();
    if operator_name.is_empty() {
        return Err(invalid_input("nama Operator wajib diisi"));
    }
    let password_hash = hash_new_password(body.password).await?;

    let mut tx = state.pool.begin().await.map_err(internal)?;
    let operator_id = sqlx::query_scalar("INSERT INTO operators (name) VALUES ($1) RETURNING id")
        .bind(operator_name)
        .fetch_one(&mut *tx)
        .await
        .map_err(internal)?;
    let user = insert_user(&mut tx, operator_id, &email, &password_hash, Role::Owner).await?;
    tx.commit().await.map_err(internal)?;

    let me = sign_in(&state, &session, user).await?;
    Ok((StatusCode::CREATED, me).into_response())
}

pub async fn login(
    State(state): State<AppState>,
    session: Session,
    body: Body<Credentials>,
) -> Result<Response, Response> {
    let Json(body) = body.map_err(invalid_body)?;
    let found: Option<(Uuid, Uuid, Role, String)> =
        sqlx::query_as("SELECT id, operator_id, role, password_hash FROM users WHERE email = $1")
            .bind(normalize_email(&body.email))
            .fetch_optional(&state.pool)
            .await
            .map_err(internal)?;

    let wrong = || {
        api_error(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
            "email atau kata sandi salah",
        )
    };
    let Some((user_id, operator_id, role, password_hash)) = found else {
        // Tetap menghitung hash supaya lama respons tidak membocorkan email yang terdaftar.
        hash_password(body.password).await?;
        return Err(wrong());
    };
    if !verify_password(body.password, password_hash).await? {
        return Err(wrong());
    }

    let user = SessionUser { user_id, operator_id, role };
    Ok(sign_in(&state, &session, user).await?.into_response())
}

pub async fn logout(session: Session) -> Result<StatusCode, Response> {
    session.flush().await.map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn me(
    State(state): State<AppState>,
    user: SessionUser,
) -> Result<Json<Value>, Response> {
    load_me(&state, user).await
}

pub async fn invite(
    State(state): State<AppState>,
    user: SessionUser,
) -> Result<Response, Response> {
    if user.role != Role::Owner {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "owner_only",
            "hanya Owner yang bisa mengundang Admin Ops",
        ));
    }
    // UUID v4 berisi 122 bit acak dari OS, cukup untuk token yang tidak bisa ditebak.
    let token = Uuid::new_v4().simple().to_string();
    let expires_at = Utc::now() + Duration::days(INVITE_VALID_DAYS);
    Tenant::new(state.pool, user.operator_id)
        .set_invite(&token_hash(&token), expires_at)
        .await
        .map_err(internal)?;

    let app_url = std::env::var("APP_URL").unwrap_or_else(|_| "http://localhost:5173".into());
    let url = format!("{}/join?token={token}", app_url.trim_end_matches('/'));
    Ok((
        StatusCode::CREATED,
        Json(json!({"url": url, "expires_at": expires_at})),
    )
        .into_response())
}

pub async fn join(
    State(state): State<AppState>,
    session: Session,
    body: Body<JoinBody>,
) -> Result<Response, Response> {
    let Json(body) = body.map_err(invalid_body)?;
    let email = valid_email(&body.email)?;
    let password_hash = hash_new_password(body.password).await?;

    // Satu transaksi: undangan baru hangus kalau pengguna benar-benar dibuat.
    let mut tx = state.pool.begin().await.map_err(internal)?;
    let operator_id: Option<Uuid> = sqlx::query_scalar(
        "UPDATE operators SET invite_token_hash = NULL, invite_expires_at = NULL
        WHERE invite_token_hash = $1 AND invite_expires_at > now() RETURNING id",
    )
    .bind(token_hash(&body.token))
    .fetch_optional(&mut *tx)
    .await
    .map_err(internal)?;
    let Some(operator_id) = operator_id else {
        return Err(api_error(
            StatusCode::GONE,
            "invitation_invalid",
            "undangan sudah dipakai, diganti, atau kedaluwarsa",
        ));
    };
    let user = insert_user(&mut tx, operator_id, &email, &password_hash, Role::AdminOps).await?;
    tx.commit().await.map_err(internal)?;

    let me = sign_in(&state, &session, user).await?;
    Ok((StatusCode::CREATED, me).into_response())
}

async fn load_me(state: &AppState, user: SessionUser) -> Result<Json<Value>, Response> {
    let tenant = Tenant::new(state.pool.clone(), user.operator_id);
    let Some(found) = tenant.find_user(user.user_id).await.map_err(internal)? else {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "sesi login diperlukan",
        ));
    };
    let operator = tenant.operator().await.map_err(internal)?;
    Ok(Json(json!({
        "user": {"id": found.id, "email": found.email, "role": found.role},
        "operator": {"id": operator.id, "name": operator.name},
    })))
}

async fn sign_in(
    state: &AppState,
    session: &Session,
    user: SessionUser,
) -> Result<Json<Value>, Response> {
    // ID sesi diganti saat login untuk mencegah session fixation.
    session.cycle_id().await.map_err(internal)?;
    session.insert(SESSION_USER_KEY, user).await.map_err(internal)?;
    load_me(state, user).await
}

async fn insert_user(
    conn: &mut PgConnection,
    operator_id: Uuid,
    email: &str,
    password_hash: &str,
    role: Role,
) -> Result<SessionUser, Response> {
    let user_id = sqlx::query_scalar(
        "INSERT INTO users (operator_id, email, password_hash, role)
        VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(operator_id)
    .bind(email)
    .bind(password_hash)
    .bind(role)
    .fetch_one(conn)
    .await
    .map_err(|e| match e.as_database_error() {
        Some(db) if db.is_unique_violation() => api_error(
            StatusCode::CONFLICT,
            "email_taken",
            "email sudah terdaftar",
        ),
        _ => internal(e),
    })?;
    Ok(SessionUser { user_id, operator_id, role })
}

/// Token acak berentropi tinggi, jadi SHA-256 cukup; Argon2 hanya perlu untuk kata sandi.
fn token_hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token))
}

fn normalize_email(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

fn valid_email(raw: &str) -> Result<String, Response> {
    let email = normalize_email(raw);
    let has_both_sides = email
        .split_once('@')
        .is_some_and(|(name, domain)| !name.is_empty() && !domain.is_empty());
    // Hanya ASCII, supaya hasil lowercase sama dengan CHECK lower(email) di Postgres.
    if has_both_sides && email.chars().all(|c| c.is_ascii_graphic()) {
        Ok(email)
    } else {
        Err(invalid_input("email tidak valid"))
    }
}

async fn hash_new_password(password: String) -> Result<String, Response> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(invalid_input("kata sandi minimal 8 karakter"));
    }
    hash_password(password).await
}

/// Argon2 sengaja lambat, jadi dijalankan di thread blocking agar SSE dan request lain tidak tertahan.
async fn hash_password(password: String) -> Result<String, Response> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
    })
    .await
    .map_err(internal)?
    .map_err(internal)
}

async fn verify_password(password: String, stored: String) -> Result<bool, Response> {
    tokio::task::spawn_blocking(move || {
        let hash = PasswordHash::new(&stored)?;
        Ok(Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok())
    })
    .await
    .map_err(internal)?
    .map_err(|e: argon2::password_hash::phc::Error| internal(e))
}

fn invalid_input(message: &str) -> Response {
    api_error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_input", message)
}

fn invalid_body(rejection: JsonRejection) -> Response {
    api_error(rejection.status(), "invalid_body", "isi request tidak valid")
}

fn internal(error: impl std::fmt::Display) -> Response {
    eprintln!("auth: {error}");
    api_error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal_error",
        "terjadi kesalahan di server",
    )
}
