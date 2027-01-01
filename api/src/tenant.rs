use serde::{Deserialize, Serialize};
use sqlx::{PgPool, types::Uuid};
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Role {
    Owner,
    AdminOps,
}

#[derive(Debug, sqlx::FromRow)]
pub struct Operator {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, sqlx::FromRow)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub display_name: Option<String>,
    pub role: Role,
}

pub struct Tenant {
    pool: PgPool,
    operator_id: Uuid,
}

impl Tenant {
    pub fn new(pool: PgPool, operator_id: Uuid) -> Self {
        Self { pool, operator_id }
    }
    pub async fn find_user(&self, user_id: Uuid) ->
Result<Option<User>, sqlx::Error> {
        sqlx::query_as("SELECT id, email, display_name, role FROM users WHERE operator_id = $1 AND id = $2")
.bind(self.operator_id).bind(user_id).fetch_optional(&self.pool).await
    }

    pub async fn members(&self) -> Result<Vec<User>, sqlx::Error> {
        sqlx::query_as("SELECT id, email, display_name, role FROM users WHERE operator_id = $1 ORDER BY email")
            .bind(self.operator_id).fetch_all(&self.pool).await
    }

    /// `false` berarti pengguna itu tidak ada di Operator ini.
    pub async fn set_display_name(&self, user_id: Uuid, name: Option<&str>) -> Result<bool, sqlx::Error> {
        let result = sqlx::query("UPDATE users SET display_name = $3 WHERE operator_id = $1 AND id = $2")
            .bind(self.operator_id).bind(user_id).bind(name).execute(&self.pool).await?;
        Ok(result.rows_affected() == 1)
    }

    /// `None` jika pengguna sudah tidak ada di Operator ini.
    pub async fn session_version(&self, user_id: Uuid) -> Result<Option<i32>, sqlx::Error> {
        sqlx::query_scalar("SELECT session_version FROM users WHERE operator_id = $1 AND id = $2")
            .bind(self.operator_id).bind(user_id).fetch_optional(&self.pool).await
    }

    /// Mengganti email sekaligus mencabut semua sesi; hasilnya versi sesi yang baru.
    /// `None` berarti sesi pemanggil sudah lebih dulu dicabut atau penggunanya tidak ada.
    /// Email milik akun lain ditolak constraint UNIQUE dan diteruskan sebagai error.
    pub async fn set_email(&self, user_id: Uuid, session_version: i32, email: &str) -> Result<Option<i32>, sqlx::Error> {
        sqlx::query_scalar(
            "UPDATE users SET email = lower($4), session_version = session_version + 1
            WHERE operator_id = $1 AND id = $2 AND session_version = $3 RETURNING session_version",
        ).bind(self.operator_id).bind(user_id).bind(session_version).bind(email)
            .fetch_optional(&self.pool).await
    }

    /// `None` jika pengguna tidak ada di Operator ini atau hanya masuk lewat Google.
    pub async fn password_hash(&self, user_id: Uuid) -> Result<Option<String>, sqlx::Error> {
        let found: Option<Option<String>> =
            sqlx::query_scalar("SELECT password_hash FROM users WHERE operator_id = $1 AND id = $2")
                .bind(self.operator_id).bind(user_id).fetch_optional(&self.pool).await?;
        Ok(found.flatten())
    }

    /// Mengganti kata sandi sekaligus mencabut semua sesi; hasilnya sama seperti `set_email`.
    pub async fn set_password_hash(&self, user_id: Uuid, session_version: i32, password_hash: &str) -> Result<Option<i32>, sqlx::Error> {
        sqlx::query_scalar(
            "UPDATE users SET password_hash = $4, session_version = session_version + 1
            WHERE operator_id = $1 AND id = $2 AND session_version = $3 RETURNING session_version",
        ).bind(self.operator_id).bind(user_id).bind(session_version).bind(password_hash)
            .fetch_optional(&self.pool).await
    }

    pub async fn rename_operator(&self, name: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE operators SET name = $2 WHERE id = $1")
            .bind(self.operator_id).bind(name).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn operator(&self) -> Result<Operator, sqlx::Error> {
        sqlx::query_as("SELECT id, name FROM operators WHERE id = $1")
            .bind(self.operator_id).fetch_one(&self.pool).await
    }

    pub async fn set_invite(&self, token_hash: &str, expires_at:DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE operators SET invite_token_hash = $2, invite_expires_at = $3 WHERE id = $1")
        .bind(self.operator_id).bind(token_hash).bind(expires_at).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn owns_destinations(&self, ids: &[Uuid]) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT count(*) = cardinality($2::uuid[])
            FROM unnest($2::uuid[]) AS wanted(id)
            JOIN destinations ON destinations.id = wanted.id
            WHERE destinations.operator_id = $1",
        ).bind(self.operator_id).bind(ids).fetch_one(&self.pool).await
    }
}
