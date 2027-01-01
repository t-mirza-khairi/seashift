#[allow(dead_code)]
mod common;

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{HeaderMap, Request, StatusCode, header},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use http_body_util::BodyExt;
use seashift::auth::google::GoogleOAuthConfig;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, types::Uuid};
use tokio::net::TcpListener;
use tower::ServiceExt;

#[derive(Clone)]
struct MockGoogle {
    userinfo: Arc<Mutex<Value>>,
    expected_code: String,
    expected_client_id: String,
    expected_client_secret: String,
    expected_redirect_uri: String,
    expected_challenge: Arc<Mutex<Option<String>>>,
    token_hits: Arc<AtomicUsize>,
}

impl MockGoogle {
    async fn spawn(userinfo: Value) -> (String, Self) {
        let state = Self {
            userinfo: Arc::new(Mutex::new(userinfo)),
            expected_code: "mock-code".into(),
            expected_client_id: "client-id".into(),
            expected_client_secret: "client-secret".into(),
            expected_redirect_uri: "http://localhost:8080/api/auth/google/callback".into(),
            expected_challenge: Arc::new(Mutex::new(None)),
            token_hits: Arc::new(AtomicUsize::new(0)),
        };
        let router = Router::new()
            .route("/token", post(mock_token))
            .route("/userinfo", get(mock_userinfo))
            .with_state(state.clone());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        (format!("http://{addr}"), state)
    }

    fn set_userinfo(&self, userinfo: Value) {
        *self.userinfo.lock().unwrap() = userinfo;
    }

    fn set_expected_challenge(&self, challenge: String) {
        *self.expected_challenge.lock().unwrap() = Some(challenge);
    }

    fn token_hits(&self) -> usize {
        self.token_hits.load(Ordering::SeqCst)
    }

    fn config(&self, base_url: &str) -> GoogleOAuthConfig {
        GoogleOAuthConfig {
            client_id: self.expected_client_id.clone(),
            client_secret: self.expected_client_secret.clone(),
            redirect_uri: self.expected_redirect_uri.clone(),
            auth_url: format!("{base_url}/authorize"),
            token_url: format!("{base_url}/token"),
            userinfo_url: format!("{base_url}/userinfo"),
            app_url: "http://localhost:5173".into(),
        }
    }
}

async fn mock_token(
    State(mock): State<MockGoogle>,
    body: String,
) -> (StatusCode, Json<Value>) {
    mock.token_hits.fetch_add(1, Ordering::SeqCst);
    let form = parse_pairs(&body);

    let ok_grant = form.get("grant_type").map(String::as_str) == Some("authorization_code");
    let ok_code = form.get("code").map(String::as_str) == Some(mock.expected_code.as_str());
    let ok_id = form.get("client_id").map(String::as_str) == Some(mock.expected_client_id.as_str());
    let ok_secret =
        form.get("client_secret").map(String::as_str) == Some(mock.expected_client_secret.as_str());
    let ok_redirect =
        form.get("redirect_uri").map(String::as_str) == Some(mock.expected_redirect_uri.as_str());
    let ok_pkce = match (
        mock.expected_challenge.lock().unwrap().as_deref(),
        form.get("code_verifier").map(String::as_str),
    ) {
        (Some(expected), Some(verifier)) => {
            let actual = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
            actual == expected
        }
        (None, Some(_)) => true,
        _ => false,
    };

    if !(ok_grant && ok_code && ok_id && ok_secret && ok_redirect && ok_pkce) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "invalid_grant"})),
        );
    }

    (
        StatusCode::OK,
        Json(json!({"access_token": "mock-access-token", "token_type": "Bearer"})),
    )
}

async fn mock_userinfo(
    State(mock): State<MockGoogle>,
    headers: HeaderMap,
) -> (StatusCode, Json<Value>) {
    let auth = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    if auth != Some("Bearer mock-access-token") {
        return (StatusCode::UNAUTHORIZED, Json(json!({"error": "unauthorized"})));
    }
    let body = mock.userinfo.lock().unwrap().clone();
    (StatusCode::OK, Json(body))
}

struct OAuthReply {
    status: StatusCode,
    location: Option<String>,
    set_cookie: Option<String>,
    body: Value,
}

impl OAuthReply {
    fn cookie(&self) -> &str {
        let header = self.set_cookie.as_deref().expect("harus ada Set-Cookie");
        header.split(';').next().unwrap()
    }
}

