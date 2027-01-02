use std::{net::SocketAddr, sync::Arc};

use object_store::ObjectStore;
use sqlx::PgPool;

fn parse_dotenv_line(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let body = trimmed
        .strip_prefix("export ")
        .map(str::trim_start)
        .unwrap_or(trimmed);
    let (raw_key, raw_val) = body.split_once('=')?;
    let key = raw_key.trim();
    if key.is_empty() {
        return None;
    }
    let val = raw_val.trim();
    let val = val
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| val.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(val);
    Some((key, val))
}

fn load_dotenv() {
    let Some(content) = [".env", "../.env"]
        .into_iter()
        .find_map(|p| std::fs::read_to_string(p).ok())
    else {
        return;
    };
    for line in content.lines() {
        if let Some((key, val)) = parse_dotenv_line(line)
            && std::env::var_os(key).is_none()
        {
            // SAFETY: dipanggil di awal main() sebelum thread Tokio dibuat.
            unsafe { std::env::set_var(key, val) };
        }
    }
}

fn main() {
    load_dotenv();
    tokio::runtime::Runtime::new()
        .expect("gagal membuat runtime Tokio")
        .block_on(serve());
}

async fn serve() {
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL wajib diisi");
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());

    let pool = PgPool::connect(&database_url).await.expect("gagal konek ke Postgres");
    sqlx::migrate!().run(&pool).await.expect("gagal migrasi skema");
    seashift::session::migrate(&pool).await.expect("gagal migrasi tabel sesi");

    if std::env::args().nth(1).as_deref() == Some("seed") {
        return seed(&pool).await;
    }

    // Hub yang sama dipakai agen, worker tenggat, dan server agar semua event sampai ke browser.
    let trace_hub = seashift::agent::trace::TraceHub::new();
    let llm = match seashift::agent::llm::DeepSeekClient::from_env() {
        Some(client) => Some(seashift::agent::llm::SharedLlm::new(client)),
        None => {
            eprintln!("peringatan: LLM_API_KEY belum diisi; agen AI tidak berjalan otomatis");
            None
        }
    };
    let notice_store: Option<Arc<dyn ObjectStore>> = match seashift::storage::garage_from_env() {
        Ok(store) => Some(Arc::new(store)),
        Err(err) => {
            eprintln!("peringatan: Garage belum dikonfigurasi ({err}); unggah Maklumat dinonaktifkan");
            None
        }
    };
    let runner = seashift::agent::runner::CaseRunner::new(pool.clone(), llm, trace_hub.clone());
    match runner.resume_interrupted().await {
        Ok(0) => {}
        Ok(n) => println!("melanjutkan {n} Kasus yang terputus"),
        Err(err) => eprintln!("gagal memuat Kasus yang terputus: {err}"),
    }

    let hc_bmkg_url = env_nonempty("HC_BMKG_URL");
    tokio::spawn(seashift::triggers::run_poller(
        pool.clone(),
        seashift::weather::BmkgSource,
        seashift::triggers::POLL_INTERVAL,
        hc_bmkg_url,
        runner.clone(),
        Arc::new(seashift::clock::SystemClock),
    ));

    tokio::spawn(seashift::options::deadline::run_worker(
        pool.clone(),
        trace_hub.clone(),
        Arc::new(seashift::clock::SystemClock),
        seashift::options::deadline::CHECK_INTERVAL,
    ));

    tokio::spawn(seashift::session::run_cleanup(
        pool.clone(),
        seashift::session::CLEANUP_INTERVAL,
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
    let app = seashift::app_with_services(
        pool,
        trace_hub,
        seashift::auth::google::GoogleOAuthConfig::from_env(),
        runner,
        notice_store,
    );
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .expect("port sudah dipakai");
}

fn env_nonempty(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// `seashift seed`: isi ulang keempat Operator seed, lalu keluar.
async fn seed(pool: &PgPool) {
    use seashift::seed::{DEMO, DEMO_SERIBU, SABANG, reset_operator};

    let demo_password = env_nonempty("DEMO_PASSWORD").expect("DEMO_PASSWORD wajib diisi");
    let sabang_password = env_nonempty("SEED_PASSWORD").expect("SEED_PASSWORD wajib diisi");
    let now = chrono::Utc::now();
    for operator in [&DEMO, &DEMO_SERIBU] {
        reset_operator(pool, operator, &demo_password, now).await.expect("gagal seed Operator demo");
    }
    for operator in &SABANG {
        reset_operator(pool, operator, &sabang_password, now).await.expect("gagal seed Operator Sabang");
    }
    println!("seed selesai: 2 Operator demo dan {} Operator Sabang", SABANG.len());
}

#[cfg(test)]
mod tests {
    use super::parse_dotenv_line;

    #[test]
    fn parses_dotenv_lines() {
        assert_eq!(parse_dotenv_line("# komentar"), None);
        assert_eq!(parse_dotenv_line("   "), None);
        assert_eq!(parse_dotenv_line("PORT=8080"), Some(("PORT", "8080")));
        assert_eq!(parse_dotenv_line("HC_BMKG_URL="), Some(("HC_BMKG_URL", "")));
        assert_eq!(
            parse_dotenv_line("export DATABASE_URL=\"postgres://u:p@localhost/db?sslmode=disable\""),
            Some(("DATABASE_URL", "postgres://u:p@localhost/db?sslmode=disable"))
        );
        assert_eq!(parse_dotenv_line("KEY='val'"), Some(("KEY", "val")));
    }
}
