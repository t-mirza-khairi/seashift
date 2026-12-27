use std::sync::Arc;

use sqlx::PgPool;

#[tokio::main]
async fn main() {
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL wajib diisi");
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());

    let pool = PgPool::connect(&database_url).await.expect("gagal konek ke Postgres");
    sqlx::migrate!().run(&pool).await.expect("gagal migrasi skema");
    seashift::session::migrate(&pool).await.expect("gagal migrasi tabel sesi");

    if std::env::args().nth(1).as_deref() == Some("seed") {
        return seed(&pool).await;
    }

    let hc_bmkg_url = env_nonempty("HC_BMKG_URL");
    tokio::spawn(seashift::triggers::run_poller(
        pool.clone(),
        seashift::weather::BmkgSource,
        seashift::triggers::POLL_INTERVAL,
        hc_bmkg_url,
    ));

    // Hub yang sama dipakai server, supaya status Selesai sampai ke browser.
    let trace_hub = seashift::trace::TraceHub::new();
    tokio::spawn(seashift::deadline::run_worker(
        pool.clone(),
        trace_hub.clone(),
        Arc::new(seashift::clock::SystemClock),
        seashift::deadline::CHECK_INTERVAL,
    ));

    // Tanpa DEMO_PASSWORD, Operator demo tidak dibuat dan tidak ada reset malam.
    if let Some(password) = env_nonempty("DEMO_PASSWORD") {
        tokio::spawn(seashift::seed::run_worker(
            pool.clone(),
            password,
            Arc::new(seashift::clock::SystemClock),
            seashift::seed::CHECK_INTERVAL,
        ));
    }

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.expect("port sudah dipakai");
    println!("seashift mendengarkan di :{port}");
    axum::serve(listener, seashift::app_with_hub(pool, trace_hub)).await.expect("port sudah dipakai");
}

fn env_nonempty(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// `seashift seed`: isi ulang ketiga Operator seed, lalu keluar.
async fn seed(pool: &PgPool) {
    use seashift::seed::{DEMO, SABANG, reset_operator};

    let demo_password = env_nonempty("DEMO_PASSWORD").expect("DEMO_PASSWORD wajib diisi");
    let sabang_password = env_nonempty("SEED_PASSWORD").expect("SEED_PASSWORD wajib diisi");
    let now = chrono::Utc::now();
    reset_operator(pool, &DEMO, &demo_password, now).await.expect("gagal seed Operator demo");
    for operator in &SABANG {
        reset_operator(pool, operator, &sabang_password, now).await.expect("gagal seed Operator Sabang");
    }
    println!("seed selesai: 1 Operator demo dan {} Operator Sabang", SABANG.len());
}
