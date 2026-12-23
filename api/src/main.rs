use sqlx::PgPool;

#[tokio::main]
async fn main() {
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL wajib diisi");
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());

    let pool = PgPool::connect(&database_url).await.expect("gagal konek ke Postgres");
    sqlx::migrate!().run(&pool).await.expect("gagal migrasi skema");
    seashift::session::migrate(&pool).await.expect("gagal migrasi tabel sesi");

    let hc_bmkg_url = std::env::var("HC_BMKG_URL")
        .ok()
        .filter(|v| !v.trim().is_empty());
    tokio::spawn(seashift::triggers::run_poller(
        pool.clone(),
        seashift::weather::BmkgSource,
        seashift::triggers::POLL_INTERVAL,
        hc_bmkg_url,
    ));

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.expect("port sudah dipakai");
    println!("seashift mendengarkan di :{port}");
    axum::serve(listener, seashift::app(pool)).await.expect("port sudah dipakai");
}
