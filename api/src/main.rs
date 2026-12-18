use sqlx::PgPool;

#[tokio::main]
async fn main() {
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL wajib diisi");
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
    let static_dir = std::env::var("STATIC_DIR").unwrap_or_else(|_| "../web/dist".into());

    let pool = PgPool::connect(&database_url).await.expect("gagal konek ke Postgres");
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.expect("port sudah dipakai");
    println!("seashift mendengarkan di :{port}");
    axum::serve(listener, seashift::app(pool, &static_dir)).await.expect("port sudah dipakai");
}
