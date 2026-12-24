use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

pub struct Reply {
    pub status: StatusCode,
    pub set_cookie: Option<String>,
    pub body: Value,
}

impl Reply {
    /// Bagian `session=<id>` dari Set-Cookie, seperti yang dikirim balik browser.
    pub fn cookie(&self) -> &str {
        let header = self.set_cookie.as_deref().expect("harus ada Set-Cookie");
        header.split(';').next().unwrap()
    }
}

pub async fn call(pool: &PgPool, method: &str, path: &str, cookie: &str, body: Value) -> Reply {
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    send(pool, req).await
}

pub async fn send(pool: &PgPool, req: Request<Body>) -> Reply {
    let res = seashift::app(pool.clone()).oneshot(req).await.unwrap();
    let status = res.status();
    let set_cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().to_string());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Reply {
        status,
        set_cookie,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}

pub async fn register(pool: &PgPool, email: &str, operator_name: &str) -> Reply {
    let body = json!({"email": email, "password": "rahasia123", "operator_name": operator_name});
    call(pool, "POST", "/api/auth/register", "", body).await
}

pub async fn invite(pool: &PgPool, cookie: &str) -> String {
    let res = call(pool, "POST", "/api/invitations", cookie, Value::Null).await;
    assert_eq!(res.status, StatusCode::CREATED);
    assert!(res.body["expires_at"].is_string());
    let url = res.body["url"].as_str().unwrap();
    let (_, token) = url.split_once("/join?token=").expect("tautan ke /join");
    token.to_string()
}

pub async fn join(pool: &PgPool, token: &str, email: &str) -> Reply {
    let body = json!({"token": token, "email": email, "password": "rahasia123"});
    call(pool, "POST", "/api/auth/join", "", body).await
}