async fn send_oauth(
    pool: &PgPool,
    config: Option<GoogleOAuthConfig>,
    uri: &str,
    cookie: &str,
) -> OAuthReply {
    let mut builder = Request::get(uri);
    if !cookie.is_empty() {
        builder = builder.header(header::COOKIE, cookie);
    }
    let req = builder.body(Body::empty()).unwrap();
    let res = seashift::app_with_google_oauth(pool.clone(), config)
        .oneshot(req)
        .await
        .unwrap();
    let status = res.status();
    let location = res
        .headers()
        .get(header::LOCATION)
        .map(|v| v.to_str().unwrap().to_string());
    let set_cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().to_string());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    OAuthReply {
        status,
        location,
        set_cookie,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}

async fn start_oauth(
    pool: &PgPool,
    config: &GoogleOAuthConfig,
    mock: &MockGoogle,
) -> (String, String) {
    let res = send_oauth(pool, Some(config.clone()), "/api/auth/google", "").await;
    assert_eq!(res.status, StatusCode::FOUND);
    let set_cookie = res.set_cookie.as_deref().unwrap();
    assert!(set_cookie.contains("HttpOnly"));
    let location = res.location.as_deref().unwrap();
    let (_, query) = location.split_once('?').expect("redirect harus punya query");
    let params = parse_pairs(query);
    assert_eq!(params.get("response_type").map(String::as_str), Some("code"));
    assert_eq!(
        params.get("code_challenge_method").map(String::as_str),
        Some("S256")
    );
    assert_eq!(
        params.get("client_id").map(String::as_str),
        Some(config.client_id.as_str())
    );
    assert_eq!(
        params.get("redirect_uri").map(String::as_str),
        Some(config.redirect_uri.as_str())
    );
    let state = params.get("state").expect("state wajib ada").clone();
    let challenge = params
        .get("code_challenge")
        .expect("code_challenge wajib ada")
        .clone();
    mock.set_expected_challenge(challenge);
    (res.cookie().to_string(), state)
}

fn parse_pairs(input: &str) -> HashMap<String, String> {
    input
        .split('&')
        .filter(|part| !part.is_empty())
        .filter_map(|part| {
            let (k, v) = part.split_once('=')?;
            Some((percent_decode(k), percent_decode(v)))
        })
        .collect()
}

/// Alamat dibandingkan utuh agar data tambahan atau domain lain membuat test gagal.
fn assert_login_error(reply: &OAuthReply, code: &str) {
    assert_eq!(reply.status, StatusCode::FOUND);
    let expected = format!("http://localhost:5173/masuk?error={code}");
    assert_eq!(reply.location.as_deref(), Some(expected.as_str()));
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap();
                out.push(u8::from_str_radix(hex, 16).unwrap());
                i += 3;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap()
}

