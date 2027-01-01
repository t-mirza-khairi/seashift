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
    let case = common::seed_case(&pool, "budi@weh.id").await;
    let sse = Request::get(format!("/api/cases/{}/events", case.case_id))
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

#[sqlx::test]
async fn demo_operators_cannot_invite(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    for seed in [&seashift::seed::DEMO, &seashift::seed::DEMO_SERIBU] {
        seashift::seed::reset_operator(&pool, seed, "rahasia123", chrono::Utc::now())
            .await
            .unwrap();
        let owner = login(&pool, seed.owner_email, "rahasia123").await;

        let res = call(&pool, "POST", "/api/invitations", owner.cookie(), Value::Null).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN);
        assert_eq!(res.body["error"]["code"], "demo_readonly");

        let token: Option<String> =
            sqlx::query_scalar("SELECT invite_token_hash FROM operators WHERE id = $1")
                .bind(seed.id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(token, None);
    }
}

#[sqlx::test]
async fn demo_operator_can_switch_between_owner_and_admin_ops(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    seashift::seed::reset_operator(&pool, &seashift::seed::DEMO, "rahasia123", chrono::Utc::now())
        .await
        .unwrap();

    let owner = login(&pool, seashift::seed::DEMO.owner_email, "rahasia123").await;
    assert_eq!(owner.status, StatusCode::OK);
    assert_eq!(owner.body["operator"]["is_demo"], true);

    let as_admin = call(
        &pool,
        "POST",
        "/api/auth/demo-switch",
        owner.cookie(),
        json!({"role": "admin_ops"}),
    )
    .await;
    assert_eq!(as_admin.status, StatusCode::OK);
    assert_eq!(as_admin.body["user"]["role"], "admin_ops");
    assert_eq!(as_admin.body["user"]["email"], seashift::seed::DEMO.admin_email);
    assert_eq!(as_admin.body["operator"]["is_demo"], true);
    let admin_cookie = as_admin.cookie();

    let me = call(&pool, "GET", "/api/me", admin_cookie, Value::Null).await;
    assert_eq!(me.body["user"]["role"], "admin_ops");
    let forbidden = call(&pool, "POST", "/api/invitations", admin_cookie, Value::Null).await;
    assert_eq!(forbidden.status, StatusCode::FORBIDDEN);

    let back_to_owner = call(
        &pool,
        "POST",
        "/api/auth/demo-switch",
        admin_cookie,
        json!({"role": "owner"}),
    )
    .await;
    assert_eq!(back_to_owner.status, StatusCode::OK);
    assert_eq!(back_to_owner.body["user"]["role"], "owner");
    assert_eq!(back_to_owner.body["user"]["email"], seashift::seed::DEMO.owner_email);

    let allowed = call(
        &pool,
        "POST",
        "/api/invitations",
        back_to_owner.cookie(),
        Value::Null,
    )
    .await;
    // Admin Ops ditolak `owner_only`; kode ini membuktikan perannya sudah kembali Owner.
    assert_eq!(allowed.body["error"]["code"], "demo_readonly");

    let invalid = call(
        &pool,
        "POST",
        "/api/auth/demo-switch",
        back_to_owner.cookie(),
        json!({"role": "peserta"}),
    )
    .await;
    assert_eq!(invalid.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(invalid.body["error"]["code"], "invalid_input");
}

#[sqlx::test]
async fn demo_switch_is_forbidden_for_other_operators_and_anonymous(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    seashift::seed::reset_operator(&pool, &seashift::seed::DEMO, "rahasia123", chrono::Utc::now())
        .await
        .unwrap();

    let owner = register(&pool, "budi@weh.id", "Weh Dive").await;
    assert_eq!(owner.body["operator"]["is_demo"], false);
    let token = invite(&pool, owner.cookie()).await;
    let admin = join(&pool, &token, "ani@weh.id").await;
    assert_eq!(admin.body["operator"]["is_demo"], false);

    let owner_switch = call(
        &pool,
        "POST",
        "/api/auth/demo-switch",
        owner.cookie(),
        json!({"role": "admin_ops"}),
    )
    .await;
    assert_eq!(owner_switch.status, StatusCode::FORBIDDEN);
    assert_eq!(owner_switch.body["error"]["code"], "demo_only");
    assert!(owner_switch.set_cookie.is_none());

    let admin_escalate = call(
        &pool,
        "POST",
        "/api/auth/demo-switch",
        admin.cookie(),
        json!({"role": "owner"}),
    )
    .await;
    assert_eq!(admin_escalate.status, StatusCode::FORBIDDEN);
    assert_eq!(admin_escalate.body["error"]["code"], "demo_only");
    assert!(admin_escalate.set_cookie.is_none());

    let still_admin = call(&pool, "GET", "/api/me", admin.cookie(), Value::Null).await;
    assert_eq!(still_admin.body["user"]["role"], "admin_ops");
    assert_eq!(still_admin.body["operator"]["name"], "Weh Dive");

    let anon = call(
        &pool,
        "POST",
        "/api/auth/demo-switch",
        "",
        json!({"role": "owner"}),
    )
    .await;
    assert_eq!(anon.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn deleted_demo_user_cannot_escalate_via_demo_switch(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    seashift::seed::reset_operator(&pool, &seashift::seed::DEMO, "rahasia123", chrono::Utc::now())
        .await
        .unwrap();

    let temp_admin = login(&pool, seashift::seed::DEMO.admin_email, "rahasia123").await;
    sqlx::query("DELETE FROM users WHERE email = $1")
        .bind(seashift::seed::DEMO.admin_email)
        .execute(&pool)
        .await
        .unwrap();

    let res = call(
        &pool,
        "POST",
        "/api/auth/demo-switch",
        temp_admin.cookie(),
        json!({"role": "owner"}),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert!(res.set_cookie.is_none());
}

#[sqlx::test]
async fn demo_login_opens_demo_owner_session_without_credentials(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    seashift::seed::reset_operator(&pool, &seashift::seed::DEMO, "rahasia123", chrono::Utc::now())
        .await
        .unwrap();

    let res = call(&pool, "POST", "/api/auth/demo-login", "", Value::Null).await;
    assert_eq!(res.status, StatusCode::OK);

    let me = call(&pool, "GET", "/api/me", res.cookie(), Value::Null).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["user"]["email"], seashift::seed::DEMO.owner_email);
    assert_eq!(me.body["user"]["role"], "owner");
    assert_eq!(me.body["operator"]["is_demo"], true);
}

#[sqlx::test]
async fn demo_login_without_demo_account_returns_not_found(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();

    let res = call(&pool, "POST", "/api/auth/demo-login", "", Value::Null).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.body["error"]["code"], "demo_account_missing");
    assert!(res.set_cookie.is_none());
}
