//! Endpoint Profil: ubah nama tampilan, email, kata sandi, nama Operator, dan daftar anggota.
//! Bentuk request/response: docs/openapi.yml.

use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
    response::Response,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Uuid;
use tower_sessions::Session;

use crate::{
    AppState, api_error, auth, internal, invalid_input,
    session::SessionUser,
    tenant::{Role, Tenant},
};

const MAX_NAME_CHARS: usize = 80;

type JsonBody<T> = Result<Json<T>, JsonRejection>;

#[derive(Deserialize)]
pub struct DisplayNameBody {
    // Wajib hadir agar `{}` tidak diam-diam menghapus nama; kirim `null` untuk menghapus.
    #[serde(deserialize_with = "Option::deserialize")]
    display_name: Option<String>,
}

#[derive(Deserialize)]
pub struct EmailBody {
    new_email: String,
    current_password: String,
}

#[derive(Deserialize)]
pub struct PasswordBody {
    current_password: String,
    new_password: String,
}

#[derive(Deserialize)]
pub struct OperatorNameBody {
    name: String,
}

#[derive(Serialize)]
pub struct OperatorMember {
    id: Uuid,
    email: String,
    display_name: Option<String>,
    role: Role,
}

pub async fn update_display_name(
    State(state): State<AppState>,
    user: SessionUser,
    body: JsonBody<DisplayNameBody>,
) -> Result<Json<Value>, Response> {
    forbid_demo(user.operator_id)?;
    let Json(body) = body.map_err(|_| invalid_input("isi request tidak valid"))?;
    let name = match body.display_name.as_deref() {
        None => None,
        Some(raw) => {
            if raw.contains(char::is_control) {
                return Err(invalid_input("nama tampilan tidak valid"));
            }
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else if trimmed.chars().count() > MAX_NAME_CHARS {
                return Err(invalid_input("nama tampilan maksimal 80 karakter"));
            } else {
                Some(trimmed)
            }
        }
    };

    let tenant = Tenant::new(state.pool.clone(), user.operator_id);
    if !tenant
        .set_display_name(user.user_id, name)
        .await
        .map_err(internal)?
    {
        return Err(unauthorized());
    }
    auth::load_me(&state, user).await
}

pub async fn update_email(
    State(state): State<AppState>,
    session: Session,
    user: SessionUser,
    body: JsonBody<EmailBody>,
) -> Result<Json<Value>, Response> {
    forbid_demo(user.operator_id)?;
    let Json(body) = body.map_err(|_| invalid_input("isi request tidak valid"))?;
    let tenant = Tenant::new(state.pool.clone(), user.operator_id);
    let stored_hash = require_password_hash(&tenant, user.user_id).await?;
    let email = auth::valid_email(&body.new_email)?;
    verify_current_password(body.current_password, stored_hash).await?;

    let session_version = tenant
        .set_email(user.user_id, user.session_version, &email)
        .await
        .map_err(|e| match e.as_database_error() {
            Some(db) if db.is_unique_violation() => api_error(
                StatusCode::CONFLICT,
                "email_taken",
                "email sudah dipakai akun lain",
            ),
            _ => internal(e),
        })?
        .ok_or_else(unauthorized)?;
    // Semua sesi lama sudah dicabut; perangkat ini melanjutkan dengan ID sesi dan versi baru.
    auth::sign_in(&state, &session, SessionUser { session_version, ..user }).await
}

pub async fn update_password(
    State(state): State<AppState>,
    session: Session,
    user: SessionUser,
    body: JsonBody<PasswordBody>,
) -> Result<StatusCode, Response> {
    forbid_demo(user.operator_id)?;
    let Json(body) = body.map_err(|_| invalid_input("isi request tidak valid"))?;
    let tenant = Tenant::new(state.pool.clone(), user.operator_id);
    let stored_hash = require_password_hash(&tenant, user.user_id).await?;
    auth::check_new_password(&body.new_password)?;
    verify_current_password(body.current_password, stored_hash).await?;

    let new_hash = auth::hash_new_password(body.new_password).await?;
    let session_version = tenant
        .set_password_hash(user.user_id, user.session_version, &new_hash)
        .await
        .map_err(internal)?
        .ok_or_else(unauthorized)?;
    let _me = auth::sign_in(&state, &session, SessionUser { session_version, ..user }).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn update_operator_name(
    State(state): State<AppState>,
    user: SessionUser,
    body: JsonBody<OperatorNameBody>,
) -> Result<Json<Value>, Response> {
    require_owner(user.role)?;
    forbid_demo(user.operator_id)?;
    let Json(body) = body.map_err(|_| invalid_input("isi request tidak valid"))?;
    let name = body.name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.contains(char::is_control)
    {
        return Err(invalid_input("nama Operator tidak valid"));
    }

    let tenant = Tenant::new(state.pool.clone(), user.operator_id);
    tenant.rename_operator(name).await.map_err(internal)?;
    auth::load_me(&state, user).await
}

pub async fn list_operator_users(
    State(state): State<AppState>,
    user: SessionUser,
) -> Result<Json<Vec<OperatorMember>>, Response> {
    require_owner(user.role)?;
    let members = Tenant::new(state.pool, user.operator_id)
        .members()
        .await
        .map_err(internal)?
        .into_iter()
        .map(|u| OperatorMember {
            id: u.id,
            email: u.email,
            display_name: u.display_name,
            role: u.role,
        })
        .collect();
    Ok(Json(members))
}

async fn require_password_hash(tenant: &Tenant, user_id: Uuid) -> Result<String, Response> {
    if tenant.find_user(user_id).await.map_err(internal)?.is_none() {
        return Err(unauthorized());
    }
    tenant.password_hash(user_id).await.map_err(internal)?.ok_or_else(|| {
        api_error(
            StatusCode::CONFLICT,
            "no_password",
            "akun Google belum memiliki kata sandi",
        )
    })
}

async fn verify_current_password(password: String, stored_hash: String) -> Result<(), Response> {
    if !auth::verify_password(password, stored_hash).await? {
        return Err(api_error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "wrong_password",
            "kata sandi saat ini salah",
        ));
    }
    Ok(())
}

fn require_owner(role: Role) -> Result<(), Response> {
    if role != Role::Owner {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "owner_only",
            "hanya Owner yang bisa melakukan ini",
        ));
    }
    Ok(())
}

/// Akun demo dipakai bersama, jadi satu pengunjung tidak boleh mengubahnya untuk yang lain.
pub(crate) fn forbid_demo(operator_id: Uuid) -> Result<(), Response> {
    if operator_id == crate::seed::DEMO.id || operator_id == crate::seed::DEMO_SERIBU.id {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "demo_readonly",
            "fitur ini tidak tersedia di Operator demo",
        ));
    }
    Ok(())
}

fn unauthorized() -> Response {
    api_error(
        StatusCode::UNAUTHORIZED,
        "unauthorized",
        "sesi login diperlukan",
    )
}
