use axum::{Router, extract::State, http::StatusCode, routing::get};
use sqlx::PgPool;
use tower_http::services::{ServeDir, ServeFile};

pub fn app(pool: PgPool, static_dir: &str) -> Router {
    // Rute SPA yang tidak cocok file statis jatuh ke index.html agar router React yang menangani.
    let spa = ServeDir::new(static_dir).fallback(ServeFile::new(format!("{static_dir}/index.html")));
    Router::new()
        .route("/health", get(health))
        .with_state(pool)
        .fallback_service(spa)
}

async fn health(State(pool): State<PgPool>) -> StatusCode {
    match sqlx::query("SELECT 1").execute(&pool).await {
        Ok(_) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}
