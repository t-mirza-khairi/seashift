#[allow(dead_code)]
mod common;

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
    routing::get,
};
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use seashift::cases::CaseStatus;
use seashift::clock::{FakeClock, SystemClock};
use seashift::agent::runner::CaseRunner;
use seashift::agent::trace::{CaseStatusEvent, TraceEvent, TraceHub};
use seashift::triggers::{POLL_INTERVAL, poll_once, run_poller};
use seashift::weather::{FixtureSource, poll};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};
use tower::ServiceExt;

fn sabang_bmkg(category: &str) -> Value {
    let warning = std::collections::HashMap::from([(
        category,
        vec![json!({ "code": "P.A.04", "id": "Perairan Sabang Banda Aceh" })],
    )]);
    json!({
        "regions": {
            "Aceh": {
                "valid_from": "2027-01-10T07:00",
                "valid_until": "2027-01-13T07:00",
                "time_zone": "WIB",
                "warning": warning
            }
        }
    })
}

#[sqlx::test]
async fn weather_latest_requires_auth_and_returns_snapshot_status(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();

    let unauth = common::call(&pool, "GET", "/api/weather/latest", "", Value::Null).await;
    assert_eq!(unauth.status, StatusCode::UNAUTHORIZED);

    let owner = common::register(&pool, "owner@sabang.id", "Weh Dive").await;
    let cookie = owner.cookie();

    let empty = common::call(&pool, "GET", "/api/weather/latest", cookie, Value::Null).await;
    assert_eq!(empty.status, StatusCode::OK);
    assert_eq!(empty.body["fetched_at"], Value::Null);
    assert_eq!(empty.body["stale"], true);
    assert_eq!(empty.body["warnings"], json!([]));

    let snap = poll(&pool, &FixtureSource(Ok(sabang_bmkg("sedang"))))
        .await
        .unwrap()
        .unwrap();

    let fresh = common::call(&pool, "GET", "/api/weather/latest", cookie, Value::Null).await;
    assert_eq!(fresh.status, StatusCode::OK);
    assert_eq!(fresh.body["fetched_at"], json!(snap.fetched_at));
    assert_eq!(fresh.body["stale"], false);
    assert_eq!(
        fresh.body["warnings"],
        json!([{
            "sea_area_name": "Perairan Sabang Banda Aceh",
            "category": "sedang",
            "wave_max_m": 2.5
        }])
    );

    poll(&pool, &FixtureSource(Err("BMKG timeout".into())))
        .await
        .unwrap();

    let stale = common::call(&pool, "GET", "/api/weather/latest", cookie, Value::Null).await;
    assert_eq!(stale.status, StatusCode::OK);
    assert_eq!(stale.body["fetched_at"], json!(snap.fetched_at));
    assert_eq!(stale.body["stale"], true);
    assert_eq!(stale.body["warnings"].as_array().unwrap().len(), 1);
}

fn fixed_now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 1, 10, 0, 0, 0).unwrap()
}

/// Runner tanpa LLM: event status tetap terkirim, tetapi agen tidak berjalan.
fn idle_runner(pool: &PgPool) -> CaseRunner {
    CaseRunner::new(pool.clone(), None, TraceHub::new())
}

