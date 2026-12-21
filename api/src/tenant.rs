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
        sqlx::query_as("SELECT id, email, role FROM users WHERE operator_id = $1 AND id = $2")
.bind(self.operator_id).bind(user_id).fetch_optional(&self.pool).await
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
