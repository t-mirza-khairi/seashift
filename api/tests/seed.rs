#[allow(dead_code)]
mod common;

use axum::http::StatusCode;
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use common::{call, register};
use seashift::{
    agent::{
        RunOutcome,
        llm::{LlmResponse, ScriptedLlm, ToolCall},
        run_agent,
        tools::AgentTools,
    },
    options::deadline,
    seed::{DEMO, DEMO_SERIBU, OperatorSeed, SABANG, reset_demo_if_due, reset_operator},
    weather::Warning,
};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};

const PASSWORD: &str = "rahasia123";

async fn login(pool: &PgPool, email: &str) -> common::Reply {
    let body = json!({"email": email, "password": PASSWORD});
    let reply = call(pool, "POST", "/api/auth/login", "", body).await;
    assert_eq!(reply.status, StatusCode::OK);
    reply
}

/// Seluruh isi Trip dan Peserta satu Operator, untuk dibandingkan sebelum dan sesudah.
async fn contents(pool: &PgPool, operator_id: Uuid) -> Vec<(String, String, DateTime<Utc>, String, i64)> {
    sqlx::query_as(
        "SELECT r.name, v.name, t.departure_at, t.status,
                (SELECT count(*) FROM participants p WHERE p.trip_id = t.id)
         FROM trips t JOIN routes r ON r.id = t.route_id JOIN vessels v ON v.id = t.vessel_id
         WHERE t.operator_id = $1 ORDER BY t.departure_at, r.name",
    )
    .bind(operator_id)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn trip_by_route(pool: &PgPool, route: &str) -> Uuid {
    sqlx::query_scalar(
        "SELECT t.id FROM trips t JOIN routes r ON r.id = t.route_id
         WHERE t.operator_id = $1 AND r.name = $2 ORDER BY t.departure_at LIMIT 1",
    )
    .bind(DEMO.id)
    .bind(route)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn id_by_name(pool: &PgPool, table: &str, name: &str) -> Uuid {
    sqlx::query_scalar(&format!("SELECT id FROM {table} WHERE operator_id = $1 AND name = $2"))
        .bind(DEMO.id)
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn case_trips(pool: &PgPool, case_id: Uuid) -> Vec<Uuid> {
    sqlx::query_scalar(
        "SELECT ct.trip_id FROM case_trips ct JOIN trips t ON t.id = ct.trip_id
         WHERE ct.case_id = $1 AND ct.active ORDER BY t.departure_at",
    )
    .bind(case_id)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Agen (LLM tiruan, tool asli) menyimpan `options`, lalu Owner menyetujui semuanya.
async fn draft_and_approve(
    pool: &PgPool,
    tools: &AgentTools,
    cookie: &str,
    case_id: Uuid,
    options: Value,
    deadline: DateTime<Utc>,
) {
    let llm = ScriptedLlm::new(vec![
        Ok(LlmResponse {
            content: Some("Menyimpan draf.".into()),
            tool_calls: vec![ToolCall {
                id: "1".into(),
                name: "submit_for_approval".into(),
                arguments: json!({"options": options}),
            }],
        }),
        Ok(LlmResponse { content: Some("Selesai.".into()), tool_calls: vec![] }),
    ]);
    let outcome = run_agent(pool, &llm, tools, DEMO.id, case_id, "Susun draf").await.unwrap();
    assert!(matches!(outcome, RunOutcome::Done { .. }), "{outcome:?}");

    let saved: Vec<(Uuid, Uuid)> =
        sqlx::query_as("SELECT trip_id, id FROM trip_options WHERE case_id = $1")
            .bind(case_id)
            .fetch_all(pool)
            .await
            .unwrap();
    let decisions: Vec<Value> = saved
        .iter()
        .map(|(trip_id, option_id)| json!({"trip_id": trip_id, "trip_option_id": option_id}))
        .collect();
    let body = json!({"decisions": decisions, "response_deadline": deadline});
    let reply = call(pool, "POST", &format!("/api/cases/{case_id}/approve"), cookie, body).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
}

async fn run_storm(pool: &PgPool, cookie: &str) -> Uuid {
    let body = json!({"sea_area_code": "P.A.04", "category": "sedang"});
    let reply = call(pool, "POST", "/api/storm-simulations", cookie, body).await;
    assert_eq!(reply.status, StatusCode::ACCEPTED, "{}", reply.body);
    reply.body["case_id"].as_str().unwrap().parse().unwrap()
}

#[sqlx::test]
async fn seed_can_be_rerun(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let now = Utc.with_ymd_and_hms(2027, 1, 10, 5, 0, 0).unwrap();
    let all: Vec<&OperatorSeed> = SABANG.iter().chain([&DEMO, &DEMO_SERIBU]).collect();

    for operator in &all {
        reset_operator(&pool, operator, PASSWORD, now).await.unwrap();
        let first = contents(&pool, operator.id).await;
        reset_operator(&pool, operator, PASSWORD, now).await.unwrap();
        assert!(!first.is_empty());
        assert_eq!(contents(&pool, operator.id).await, first);
    }

    for operator in &all {
        let owner = login(&pool, operator.owner_email).await;
        assert_eq!(owner.body["user"]["role"], "owner");
        let admin = login(&pool, operator.admin_email).await;
        assert_eq!(admin.body["user"]["role"], "admin_ops");
    }
    let operators: i64 =
        sqlx::query_scalar("SELECT count(*) FROM operators").fetch_one(&pool).await.unwrap();
    assert_eq!(operators, 4);
}

#[sqlx::test]
async fn demo_resets_once_per_night_at_three_wib(pool: PgPool) {
    // 10 Januari pukul 12.00 WIB.
    let noon = Utc.with_ymd_and_hms(2027, 1, 10, 5, 0, 0).unwrap();
    let three_am = Utc.with_ymd_and_hms(2027, 1, 10, 20, 0, 0).unwrap();

    assert!(reset_demo_if_due(&pool, PASSWORD, noon).await.unwrap());
    let first = contents(&pool, DEMO.id).await;
    assert!(!reset_demo_if_due(&pool, PASSWORD, three_am - TimeDelta::seconds(1)).await.unwrap());
    assert!(reset_demo_if_due(&pool, PASSWORD, three_am).await.unwrap());
    assert!(!reset_demo_if_due(&pool, PASSWORD, three_am + TimeDelta::hours(1)).await.unwrap());

    let second = contents(&pool, DEMO.id).await;
    assert_eq!(second[0].2 - first[0].2, TimeDelta::days(1));
    assert!(!contents(&pool, DEMO_SERIBU.id).await.is_empty());
}

#[sqlx::test]
async fn seribu_storm_in_the_north_leaves_reroute_and_swap(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    // Perairan yang lebih dulu didaftarkan lewat menu Destinasi memakai nama sebagai kode.
    let north = "Perairan Kep. Seribu Bagian Utara";
    sqlx::query("INSERT INTO sea_areas (code, name) VALUES ($1, $1)").bind(north).execute(&pool).await.unwrap();
    let now = Utc::now();
    reset_operator(&pool, &DEMO_SERIBU, PASSWORD, now).await.unwrap();
    let owner = login(&pool, DEMO_SERIBU.owner_email).await;

    let body = json!({"sea_area_code": north, "category": "sedang"});
    let reply = call(&pool, "POST", "/api/storm-simulations", owner.cookie(), body).await;
    assert_eq!(reply.status, StatusCode::ACCEPTED, "{}", reply.body);
    let case_id: Uuid = reply.body["case_id"].as_str().unwrap().parse().unwrap();

    let affected: Vec<(Uuid, String, DateTime<Utc>)> = sqlx::query_as(
        "SELECT t.id, r.name, t.departure_at FROM case_trips ct
         JOIN trips t ON t.id = ct.trip_id JOIN routes r ON r.id = t.route_id
         WHERE ct.case_id = $1 ORDER BY t.departure_at",
    )
    .bind(case_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    let names: Vec<&str> = affected.iter().map(|t| t.1.as_str()).collect();
    assert_eq!(names, ["Snorkeling Harapan", "Penangkaran Penyu Pramuka"]);

    let tools = AgentTools::new(pool.clone(), now);
    let routes = tools
        .execute(DEMO_SERIBU.id, case_id, "list_alternative_routes", &json!({"trip_id": affected[0].0}))
        .await
        .unwrap();
    let routes: Vec<&str> =
        routes.output["routes"].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(routes, ["Pantai Pasir Perawan Pari", "Jembatan Cinta Tidung"]);

    for (trip, expected) in affected.iter().zip([vec![], vec!["KM Seribu Jaya"]]) {
        let args = json!({"date": wib_date(trip.2), "min_wave_m": 2.5, "min_capacity": 5});
        let spare = tools.execute(DEMO_SERIBU.id, case_id, "check_spare_vessels", &args).await.unwrap();
        let spare: Vec<&str> =
            spare.output["vessels"].as_array().unwrap().iter().map(|v| v["name"].as_str().unwrap()).collect();
        assert_eq!(spare, expected);
    }
}

#[sqlx::test]
async fn nightly_reset_only_touches_demo_operator(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let now = Utc::now();
    reset_operator(&pool, &DEMO, PASSWORD, now).await.unwrap();
    reset_operator(&pool, &SABANG[0], PASSWORD, now).await.unwrap();
    let demo = login(&pool, DEMO.owner_email).await;
    let sabang = login(&pool, SABANG[0].owner_email).await;
    let other = register(&pool, "owner@lain.id", "Operator Lain").await;

    // Kedua Operator punya Kasus dan perubahan data; demo juga punya Admin Ops tambahan.
    run_storm(&pool, demo.cookie()).await;
    let sabang_case = run_storm(&pool, sabang.cookie()).await;
    sqlx::query(
        "INSERT INTO users (operator_id, email, password_hash, role)
         VALUES ($1, 'juri@lain.id', 'tidak-dipakai', 'admin_ops')",
    )
    .bind(DEMO.id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE trips SET status = 'cancelled'").execute(&pool).await.unwrap();
    let sabang_before = contents(&pool, SABANG[0].id).await;

    assert!(reset_demo_if_due(&pool, PASSWORD, now + TimeDelta::days(1)).await.unwrap());

    let demo_cases: i64 = sqlx::query_scalar("SELECT count(*) FROM cases WHERE operator_id = $1")
        .bind(DEMO.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(demo_cases, 0);
    assert!(contents(&pool, DEMO.id).await.iter().all(|trip| trip.3 == "scheduled"));
    let emails: Vec<String> =
        sqlx::query_scalar("SELECT email FROM users WHERE operator_id = $1 ORDER BY email")
            .bind(DEMO.id)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(emails, [DEMO.admin_email, DEMO.owner_email]);

    assert_eq!(contents(&pool, SABANG[0].id).await, sabang_before);
    assert_eq!(case_trips(&pool, sabang_case).await.len(), 1);
    // Sesi yang sudah login tetap berlaku, termasuk di Operator demo.
    for session in [&demo, &sabang, &other] {
        assert_eq!(call(&pool, "GET", "/api/me", session.cookie(), Value::Null).await.status, StatusCode::OK);
    }
}

#[sqlx::test]
async fn seed_never_takes_over_an_email_of_another_operator(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    register(&pool, DEMO.owner_email, "Operator Lain").await;

    assert!(reset_operator(&pool, &DEMO, PASSWORD, Utc::now()).await.is_err());

    let names: Vec<String> =
        sqlx::query_scalar("SELECT name FROM operators").fetch_all(&pool).await.unwrap();
    assert_eq!(names, ["Operator Lain"]);
}

#[sqlx::test]
async fn demo_scenario_runs_from_storm_to_done(pool: PgPool) {
    seashift::session::migrate(&pool).await.unwrap();
    let now = Utc::now();
    let deadline_at = now + TimeDelta::hours(6);
    reset_operator(&pool, &DEMO, PASSWORD, now).await.unwrap();
    let owner = login(&pool, DEMO.owner_email).await;
    let trip_a = trip_by_route(&pool, "Snorkeling Rubiah").await;
    let trip_b = trip_by_route(&pool, "Diving Rondo").await;
    let trip_c = trip_by_route(&pool, "Pantai Iboih").await;

    // Simulasi Badai: Trip A dan C terdampak, Trip B tidak.
    let storm_case = run_storm(&pool, owner.cookie()).await;
    assert_eq!(case_trips(&pool, storm_case).await, [trip_a, trip_c]);

    let storm = Warning {
        sea_area_name: "Perairan Sabang Banda Aceh".into(),
        category: "sedang".into(),
        wave_max_m: 2.5,
        valid_from: now,
        valid_until: now + TimeDelta::hours(72),
    };
    let tools = AgentTools::with_warnings(pool.clone(), now, vec![storm]);

    // Trip C tidak punya jalan selain batal dalam dua minggu ke depan.
    let (c_departure,): (DateTime<Utc>,) =
        sqlx::query_as("SELECT departure_at FROM trips WHERE id = $1").bind(trip_c).fetch_one(&pool).await.unwrap();
    for days in 2..=12 {
        let option = json!({"kind": "postpone", "new_departure_at": c_departure + TimeDelta::days(days)});
        let args = json!({"trip_id": trip_c, "option": option});
        let result = tools.execute(DEMO.id, storm_case, "simulate_cash", &args).await;
        assert!(result.is_err(), "Trip C seharusnya tidak bisa ditunda {days} hari");
    }
    let routes = tools
        .execute(DEMO.id, storm_case, "list_alternative_routes", &json!({"trip_id": trip_c}))
        .await
        .unwrap();
    assert_eq!(routes.output["routes"], json!([]));
    let spare = json!({"date": wib_date(c_departure), "min_wave_m": 2.5, "min_capacity": 14});
    let vessels = tools.execute(DEMO.id, storm_case, "check_spare_vessels", &spare).await.unwrap();
    assert_eq!(vessels.output["vessels"], json!([]));

    let weh_jaya = id_by_name(&pool, "vessels", "KM Weh Jaya").await;
    let options = json!([
        {"trip_id": trip_a, "kind": "swap_vessel", "new_vessel_id": weh_jaya, "summary": "Ganti ke KM Weh Jaya"},
        {"trip_id": trip_c, "kind": "cancel", "summary": "Batal"},
    ]);
    draft_and_approve(&pool, &tools, owner.cookie(), storm_case, options, deadline_at).await;

    // Maklumat menutup Pulau Rondo untuk kapal open deck: tinggal Trip B yang terdampak.
    let rondo = id_by_name(&pool, "destinations", "Pulau Rondo").await;
    let closure = json!({
        "closed_destination_ids": [rondo], "closed_vessel_types": ["open_deck"],
        "valid_from": now, "valid_until": now + TimeDelta::hours(72),
    });
    let notice_id: Uuid = sqlx::query_scalar(
        "INSERT INTO sailing_notices (operator_id, file_path, closed_destination_ids, valid_from, valid_until, confidence)
         VALUES ($1, 'notices/demo.png', $2, $3, $4, 'high') RETURNING id",
    )
    .bind(DEMO.id)
    .bind(vec![rondo])
    .bind(now)
    .bind(now + TimeDelta::hours(72))
    .fetch_one(&pool)
    .await
    .unwrap();
    let path = format!("/api/sailing-notices/{notice_id}/confirm");
    let confirmed = call(&pool, "POST", &path, owner.cookie(), closure).await;
    assert_eq!(confirmed.status, StatusCode::ACCEPTED, "{}", confirmed.body);
    let notice_case: Uuid = confirmed.body["case_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(case_trips(&pool, notice_case).await, [trip_b]);

    let rubiah_iboih = id_by_name(&pool, "routes", "Rubiah–Iboih").await;
    let options = json!([
        {"trip_id": trip_b, "kind": "reroute", "new_route_id": rubiah_iboih, "summary": "Alih ke Rubiah–Iboih"},
    ]);
    let tools = AgentTools::new(pool.clone(), now);
    draft_and_approve(&pool, &tools, owner.cookie(), notice_case, options, deadline_at).await;

    // Tenggat lewat: kedua Kasus Selesai.
    let closed = deadline::run_due(&pool, deadline_at + TimeDelta::minutes(1)).await.unwrap();
    assert_eq!(closed.len(), 2);

    // Kasus yang sudah Selesai, dengan Voucher dan Outbox, tetap bisa di-reset.
    reset_operator(&pool, &DEMO, PASSWORD, now).await.unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM outbox_messages").fetch_one(&pool).await.unwrap();
    assert_eq!(left, 0);
}

fn wib_date(at: DateTime<Utc>) -> String {
    (at + TimeDelta::hours(7)).format("%Y-%m-%d").to_string()
}
