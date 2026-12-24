mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use common::{Reply, call, invite, join, register};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

async fn login(pool: &PgPool, email: &str, password: &str) -> Reply {
    let body = json!({"email": email, "password": password});
    call(pool, "POST", "/api/auth/login", "", body).await
}

#[sqlx::test]
async fn register_creates_operator_with_owner_and_logs_in(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();

    let res = register(&pool, " Budi@Weh.id ", "Weh Dive").await;

    assert_eq!(res.status, StatusCode::CREATED);
    assert!(res.set_cookie.as_deref().unwrap().contains("HttpOnly"));
    let me = call(&pool, "GET", "/api/me", res.cookie(), Value::Null).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["user"]["email"], "budi@weh.id");
    assert_eq!(me.body["user"]["role"], "owner");
    assert_eq!(me.body["operator"]["name"], "Weh Dive");
    assert_eq!(me.body, res.body);

    let policy = call(&pool, "GET", "/api/cancellation-policy", res.cookie(), Value::Null).await;
    assert_eq!(policy.status, StatusCode::OK);
}

#[sqlx::test]
async fn register_rejects_taken_email_and_invalid_input(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    register(&pool, "budi@weh.id", "Weh Dive").await;

    let taken = register(&pool, "BUDI@weh.id", "Lain").await;
    assert_eq!(taken.status, StatusCode::CONFLICT);
    assert_eq!(taken.body["error"]["code"], "email_taken");

    for body in [
        json!({"email": "bukan-email", "password": "rahasia123", "operator_name": "X"}),
        json!({"email": "a@x.id", "password": "pendek", "operator_name": "X"}),
        json!({"email": "a@x.id", "password": "rahasia123", "operator_name": "  "}),
        json!({"email": "a@x.id", "password": "rahasia123", "operator_name": "a\u{0}"}),
        json!({"email": "a@x.id"}),
        json!("bukan objek"),
    ] {
        let res = call(&pool, "POST", "/api/auth/register", "", body).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(res.body["error"]["code"], "invalid_input");
    }
}

#[sqlx::test]
async fn login_cookie_opens_sse_and_logout_ends_the_session(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    register(&pool, "budi@weh.id", "Weh Dive").await;

    let res = login(&pool, "Budi@weh.id", "rahasia123").await;
    assert_eq!(res.status, StatusCode::OK);
    let cookie = res.cookie();

    // SSE tidak pernah selesai, jadi cukup periksa statusnya tanpa membaca body.
    let sse = Request::get("/api/cases/00000000-0000-0000-0000-000000000000/events")
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
    let sse = seashift::app(pool.clone()).oneshot(sse).await.unwrap();
    assert_eq!(sse.status(), StatusCode::OK);

    let out = call(&pool, "POST", "/api/auth/logout", cookie, Value::Null).await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    let me = call(&pool, "GET", "/api/me", cookie, Value::Null).await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn login_failure_does_not_reveal_whether_email_exists(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    register(&pool, "budi@weh.id", "Weh Dive").await;

    let wrong = login(&pool, "budi@weh.id", "salah-sekali").await;
    let unknown = login(&pool, "siapa@weh.id", "rahasia123").await;

    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    assert_eq!(unknown.status, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong.body, unknown.body);
    assert!(wrong.set_cookie.is_none());
}

#[sqlx::test]
async fn invitation_adds_one_admin_ops_to_the_inviting_operator(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let weh = register(&pool, "budi@weh.id", "Weh Dive").await;
    let rubiah = register(&pool, "sari@rubiah.id", "Rubiah Trip").await;
    invite(&pool, rubiah.cookie()).await;
    let token = invite(&pool, weh.cookie()).await;

    // Email bentrok tidak menghanguskan undangan.
    let taken = join(&pool, &token, "sari@rubiah.id").await;
    assert_eq!(taken.status, StatusCode::CONFLICT);

    let joined = join(&pool, &token, "ani@weh.id").await;
    assert_eq!(joined.status, StatusCode::CREATED);
    let me = call(&pool, "GET", "/api/me", joined.cookie(), Value::Null).await;
    assert_eq!(me.body["user"]["role"], "admin_ops");
    assert_eq!(me.body["operator"], weh.body["operator"]);

    let again = join(&pool, &token, "lain@weh.id").await;
    assert_eq!(again.status, StatusCode::GONE);
    assert_eq!(again.body["error"]["code"], "invitation_invalid");
}

#[sqlx::test]
async fn expired_or_replaced_invitation_is_gone(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let owner = register(&pool, "budi@weh.id", "Weh Dive").await;

    let replaced = invite(&pool, owner.cookie()).await;
    let current = invite(&pool, owner.cookie()).await;
    let res = join(&pool, &replaced, "ani@weh.id").await;
    assert_eq!(res.status, StatusCode::GONE);

    sqlx::query("UPDATE operators SET invite_expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
    let res = join(&pool, &current, "ani@weh.id").await;
    assert_eq!(res.status, StatusCode::GONE);
}

#[sqlx::test]
async fn only_owner_can_invite(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let owner = register(&pool, "budi@weh.id", "Weh Dive").await;
    let token = invite(&pool, owner.cookie()).await;
    let admin = join(&pool, &token, "ani@weh.id").await;

    let res = call(&pool, "POST", "/api/invitations", admin.cookie(), Value::Null).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = call(&pool, "POST", "/api/invitations", "", Value::Null).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
}