#[sqlx::test]
async fn google_oauth_unconfigured_returns_503(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();

    let start = send_oauth(&pool, None, "/api/auth/google", "").await;
    assert_eq!(start.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(start.body["error"]["code"], "oauth_not_configured");

    let cb = send_oauth(&pool, None, "/api/auth/google/callback?code=x&state=y", "").await;
    assert_eq!(cb.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(cb.body["error"]["code"], "oauth_not_configured");
}

#[sqlx::test]
async fn google_oauth_register_creates_operator_policy_owner_and_rotates_session(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let (base_url, mock) = MockGoogle::spawn(json!({
        "sub": "google-sub-123",
        "email": "Budi@Weh.id",
        "email_verified": true,
        "name": "Weh Dive"
    }))
    .await;
    let config = mock.config(&base_url);

    let (initial_cookie, state) = start_oauth(&pool, &config, &mock).await;
    let cb = send_oauth(
        &pool,
        Some(config),
        &format!("/api/auth/google/callback?code=mock-code&state={state}"),
        &initial_cookie,
    )
    .await;

    assert_eq!(cb.status, StatusCode::FOUND);
    assert_eq!(cb.location.as_deref(), Some("http://localhost:5173/dashboard"));
    assert!(cb.set_cookie.as_deref().unwrap().contains("HttpOnly"));
    let session_cookie = cb.cookie();
    assert_ne!(session_cookie, initial_cookie, "ID sesi wajib diganti (cycle_id)");

    let old_me = common::call(&pool, "GET", "/api/me", &initial_cookie, Value::Null).await;
    assert_eq!(old_me.status, StatusCode::UNAUTHORIZED);

    let me = common::call(&pool, "GET", "/api/me", session_cookie, Value::Null).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["user"]["email"], "budi@weh.id");
    assert_eq!(me.body["user"]["role"], "owner");
    assert_eq!(me.body["operator"]["name"], "Weh Dive");

    let policy =
        common::call(&pool, "GET", "/api/cancellation-policy", session_cookie, Value::Null).await;
    assert_eq!(policy.status, StatusCode::OK);

    let case = common::seed_case(&pool, "budi@weh.id").await;
    let sse = Request::get(format!("/api/cases/{}/events", case.case_id))
        .header(header::COOKIE, session_cookie)
        .body(Body::empty())
        .unwrap();
    let sse = seashift::app(pool.clone()).oneshot(sse).await.unwrap();
    assert_eq!(sse.status(), StatusCode::OK);

    let stored: (Option<String>, Option<String>) =
        sqlx::query_as("SELECT password_hash, google_sub FROM users WHERE email = 'budi@weh.id'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored, (None, Some("google-sub-123".into())));
}

/// Satu putaran login Google penuh: start lalu callback.
async fn google_login(pool: &PgPool, config: &GoogleOAuthConfig, mock: &MockGoogle) -> OAuthReply {
    let (cookie, state) = start_oauth(pool, config, mock).await;
    let uri = format!("/api/auth/google/callback?code=mock-code&state={state}");
    send_oauth(pool, Some(config.clone()), &uri, &cookie).await
}

#[sqlx::test]
async fn google_login_never_links_to_an_existing_password_account(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    // Penyerang lebih dulu mendaftarkan email korban dengan kata sandi miliknya.
    let attacker = common::register(&pool, "budi@weh.id", "Weh Dive").await;
    assert_eq!(attacker.status, StatusCode::CREATED);
    let (base_url, mock) = MockGoogle::spawn(json!({
        "sub": "google-sub-korban",
        "email": "BUDI@weh.id",
        "email_verified": true,
        "name": "Budi"
    }))
    .await;

    let res = google_login(&pool, &mock.config(&base_url), &mock).await;
    assert_login_error(&res, "account_conflict");

    let subs: Vec<Option<String>> = sqlx::query_scalar("SELECT google_sub FROM users")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(subs, [None]);
    // Operator yang sempat dibuat di transaksi callback harus ikut batal.
    let operators: i64 = sqlx::query_scalar("SELECT count(*) FROM operators")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(operators, 1);
}

#[sqlx::test]
async fn google_login_reuses_account_by_sub_and_rejects_another_sub(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let (base_url, mock) = MockGoogle::spawn(json!({
        "sub": "google-sub-1",
        "email": "budi@weh.id",
        "email_verified": true,
        "name": "Weh Dive"
    }))
    .await;
    let config = mock.config(&base_url);
    let first = google_login(&pool, &config, &mock).await;
    assert_eq!(first.status, StatusCode::FOUND);
    let first_me = common::call(&pool, "GET", "/api/me", first.cookie(), Value::Null).await;

    // Akun dikenali lewat google_sub walau email Google berubah.
    mock.set_userinfo(json!({
        "sub": "google-sub-1",
        "email": "budi-baru@weh.id",
        "email_verified": true,
        "name": "Budi"
    }));
    let again = google_login(&pool, &config, &mock).await;
    assert_eq!(again.status, StatusCode::FOUND);
    let again_me = common::call(&pool, "GET", "/api/me", again.cookie(), Value::Null).await;
    assert_eq!(again_me.body, first_me.body);

    mock.set_userinfo(json!({
        "sub": "google-sub-lain",
        "email": "budi@weh.id",
        "email_verified": true,
        "name": "Penyerang"
    }));
    let other = google_login(&pool, &config, &mock).await;
    assert_login_error(&other, "account_conflict");
}

#[sqlx::test]
async fn google_oauth_rejects_missing_mismatched_and_replayed_state(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let (base_url, mock) = MockGoogle::spawn(json!({
        "sub": "google-sub-1",
        "email": "budi@weh.id",
        "email_verified": true,
        "name": "Weh Dive"
    }))
    .await;
    let config = mock.config(&base_url);

    let no_cookie = send_oauth(
        &pool,
        Some(config.clone()),
        "/api/auth/google/callback?code=mock-code&state=abc",
        "",
    )
    .await;
    assert_login_error(&no_cookie, "invalid_state");

    let (cookie, state) = start_oauth(&pool, &config, &mock).await;
    let mismatch = send_oauth(
        &pool,
        Some(config.clone()),
        "/api/auth/google/callback?code=mock-code&state=salah",
        &cookie,
    )
    .await;
    assert_login_error(&mismatch, "invalid_state");

    // State sudah hangus saat callback gagal, sehingga pemakaian ulang ditolak.
    let replay = send_oauth(
        &pool,
        Some(config.clone()),
        &format!("/api/auth/google/callback?code=mock-code&state={state}"),
        &cookie,
    )
    .await;
    assert_login_error(&replay, "invalid_state");

    let (cookie_cancel, state_cancel) = start_oauth(&pool, &config, &mock).await;
    let cancelled = send_oauth(
        &pool,
        Some(config),
        &format!("/api/auth/google/callback?error=access_denied&state={state_cancel}"),
        &cookie_cancel,
    )
    .await;
    assert_login_error(&cancelled, "oauth_error");
    assert_eq!(mock.token_hits(), 0);
}

#[sqlx::test]
async fn google_callback_hides_other_failures_and_ignores_query_target(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let (base_url, mock) = MockGoogle::spawn(json!({})).await;
    let config = mock.config(&base_url);
    let (cookie, state) = start_oauth(&pool, &config, &mock).await;
    let uri = format!(
        "/api/auth/google/callback?code=salah&state={state}&app_url=https://jahat.example&email=budi@weh.id"
    );

    let reply = send_oauth(&pool, Some(config), &uri, &cookie).await;

    assert_login_error(&reply, "oauth_error");
    assert_eq!(mock.token_hits(), 1);
}

#[sqlx::test]
async fn google_oauth_rejects_unverified_email(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let (base_url, mock) = MockGoogle::spawn(json!({
        "sub": "google-sub-unverified",
        "email": "belum@weh.id",
        "email_verified": false,
        "name": "Belum Verif"
    }))
    .await;
    let config = mock.config(&base_url);

    let (cookie, state) = start_oauth(&pool, &config, &mock).await;
    let cb = send_oauth(
        &pool,
        Some(config),
        &format!("/api/auth/google/callback?code=mock-code&state={state}"),
        &cookie,
    )
    .await;

    assert_login_error(&cb, "email_unverified");

    let user_count: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(user_count, 0);

    let me = common::call(&pool, "GET", "/api/me", &cookie, Value::Null).await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn password_login_on_google_only_account_returns_401_without_500(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let operator_id: Uuid =
        sqlx::query_scalar("INSERT INTO operators (name) VALUES ('Weh Dive') RETURNING id")
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query(
        "INSERT INTO users (operator_id, email, password_hash, google_sub, role)
         VALUES ($1, 'google@weh.id', NULL, 'google-only-sub', 'owner')",
    )
    .bind(operator_id)
    .execute(&pool)
    .await
    .unwrap();

    let google_account = common::call(
        &pool,
        "POST",
        "/api/auth/login",
        "",
        json!({"email": "google@weh.id", "password": "apa saja"}),
    )
    .await;
    let unknown = common::call(
        &pool,
        "POST",
        "/api/auth/login",
        "",
        json!({"email": "tidak-ada@weh.id", "password": "apa saja"}),
    )
    .await;

    assert_eq!(google_account.status, StatusCode::UNAUTHORIZED);
    assert_eq!(google_account.body["error"]["code"], "invalid_credentials");
    assert_eq!(google_account.body, unknown.body);
    assert!(google_account.set_cookie.is_none());
}

#[sqlx::test]
async fn users_schema_enforces_auth_method_and_unique_google_sub(pool: PgPool) {
    let operator_id: Uuid =
        sqlx::query_scalar("INSERT INTO operators (name) VALUES ('Weh Dive') RETURNING id")
            .fetch_one(&pool)
            .await
            .unwrap();

    let missing_both = sqlx::query(
        "INSERT INTO users (operator_id, email, password_hash, google_sub, role)
         VALUES ($1, 'kosong@weh.id', NULL, NULL, 'owner')",
    )
    .bind(operator_id)
    .execute(&pool)
    .await;
    assert!(missing_both.is_err(), "CHECK wajib menolak user tanpa password dan google_sub");

    sqlx::query(
        "INSERT INTO users (operator_id, email, password_hash, google_sub, role)
         VALUES ($1, 'satu@weh.id', NULL, 'sub-sama', 'owner')",
    )
    .bind(operator_id)
    .execute(&pool)
    .await
    .unwrap();

    let duplicate_sub = sqlx::query(
        "INSERT INTO users (operator_id, email, password_hash, google_sub, role)
         VALUES ($1, 'dua@weh.id', NULL, 'sub-sama', 'owner')",
    )
    .bind(operator_id)
    .execute(&pool)
    .await;
    assert!(duplicate_sub.is_err(), "UNIQUE wajib menolak google_sub ganda");
}
