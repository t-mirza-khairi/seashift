//! Berkas terpisah supaya slot Argon2 yang sengaja dihabiskan tidak mengganggu test lain.

#[allow(dead_code)]
mod common;

use axum::http::StatusCode;
use common::{call, register};
use seashift::auth::{ARGON2_MAX_PARALLEL, ARGON2_SLOTS};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn login_returns_429_while_argon2_slots_are_full_then_recovers(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    register(&pool, "budi@weh.id", "Weh Dive").await;
    let body = json!({"email": "budi@weh.id", "password": "rahasia123"});

    let all_slots = ARGON2_SLOTS.acquire_many(ARGON2_MAX_PARALLEL as u32).await.unwrap();
    let busy = call(&pool, "POST", "/api/auth/login", "", body.clone()).await;
    assert_eq!(busy.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(busy.body["error"]["code"], "rate_limited");
    assert!(busy.set_cookie.is_none());

    drop(all_slots);
    let after = call(&pool, "POST", "/api/auth/login", "", body).await;
    assert_eq!(after.status, StatusCode::OK);
}
