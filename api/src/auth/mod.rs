//! Daftar, login, logout, `/me`, dan undangan Admin Ops. Bentuk request/response: docs/openapi.yml.

pub mod google;

use std::error::Error;

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::{Duration, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, types::Uuid};
use tokio::sync::Semaphore;
use tower_sessions::Session;

use crate::{
    AppState, api_error, internal, invalid_input,
    seed::DemoReset,
    session::{SESSION_USER_KEY, SessionUser},
    tenant::{Role, Tenant},
};

const MIN_PASSWORD_CHARS: usize = 8;
const INVITE_VALID_DAYS: i64 = 7;

/// Tiap hash memakai ~19 MiB; tanpa batas, banjir login bisa menghabiskan memori server.
pub const ARGON2_MAX_PARALLEL: usize = 4;
pub static ARGON2_SLOTS: Semaphore = Semaphore::const_new(ARGON2_MAX_PARALLEL);
/// Cukup untuk lonjakan wajar; lewat dari ini permintaan ditolak 429 supaya antrean tidak menumpuk.
const ARGON2_MAX_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

type JsonBody<T> = Result<Json<T>, JsonRejection>;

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoSwitchBody {
    role: Role,
}

pub async fn register(
    State(state): State<AppState>,
    session: Session,
    body: JsonBody<RegisterBody>,
) -> Result<Response, Response> {
    let Json(body) = body.map_err(|_| invalid_input("isi request tidak valid"))?;
    let email = valid_email(&body.email)?;
    let operator_name = body.operator_name.trim();
    if operator_name.is_empty() || operator_name.contains(char::is_control) {
        return Err(invalid_input("nama Operator tidak valid"));
    }
    let password_hash = hash_new_password(body.password).await?;

    let mut tx = state.pool.begin().await.map_err(internal)?;
    let operator_id: Uuid = sqlx::query_scalar("INSERT INTO operators (name) VALUES ($1) RETURNING id")
        .bind(operator_name)
        .fetch_one(&mut *tx)
        .await
        .map_err(internal)?;
    sqlx::query("INSERT INTO cancellation_policies (operator_id) VALUES ($1)")
        .bind(operator_id)
        .execute(&mut *tx)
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
    body: JsonBody<Credentials>,
) -> Result<Response, Response> {
    let Json(body) = body.map_err(|_| invalid_input("isi request tidak valid"))?;
    let email = valid_email(&body.email)?;
    // Versi sesi dibaca bersama hash: bila kata sandi diganti saat verifikasi, sesi ini langsung basi.
    let found: Option<(Uuid, Uuid, Role, i32, Option<String>)> =
        sqlx::query_as("SELECT id, operator_id, role, session_version, password_hash FROM users WHERE email = $1")
            .bind(email)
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
    let Some((user_id, operator_id, role, session_version, Some(password_hash))) = found else {
        // Tetap menghitung hash supaya lama respons tidak membocorkan email yang terdaftar.
        hash_password(body.password).await?;
        return Err(wrong());
    };
    if !verify_password(body.password, password_hash).await? {
        return Err(wrong());
    }

    let user = SessionUser { user_id, operator_id, role, session_version };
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

pub async fn demo_switch(
    State(state): State<AppState>,
    session: Session,
    user: SessionUser,
    body: JsonBody<DemoSwitchBody>,
) -> Result<Response, Response> {
    if user.operator_id != crate::seed::DEMO.id {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "demo_only",
            "berpindah peran hanya tersedia di Operator demo",
        ));
    }
    // Pastikan pengguna sesi masih ada di DB (mis. undangan Admin Ops yang dihapus reset malam).
    let tenant = Tenant::new(state.pool.clone(), user.operator_id);
    if tenant.find_user(user.user_id).await.map_err(internal)?.is_none() {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "sesi login diperlukan",
        ));
    }
    let Json(body) = body.map_err(|_| invalid_input("peran tidak valid"))?;
    sign_in_demo(&state, &session, body.role).await
}

/// Publik: siapa pun boleh masuk, tetapi selalu sebagai Owner Operator demo.
pub async fn demo_login(
    State(state): State<AppState>,
    session: Session,
) -> Result<Response, Response> {
    sign_in_demo(&state, &session, Role::Owner).await
}

/// Kembalikan Operator demo bersama ke data awal. Operator lain selalu ditolak.
pub async fn demo_reset(
    State(state): State<AppState>,
    user: SessionUser,
) -> Result<Response, Response> {
    if user.operator_id != crate::seed::DEMO.id {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "demo_only",
            "mengulang demo hanya tersedia di Operator demo",
        ));
    }
    match crate::seed::reset_demo_on_request(&state.pool, state.clock.now()).await.map_err(internal)? {
        DemoReset::Done => Ok(StatusCode::NO_CONTENT.into_response()),
        DemoReset::TooSoon { retry_after_secs } => {
            let message = format!("demo baru saja diulang, coba lagi dalam {retry_after_secs} detik");
            let mut res = api_error(StatusCode::TOO_MANY_REQUESTS, "demo_reset_cooldown", &message);
            res.headers_mut().insert(header::RETRY_AFTER, retry_after_secs.into());
            Ok(res)
        }
    }
}