fn operator_id(reply: &common::Reply) -> Uuid {
    reply.body["operator"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}

async fn seed_trip(
    pool: &PgPool,
    operator_id: Uuid,
    max_wave_m: f64,
    departure_at: DateTime<Utc>,
) -> Uuid {
    let vessel_id: Uuid = sqlx::query_scalar(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
         VALUES ($1, 'KM Weh', 'open_deck', 12, $2::numeric) RETURNING id",
    )
    .bind(operator_id)
    .bind(max_wave_m)
    .fetch_one(pool)
    .await
    .unwrap();
    let dest_id: Uuid = sqlx::query_scalar(
        "INSERT INTO destinations (operator_id, name, sea_area_code)
         VALUES ($1, 'Pulau Rubiah', 'P.A.04') RETURNING id",
    )
    .bind(operator_id)
    .fetch_one(pool)
    .await
    .unwrap();
    let route_id: Uuid = sqlx::query_scalar(
        "INSERT INTO routes (operator_id, name, destination_ids)
         VALUES ($1, 'Rubiah', $2) RETURNING id",
    )
    .bind(operator_id)
    .bind(vec![dest_id])
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query_scalar(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(operator_id)
    .bind(route_id)
    .bind(vessel_id)
    .bind(departure_at)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn poll_once_opens_cases_and_pings_healthcheck_only_on_success(pool: PgPool) {
    let op_id: Uuid = sqlx::query_scalar("INSERT INTO operators (name) VALUES ('Weh') RETURNING id")
        .fetch_one(&pool)
        .await
        .unwrap();
    let trip_id = seed_trip(&pool, op_id, 1.5, fixed_now() + TimeDelta::hours(12)).await;

    let pings = Arc::new(AtomicUsize::new(0));
    let counter = pings.clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let hc_url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let app = Router::new().route(
            "/",
            get(move || {
                let counter = counter.clone();
                async move {
                    counter.fetch_add(1, Ordering::SeqCst);
                    StatusCode::OK
                }
            }),
        );
        axum::serve(listener, app).await.unwrap();
    });

    let opened = poll_once(
        &pool,
        &FixtureSource(Ok(sabang_bmkg("sedang"))),
        fixed_now(),
        Some(&hc_url),
        &idle_runner(&pool),
    )
    .await
    .unwrap();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].trip_ids, vec![trip_id]);
    assert_eq!(pings.load(Ordering::SeqCst), 1);

    let failed = poll_once(
        &pool,
        &FixtureSource(Err("BMKG 503".into())),
        fixed_now(),
        Some(&hc_url),
        &idle_runner(&pool),
    )
    .await
    .unwrap();
    assert!(failed.is_empty());
    assert_eq!(pings.load(Ordering::SeqCst), 1);

    server.abort();
}

#[sqlx::test]
async fn poller_runs_periodically_without_intervention(pool: PgPool) {
    assert_eq!(POLL_INTERVAL, Duration::from_secs(60 * 60));

    let handle = tokio::spawn(run_poller(
        pool.clone(),
        FixtureSource(Ok(sabang_bmkg("sedang"))),
        Duration::from_millis(25),
        None,
        idle_runner(&pool),
        Arc::new(SystemClock),
    ));

    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    let mut count: i64 = 0;
    while count < 2 && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(25)).await;
        count = sqlx::query_scalar("SELECT count(*) FROM weather_snapshots WHERE ok")
            .fetch_one(&pool)
            .await
            .unwrap();
    }
    handle.abort();

    assert!(count >= 2, "expected at least 2 periodic polls, got {count}");
}

