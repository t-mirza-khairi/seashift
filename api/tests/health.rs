use axum::{body::Body, http::{Request, StatusCode}};
use sqlx::PgPool;
use tower::ServiceExt;

// Contoh harness: sqlx::test membuat database Postgres baru per tes dari DATABASE_URL.
#[sqlx::test]
async fn health_reports_ok_when_db_reachable(pool: PgPool) {
    let res = seashift::app(pool, "../web/dist")
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}
