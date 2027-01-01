use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{Method, Request, StatusCode, header},
};
use chrono::{DateTime, TimeZone, Utc};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

async fn post_auth(app: &axum::Router, path: &str, ip: &str, body: Value) -> (StatusCode, Value, bool) {
    let req = Request::builder()
        .method("POST")
        .uri(path)
        .header("x-forwarded-for", ip)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let has_retry_after = res.headers().contains_key(header::RETRY_AFTER);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json, has_retry_after)
}

#[sqlx::test]
async fn auth_endpoints_enforce_per_ip_rate_limit_independently(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let app = seashift::app(pool);

    for (idx, (path, body)) in [
        ("/api/auth/login", json!({"email": "bad"})),
        ("/api/auth/register", json!({"email": "bad"})),
        ("/api/auth/join", json!({"email": "bad"})),
        ("/api/auth/demo-login", Value::Null),
    ]
    .into_iter()
    .enumerate()
    {
        let ip = format!("198.51.100.{}", idx + 1);
        for _ in 0..seashift::AUTH_RATE_LIMIT {
            let (status, _, _) = post_auth(&app, path, &ip, body.clone()).await;
            assert_ne!(
                status,
                StatusCode::TOO_MANY_REQUESTS,
                "{path} tidak boleh 429 sebelum batas tercapai"
            );
        }
        let (status, reply, has_retry_after) = post_auth(&app, path, &ip, body.clone()).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{path}: {reply}");
        assert_eq!(reply["error"]["code"], "rate_limited");
        assert!(has_retry_after, "{path} harus menyertakan header Retry-After");

        // IP lain tetap boleh mengakses endpoint yang sama.
        let other_ip = format!("203.0.113.{}", idx + 1);
        let (other_status, _, _) = post_auth(&app, path, &other_ip, body).await;
        assert_ne!(
            other_status,
            StatusCode::TOO_MANY_REQUESTS,
            "rate limit tidak boleh memblokir IP lain untuk {path}"
        );
    }

    // Koneksi langsung dari IP publik tidak bisa memalsukan X-Forwarded-For untuk melewati rate limit.
    let direct_peer = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 99)), 40000);
    for i in 0..seashift::AUTH_RATE_LIMIT {
        let mut req = Request::builder()
            .method("POST")
            .uri("/api/auth/login")
            .header("x-forwarded-for", format!("203.0.113.{}", (i % 200) + 1))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"email":"bad"}"#))
            .unwrap();
        req.extensions_mut().insert(ConnectInfo(direct_peer));
        let res = app.clone().oneshot(req).await.unwrap();
        assert_ne!(res.status(), StatusCode::TOO_MANY_REQUESTS);
    }
    let mut blocked = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("x-forwarded-for", "203.0.113.250")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"email":"bad"}"#))
        .unwrap();
    blocked.extensions_mut().insert(ConnectInfo(direct_peer));
    assert_eq!(
        app.clone().oneshot(blocked).await.unwrap().status(),
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[test]
fn security_audit_records_structured_events_with_timestamp_and_no_secrets() {
    let now = Utc.with_ymd_and_hms(2027, 1, 1, 12, 0, 0).unwrap();
    let ip = IpAddr::V4(Ipv4Addr::new(198, 51, 100, 9));

    let cases = [
        (Method::POST, "/api/auth/login", StatusCode::UNAUTHORIZED, "warn", "auth.login_failed"),
        (Method::GET, "/api/cases", StatusCode::UNAUTHORIZED, "warn", "auth.unauthorized"),
        (Method::POST, "/api/cases/{id}/approve", StatusCode::FORBIDDEN, "warn", "auth.forbidden"),
        (Method::POST, "/api/auth/login", StatusCode::TOO_MANY_REQUESTS, "warn", "security.rate_limited"),
        (Method::PUT, "/api/me/email", StatusCode::OK, "info", "credential.email_changed"),
        (Method::PUT, "/api/me/password", StatusCode::NO_CONTENT, "info", "credential.password_changed"),
        (Method::POST, "/api/cases/{id}/approve", StatusCode::OK, "info", "case.approved"),
        (Method::POST, "/api/cases/{id}/reject", StatusCode::OK, "info", "case.rejected"),
    ];

    for (method, path, status, expected_level, expected_event) in cases {
        let record = seashift::security_audit_record(now, &method, path, status, ip)
            .unwrap_or_else(|| panic!("harus mencatat event untuk {method} {path} {status}"));
        let ts = record["ts"].as_str().expect("ts harus string RFC 3339");
        assert!(DateTime::parse_from_rfc3339(ts).is_ok());
        assert_eq!(record["level"], expected_level);
        assert_eq!(record["event"], expected_event);
        assert_eq!(record["method"], method.as_str());
        assert_eq!(record["path"], path);
        assert_eq!(record["status"], status.as_u16());
        assert_eq!(record["client_ip"], "198.51.100.9");
        let keys: std::collections::BTreeSet<&str> = record
            .as_object()
            .expect("audit record harus JSON object")
            .keys()
            .map(String::as_str)
            .collect();
        let expected_keys: std::collections::BTreeSet<&str> =
            ["ts", "level", "event", "method", "path", "status", "client_ip"]
                .into_iter()
                .collect();
        assert_eq!(keys, expected_keys);
    }

    assert!(seashift::security_audit_record(now, &Method::GET, "/api/cases", StatusCode::OK, ip).is_none());
}

#[sqlx::test]
async fn session_cleanup_deletes_only_expired_rows(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO tower_sessions.session (id, data, expiry_date)
         VALUES
           ('expired-1', '\\x00'::bytea, now() - interval '1 hour'),
           ('active-1', '\\x00'::bytea, now() + interval '1 hour')",
    )
    .execute(&pool)
    .await
    .unwrap();

    seashift::session::delete_expired(&pool).await.unwrap();

    let remaining: Vec<String> =
        sqlx::query_scalar("SELECT id FROM tower_sessions.session ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(remaining, vec!["active-1".to_string()]);
}