#[sqlx::test]
async fn storm_simulation_validates_input_and_opens_case_only_for_operator(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();

    let unauth = common::call(
        &pool,
        "POST",
        "/api/storm-simulations",
        "",
        json!({"sea_area_code": "P.A.04", "category": "sedang"}),
    )
    .await;
    assert_eq!(unauth.status, StatusCode::UNAUTHORIZED);

    let op_a = common::register(&pool, "a@sabang.id", "Sabang A").await;
    let op_a_id = operator_id(&op_a);
    let cookie_a = op_a.cookie();
    let trip_a = seed_trip(&pool, op_a_id, 1.5, Utc::now() + TimeDelta::hours(12)).await;

    let op_b = common::register(&pool, "b@sabang.id", "Sabang B").await;
    let op_b_id = operator_id(&op_b);
    let cookie_b = op_b.cookie();
    let _trip_b = seed_trip(&pool, op_b_id, 3.0, Utc::now() + TimeDelta::hours(12)).await;

    let bad_cat = common::call(
        &pool,
        "POST",
        "/api/storm-simulations",
        cookie_a,
        json!({"sea_area_code": "P.A.04", "category": "badai"}),
    )
    .await;
    assert_eq!(bad_cat.status, StatusCode::UNPROCESSABLE_ENTITY);

    let bad_area = common::call(
        &pool,
        "POST",
        "/api/storm-simulations",
        cookie_a,
        json!({"sea_area_code": "Z.99", "category": "sedang"}),
    )
    .await;
    assert_eq!(bad_area.status, StatusCode::UNPROCESSABLE_ENTITY);

    let no_affected = common::call(
        &pool,
        "POST",
        "/api/storm-simulations",
        cookie_b,
        json!({"sea_area_code": "P.A.04", "category": "sedang"}),
    )
    .await;
    assert_eq!(no_affected.status, StatusCode::CONFLICT);
    assert_eq!(no_affected.body["error"]["code"], "no_affected_trips");

    let started = common::call(
        &pool,
        "POST",
        "/api/storm-simulations",
        cookie_a,
        json!({"sea_area_code": "P.A.04", "category": "sedang"}),
    )
    .await;
    assert_eq!(started.status, StatusCode::ACCEPTED);
    let case_id: Uuid = started.body["case_id"].as_str().unwrap().parse().unwrap();

    let (owner_op, status, kind): (Uuid, String, String) = sqlx::query_as(
        "SELECT c.operator_id, c.status, t.kind
         FROM cases c JOIN triggers t ON t.id = c.trigger_id
         WHERE c.id = $1",
    )
    .bind(case_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(owner_op, op_a_id);
    assert_eq!(status, "draft");
    assert_eq!(kind, "storm_simulation");

    let case_trip_ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT trip_id FROM case_trips WHERE case_id = $1 AND active")
            .bind(case_id)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(case_trip_ids, vec![trip_a]);

    let op_b_cases: i64 = sqlx::query_scalar("SELECT count(*) FROM cases WHERE operator_id = $1")
        .bind(op_b_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(op_b_cases, 0);
}

async fn seed_cases(pool: &PgPool, operator_id: Uuid, count: usize, yesterday_wib: bool) {
    let case_time = if yesterday_wib {
        "date_trunc('day', now() AT TIME ZONE 'Asia/Jakarta') AT TIME ZONE 'Asia/Jakarta' - interval '1 minute'"
    } else {
        "now()"
    };
    for _ in 0..count {
        let trigger_id: Uuid = sqlx::query_scalar(
            "INSERT INTO triggers (operator_id, kind, created_at)
             VALUES ($1, 'storm_simulation', now() - interval '2 minutes') RETURNING id",
        )
        .bind(operator_id)
        .fetch_one(pool)
        .await
        .unwrap();
        sqlx::query(&format!(
            "INSERT INTO cases (operator_id, trigger_id, status, created_at)
             VALUES ($1, $2, 'draft', {case_time})"
        ))
        .bind(operator_id)
        .bind(trigger_id)
        .execute(pool)
        .await
        .unwrap();
    }
}

#[sqlx::test]
async fn storm_simulation_is_limited_to_once_per_minute_per_operator(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();

    let op_a = common::register(&pool, "a@sabang.id", "Sabang A").await;
    let op_a_id = operator_id(&op_a);
    let cookie_a = op_a.cookie();
    seed_trip(&pool, op_a_id, 1.5, Utc::now() + TimeDelta::hours(12)).await;

    let op_b = common::register(&pool, "b@sabang.id", "Sabang B").await;
    let op_b_id = operator_id(&op_b);
    let cookie_b = op_b.cookie();
    seed_trip(&pool, op_b_id, 1.5, Utc::now() + TimeDelta::hours(12)).await;

    let body = json!({"sea_area_code": "P.A.04", "category": "sedang"});

    let first_a = common::call(&pool, "POST", "/api/storm-simulations", cookie_a, body.clone()).await;
    assert_eq!(first_a.status, StatusCode::ACCEPTED);

    // Operator A kena batas 1x/menit meski ada Trip baru.
    seed_trip(&pool, op_a_id, 1.5, Utc::now() + TimeDelta::hours(24)).await;
    let second_a = common::call(&pool, "POST", "/api/storm-simulations", cookie_a, body.clone()).await;
    assert_eq!(second_a.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(second_a.body["error"]["code"], "rate_limited");

    // Operator B tidak terpengaruh batas Operator A.
    let first_b = common::call(&pool, "POST", "/api/storm-simulations", cookie_b, body.clone()).await;
    assert_eq!(first_b.status, StatusCode::ACCEPTED);

    // Setelah lewat 1 menit, Operator A boleh simulasi lagi.
    sqlx::query(
        "UPDATE triggers SET created_at = now() - interval '61 seconds'
         WHERE operator_id = $1 AND kind = 'storm_simulation'",
    )
    .bind(op_a_id)
    .execute(&pool)
    .await
    .unwrap();

    let after_cooldown = common::call(&pool, "POST", "/api/storm-simulations", cookie_a, body).await;
    assert_eq!(after_cooldown.status, StatusCode::ACCEPTED);
}

#[sqlx::test]
async fn daily_case_limit_caps_at_20_per_wib_day_for_both_simulation_and_polling(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();

    let op_a = common::register(&pool, "a@sabang.id", "Sabang A").await;
    let op_a_id = operator_id(&op_a);
    let cookie_a = op_a.cookie();
    seed_trip(&pool, op_a_id, 1.5, fixed_now() + TimeDelta::hours(12)).await;
    seed_trip(&pool, op_a_id, 1.5, Utc::now() + TimeDelta::hours(12)).await;
    // 20 Kasus hari ini (trigger >1 menit lalu agar yang kena benar-benar batas harian).
    seed_cases(&pool, op_a_id, 20, false).await;

    let op_b = common::register(&pool, "b@sabang.id", "Sabang B").await;
    let op_b_id = operator_id(&op_b);
    let cookie_b = op_b.cookie();
    seed_trip(&pool, op_b_id, 1.5, fixed_now() + TimeDelta::hours(12)).await;
    seed_trip(&pool, op_b_id, 1.5, Utc::now() + TimeDelta::hours(12)).await;
    // 19 Kasus hari ini + 1 kemarin WIB (tidak dihitung hari ini).
    seed_cases(&pool, op_b_id, 19, false).await;
    seed_cases(&pool, op_b_id, 1, true).await;

    let sim_a = common::call(
        &pool,
        "POST",
        "/api/storm-simulations",
        cookie_a,
        json!({"sea_area_code": "P.A.04", "category": "sedang"}),
    )
    .await;
    assert_eq!(sim_a.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(sim_a.body["error"]["code"], "daily_case_limit");

    // Polling membuka Kasus ke-20 untuk Operator B dan melewati Operator A.
    let opened = poll_once(
        &pool,
        &FixtureSource(Ok(sabang_bmkg("sedang"))),
        fixed_now(),
        None,
        &idle_runner(&pool),
    )
    .await
    .unwrap();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].operator_id, op_b_id);

    // Sekarang Operator B juga sudah 20 hari ini.
    let sim_b = common::call(
        &pool,
        "POST",
        "/api/storm-simulations",
        cookie_b,
        json!({"sea_area_code": "P.A.04", "category": "sedang"}),
    )
    .await;
    assert_eq!(sim_b.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(sim_b.body["error"]["code"], "daily_case_limit");
}

fn demo_day() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2030, 1, 10, 0, 0, 0).unwrap()
}

async fn post_at_demo_day(pool: &PgPool, path: &str, cookie: &str, body: Value) -> StatusCode {
    let clock = Arc::new(FakeClock::new(demo_day()));
    let request = Request::builder()
        .method("POST")
        .uri(path)
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    seashift::app_with_clock(pool.clone(), TraceHub::new(), clock)
        .oneshot(request)
        .await
        .unwrap()
        .status()
}

#[sqlx::test]
async fn storm_simulation_uses_app_clock(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let owner = common::register(&pool, "owner@sabang.id", "Weh Dive").await;
    let departure = demo_day() + TimeDelta::hours(12);
    seed_trip(&pool, operator_id(&owner), 1.5, departure).await;

    let body = json!({"sea_area_code": "P.A.04", "category": "sedang"});
    let status = post_at_demo_day(&pool, "/api/storm-simulations", owner.cookie(), body).await;

    assert_eq!(status, StatusCode::ACCEPTED);
}

#[sqlx::test]
async fn confirming_notice_uses_app_clock(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let owner = common::register(&pool, "owner@sabang.id", "Weh Dive").await;
    let op_id = operator_id(&owner);
    seed_trip(&pool, op_id, 1.5, demo_day() + TimeDelta::hours(12)).await;
    let (from, until) = (demo_day(), demo_day() + TimeDelta::hours(48));
    let notice_id: Uuid = sqlx::query_scalar(
        "INSERT INTO sailing_notices
             (operator_id, file_path, closed_vessel_types, valid_from, valid_until, confidence)
         VALUES ($1, 'notices/uji.png', ARRAY['open_deck'], $2, $3, 'high') RETURNING id",
    )
    .bind(op_id)
    .bind(from)
    .bind(until)
    .fetch_one(&pool)
    .await
    .unwrap();

    let body = json!({"closed_destination_ids": [], "closed_vessel_types": ["open_deck"],
                      "valid_from": from, "valid_until": until});
    let path = format!("/api/sailing-notices/{notice_id}/confirm");
    let status = post_at_demo_day(&pool, &path, owner.cookie(), body).await;

    assert_eq!(status, StatusCode::ACCEPTED);
}

async fn reject_triggers_for(pool: &PgPool, operator_id: Uuid) {
    sqlx::query(&format!(
        "ALTER TABLE triggers ADD CONSTRAINT simulated_db_failure
         CHECK (operator_id <> '{operator_id}')"
    ))
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test]
async fn polling_continues_after_one_operator_fails(pool: PgPool) {
    let (broken, healthy) = (Uuid::from_u128(1), Uuid::from_u128(2));
    for id in [broken, healthy] {
        sqlx::query("INSERT INTO operators (id, name) VALUES ($1, 'Weh')")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
        seed_trip(&pool, id, 1.5, fixed_now() + TimeDelta::hours(12)).await;
    }
    reject_triggers_for(&pool, broken).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let hc_url = format!("http://{}", listener.local_addr().unwrap());

    let source = FixtureSource(Ok(sabang_bmkg("sedang")));
    let opened = poll_once(&pool, &source, fixed_now(), Some(&hc_url), &idle_runner(&pool))
        .await
        .expect("kegagalan satu Operator tidak boleh menghentikan polling");

    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].operator_id, healthy);
    let ping = tokio::time::timeout(Duration::from_millis(100), listener.accept()).await;
    assert!(ping.is_err(), "healthcheck tidak boleh di-ping saat ada Operator gagal");
}