async fn sign_in_demo(state: &AppState, session: &Session, role: Role) -> Result<Response, Response> {
    let email = match role {
        Role::Owner => crate::seed::DEMO.owner_email,
        Role::AdminOps => crate::seed::DEMO.admin_email,
    };
    let target: Option<(Uuid, i32)> = sqlx::query_as(
        "SELECT id, session_version FROM users WHERE operator_id = $1 AND email = $2 AND role = $3",
    )
    .bind(crate::seed::DEMO.id)
    .bind(email)
    .bind(role)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?;
    let Some((user_id, session_version)) = target else {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "demo_account_missing",
            "akun demo untuk peran tersebut belum tersedia",
        ));
    };
    let next = SessionUser {
        user_id,
        operator_id: crate::seed::DEMO.id,
        role,
        session_version,
    };
    Ok(sign_in(state, session, next).await?.into_response())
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
    crate::profile::forbid_demo(user.operator_id)?;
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
    body: JsonBody<JoinBody>,
) -> Result<Response, Response> {
    let Json(body) = body.map_err(|_| invalid_input("isi request tidak valid"))?;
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

pub(crate) async fn load_me(state: &AppState, user: SessionUser) -> Result<Json<Value>, Response> {
    let tenant = Tenant::new(state.pool.clone(), user.operator_id);
    let Some(found) = tenant.find_user(user.user_id).await.map_err(internal)? else {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "sesi login diperlukan",
        ));
    };
    let operator = tenant.operator().await.map_err(internal)?;
    let has_password = tenant
        .password_hash(user.user_id)
        .await
        .map_err(internal)?
        .is_some();
    Ok(Json(json!({
        "user": {
            "id": found.id,
            "email": found.email,
            "display_name": found.display_name,
            "role": found.role,
            "has_password": has_password,
        },
        "operator": {
            "id": operator.id,
            "name": operator.name,
            "is_demo": operator.id == crate::seed::DEMO.id,
        },
    })))
}

pub(crate) async fn sign_in(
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
    let (user_id, session_version) = sqlx::query_as(
        "INSERT INTO users (operator_id, email, password_hash, role)
        VALUES ($1, $2, $3, $4) RETURNING id, session_version",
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
    Ok(SessionUser { user_id, operator_id, role, session_version })
}

/// Token acak berentropi tinggi, jadi SHA-256 cukup; Argon2 hanya perlu untuk kata sandi.
pub(crate) fn token_hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token))
}

pub(crate) fn valid_email(raw: &str) -> Result<String, Response> {
    let email = raw.trim().to_ascii_lowercase();
    let has_both_sides = email.split_once('@').is_some_and(|(name, domain)| {
        !name.is_empty()
            && !domain.contains('@')
            && domain.contains('.')
            && domain.split('.').all(|part| !part.is_empty())
    });
    // Hanya ASCII, supaya hasil lowercase sama dengan CHECK lower(email) di Postgres.
    if has_both_sides && email.chars().all(|c| c.is_ascii_graphic()) {
        Ok(email)
    } else {
        Err(invalid_input("email tidak valid"))
    }
}

pub(crate) fn check_new_password(password: &str) -> Result<(), Response> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(invalid_input("kata sandi minimal 8 karakter"));
    }
    Ok(())
}

pub(crate) async fn hash_new_password(password: String) -> Result<String, Response> {
    check_new_password(&password)?;
    hash_password(password).await
}

async fn hash_password(password: String) -> Result<String, Response> {
    run_argon2(move || {
        let hash = Argon2::default().hash_password(password.as_bytes())?;
        Ok(hash.to_string())
    })
    .await
}

pub(crate) async fn verify_password(password: String, stored: String) -> Result<bool, Response> {
    run_argon2(move || {
        let hash = PasswordHash::new(&stored)?;
        Ok(Argon2::default().verify_password(password.as_bytes(), &hash).is_ok())
    })
    .await
}

/// Argon2 sengaja lambat, jadi dijalankan di thread blocking agar SSE dan request lain tidak tertahan.
async fn run_argon2<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Box<dyn Error + Send + Sync>> + Send + 'static,
) -> Result<T, Response> {
    let permit = tokio::time::timeout(ARGON2_MAX_WAIT, ARGON2_SLOTS.acquire())
        .await
        .map_err(|_| {
            api_error(
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "terlalu banyak permintaan masuk, coba lagi sebentar",
            )
        })?
        .map_err(internal)?;
    tokio::task::spawn_blocking(move || {
        // Izin ikut ke thread ini, jadi baru lepas setelah hash selesai walau klien memutus koneksi.
        let _permit = permit;
        work()
    })
    .await
    .map_err(internal)?
    .map_err(internal)
}