#[sqlx::test]
async fn browser_is_notified_only_when_open_case_is_updated(pool: PgPool) {
    let op_id: Uuid = sqlx::query_scalar("INSERT INTO operators (name) VALUES ('Weh') RETURNING id")
        .fetch_one(&pool)
        .await
        .unwrap();
    seed_trip(&pool, op_id, 1.5, fixed_now() + TimeDelta::hours(12)).await;
    let hub = TraceHub::new();
    let runner = CaseRunner::new(pool.clone(), None, hub.clone());
    let source = FixtureSource(Ok(sabang_bmkg("sedang")));

    let first = poll_once(&pool, &source, fixed_now(), None, &runner).await.unwrap();
    let mut events = hub.subscribe(op_id, first[0].id);
    runner.start_drafting(&first[0]);
    assert!(events.try_recv().is_err(), "Kasus baru tidak mengirim event status");

    let unchanged = poll_once(&pool, &source, fixed_now(), None, &runner).await.unwrap();
    assert!(unchanged.is_empty(), "peringatan yang sama tidak memperbarui Kasus");
    assert!(events.try_recv().is_err(), "Kasus yang tidak berubah tidak mengirim event status");

    let source = FixtureSource(Ok(sabang_bmkg("tinggi")));
    let second = poll_once(&pool, &source, fixed_now(), None, &runner).await.unwrap();
    assert_eq!(second[0].id, first[0].id);
    let Ok(TraceEvent::Status(event)) = events.try_recv() else {
        panic!("Kasus yang diperbarui harus mengirim event status");
    };
    let expected = CaseStatusEvent { case_id: first[0].id, status: CaseStatus::Draft, reason: None };
    assert_eq!(event, expected);
    assert!(events.try_recv().is_err(), "event status hanya dikirim sekali");
}
