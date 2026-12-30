use chrono::{DateTime, NaiveDate, TimeDelta, TimeZone, Utc};
use seashift::agent::{RunOutcome, ToolExecutor, run_agent};
use seashift::llm::{LlmResponse, ScriptedLlm, ToolCall};
use seashift::cases::open_cases_for_snapshot;
use seashift::tools::AgentTools;
use seashift::weather::{FixtureSource, poll};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};

const SABANG: &str = "Perairan Sabang Banda Aceh";

fn wib(year: i32, month: u32, day: u32, hour: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(year, month, day, hour, 0, 0).unwrap() - TimeDelta::hours(7)
}

fn now() -> DateTime<Utc> {
    wib(2027, 1, 10, 7)
}

struct TripAFixture {
    op_id: Uuid,
    case_id: Uuid,
    trip_id: Uuid,
    route_id: Uuid,
    small_vessel_id: Uuid,
    spare_vessel_id: Uuid,
    busy_vessel_id: Uuid,
    tiny_vessel_id: Uuid,
    foreign_vessel_id: Uuid,
}

async fn add_vessel(
    pool: &PgPool,
    op_id: Uuid,
    name: &str,
    vessel_type: &str,
    capacity: i32,
    max_wave_m: f64,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(op_id)
    .bind(name)
    .bind(vessel_type)
    .bind(capacity)
    .bind(max_wave_m)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn seed_trip_a(pool: &PgPool, budi_return_date: Option<NaiveDate>) -> TripAFixture {
    let op_id: Uuid =
        sqlx::query_scalar("INSERT INTO operators (name) VALUES ('Sabang A') RETURNING id")
            .fetch_one(pool)
            .await
            .unwrap();
    sqlx::query(
        "INSERT INTO cancellation_policies (operator_id, weather_refund_pct, voucher_value_pct)
         VALUES ($1, 80, 120)",
    )
    .bind(op_id)
    .execute(pool)
    .await
    .unwrap();

    let small_vessel_id = add_vessel(pool, op_id, "KM Kecil", "open_deck", 12, 1.5).await;
    let spare_vessel_id = add_vessel(pool, op_id, "KM Weh Jaya", "cabin", 20, 3.0).await;
    let busy_vessel_id = add_vessel(pool, op_id, "KM Sibuk", "cabin", 20, 3.5).await;
    let tiny_vessel_id = add_vessel(pool, op_id, "KM Mini", "cabin", 1, 3.0).await;

    let dest_id: Uuid = sqlx::query_scalar(
        "INSERT INTO destinations (operator_id, name, sea_area_code)
         VALUES ($1, 'Rubiah', 'P.A.04') RETURNING id",
    )
    .bind(op_id)
    .fetch_one(pool)
    .await
    .unwrap();
    let route_id: Uuid = sqlx::query_scalar(
        "INSERT INTO routes (operator_id, name, destination_ids)
         VALUES ($1, 'Rubiah', $2) RETURNING id",
    )
    .bind(op_id)
    .bind(vec![dest_id])
    .fetch_one(pool)
    .await
    .unwrap();

    let trip_id: Uuid = sqlx::query_scalar(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(op_id)
    .bind(route_id)
    .bind(small_vessel_id)
    .bind(wib(2027, 1, 10, 8))
    .fetch_one(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(op_id)
    .bind(route_id)
    .bind(busy_vessel_id)
    .bind(wib(2027, 1, 10, 9))
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO participants (operator_id, trip_id, name, whatsapp, amount_paid, return_date)
         VALUES ($1, $2, 'Budi', '628111111111', 500000, $3),
                ($1, $2, 'Siti', '628222222222', 1000000, NULL)",
    )
    .bind(op_id)
    .bind(trip_id)
    .bind(budi_return_date)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO vendor_costs (operator_id, trip_id, name, amount, refundable)
         VALUES ($1, $2, 'Katering', 200000, false)",
    )
    .bind(op_id)
    .bind(trip_id)
    .execute(pool)
    .await
    .unwrap();

    let other_op: Uuid =
        sqlx::query_scalar("INSERT INTO operators (name) VALUES ('Sabang B') RETURNING id")
            .fetch_one(pool)
            .await
            .unwrap();
    let foreign_vessel_id = add_vessel(pool, other_op, "KM Asing", "cabin", 20, 4.0).await;

    let raw = json!({"regions": {"Aceh": {
        "valid_from": "2027-01-10T07:00",
        "valid_until": "2027-01-12T07:00",
        "time_zone": "WIB",
        "warning": {"sedang": [{"code": "P.A.04", "id": SABANG}]}
    }}});
    let snapshot_id = poll(pool, &FixtureSource(Ok(raw)))
        .await
        .unwrap()
        .unwrap()
        .id;
    let case_id = open_cases_for_snapshot(pool, snapshot_id, now())
        .await
        .unwrap()
        .opened
        .into_iter()
        .find(|c| c.operator_id == op_id)
        .unwrap()
        .id;

    TripAFixture {
        op_id,
        case_id,
        trip_id,
        route_id,
        small_vessel_id,
        spare_vessel_id,
        busy_vessel_id,
        tiny_vessel_id,
        foreign_vessel_id,
    }
}

fn call(id: &str, name: &str, arguments: Value) -> Result<LlmResponse, String> {
    Ok(LlmResponse {
        content: Some(format!("Menjalankan {name}.")),
        tool_calls: vec![ToolCall {
            id: id.into(),
            name: name.into(),
            arguments,
        }],
    })
}

#[sqlx::test]
async fn trip_a_swaps_to_spare_vessel_with_higher_wave_limit(pool: PgPool) {
    let fx = seed_trip_a(&pool, None).await;
    let llm = ScriptedLlm::new(vec![
        call("c1", "find_affected_trips", json!({"horizon_hours": 72})),
        call(
            "c2",
            "check_spare_vessels",
            json!({"date": "2027-01-10", "min_wave_m": 2.5, "min_capacity": 2}),
        ),
        call(
            "c3",
            "simulate_cash",
            json!({"trip_id": fx.trip_id, "option": {"kind": "swap_vessel", "new_vessel_id": fx.spare_vessel_id}}),
        ),
        call(
            "c4",
            "submit_for_approval",
            json!({"options": [{"trip_id": fx.trip_id, "kind": "swap_vessel", "new_vessel_id": fx.spare_vessel_id, "summary": "Ganti kapal ke KM Weh Jaya"}]}),
        ),
        Ok(LlmResponse {
            content: Some("Draf ganti kapal siap.".into()),
            tool_calls: vec![],
        }),
    ]);

    let tools = AgentTools::new(pool.clone(), now());
    let out = run_agent(
        &pool,
        &llm,
        &tools,
        fx.op_id,
        fx.case_id,
        "Susun draf Trip A",
    )
    .await
    .unwrap();
    assert_eq!(
        out,
        RunOutcome::Done {
            reply: "Draf ganti kapal siap.".into()
        }
    );

    let outputs: Vec<Value> = sqlx::query_scalar(
        "SELECT content->'output' FROM agent_messages
         WHERE operator_id = $1 AND case_id = $2 AND role = 'tool' ORDER BY seq",
    )
    .bind(fx.op_id)
    .bind(fx.case_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(outputs[0]["trips"][0]["reason"], json!("wave"));
    assert_eq!(outputs[0]["trips"][0]["wave_max_m"], json!(2.5));
    assert_eq!(outputs[0]["trips"][0]["participant_count"], json!(2));
    assert_eq!(
        outputs[1],
        json!({"vessels": [{
            "vessel_id": fx.spare_vessel_id,
            "name": "KM Weh Jaya",
            "max_wave_m": 3.0,
            "capacity": 20
        }]})
    );

    let (kind, new_vessel_id, sim): (String, Option<Uuid>, Value) = sqlx::query_as(
        "SELECT kind, new_vessel_id, cash_simulation FROM trip_options
         WHERE operator_id = $1 AND case_id = $2 AND trip_id = $3",
    )
    .bind(fx.op_id)
    .bind(fx.case_id)
    .bind(fx.trip_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (kind.as_str(), new_vessel_id),
        ("swap_vessel", Some(fx.spare_vessel_id))
    );
    assert_eq!(
        sim,
        json!({
            "all_join": {"held": 1500000, "out": 0, "vendor_lost": 0},
            "all_refund": {"held": 300000, "out": 1200000, "vendor_lost": 200000},
            "mixed": {"held": 900000, "out": 600000, "vendor_lost": 0}
        })
    );
}

#[sqlx::test]
async fn trip_postpones_when_weather_window_and_vessel_are_free(pool: PgPool) {
    let budi_return = NaiveDate::from_ymd_opt(2027, 1, 11).unwrap();
    let fx = seed_trip_a(&pool, Some(budi_return)).await;
    let llm = ScriptedLlm::new(vec![
        call(
            "c1",
            "find_weather_window",
            json!({"trip_id": fx.trip_id, "search_days": 3}),
        ),
        call(
            "c2",
            "check_spare_vessels",
            json!({"date": "2027-01-12", "min_wave_m": 1.25, "min_capacity": 2}),
        ),
        call(
            "c3",
            "simulate_cash",
            json!({"trip_id": fx.trip_id, "option": {"kind": "postpone", "new_departure_at": "2027-01-12T08:00:00+07:00"}}),
        ),
        call(
            "c4",
            "submit_for_approval",
            json!({"options": [{"trip_id": fx.trip_id, "kind": "postpone", "new_departure_at": "2027-01-12T08:00:00+07:00", "summary": "Tunda ke 12 Jan 2027"}]}),
        ),
        Ok(LlmResponse {
            content: Some("Draf tunda siap.".into()),
            tool_calls: vec![],
        }),
    ]);

    let tools = AgentTools::new(pool.clone(), now());
    let out = run_agent(
        &pool,
        &llm,
        &tools,
        fx.op_id,
        fx.case_id,
        "Susun draf tunda",
    )
    .await
    .unwrap();
    assert_eq!(
        out,
        RunOutcome::Done {
            reply: "Draf tunda siap.".into()
        }
    );

    let outputs: Vec<Value> = sqlx::query_scalar(
        "SELECT content->'output' FROM agent_messages
         WHERE operator_id = $1 AND case_id = $2 AND role = 'tool' ORDER BY seq",
    )
    .bind(fx.op_id)
    .bind(fx.case_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        outputs[0],
        json!({"windows": [
            {"date": "2027-01-12", "wave_max_m": 1.25},
            {"date": "2027-01-13", "wave_max_m": 1.25}
        ]})
    );
    assert_eq!(
        outputs[2]["per_participant"][0]["allowed_choices"],
        json!(["voucher", "refund"])
    );
    assert_eq!(
        outputs[2]["per_participant"][1]["allowed_choices"],
        json!(["join", "voucher", "refund"])
    );

    let (kind, new_departure_at): (String, Option<DateTime<Utc>>) = sqlx::query_as(
        "SELECT kind, new_departure_at FROM trip_options
         WHERE operator_id = $1 AND case_id = $2 AND trip_id = $3",
    )
    .bind(fx.op_id)
    .bind(fx.case_id)
    .bind(fx.trip_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (kind.as_str(), new_departure_at),
        ("postpone", Some(wib(2027, 1, 12, 8)))
    );
}

#[sqlx::test]
async fn rejects_invalid_postpone_date_and_unavailable_swap_vessel(pool: PgPool) {
    let fx = seed_trip_a(&pool, None).await;
    sqlx::query(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(fx.op_id)
    .bind(fx.route_id)
    .bind(fx.small_vessel_id)
    .bind(wib(2027, 1, 13, 8))
    .execute(&pool)
    .await
    .unwrap();

    let llm = ScriptedLlm::new(vec![
        call(
            "c1",
            "simulate_cash",
            json!({"trip_id": fx.trip_id, "option": {"kind": "postpone", "new_departure_at": "2027-01-11T08:00:00+07:00"}}),
        ),
        call(
            "c2",
            "simulate_cash",
            json!({"trip_id": fx.trip_id, "option": {"kind": "postpone", "new_departure_at": "2027-01-13T08:00:00+07:00"}}),
        ),
        call(
            "c3",
            "find_weather_window",
            json!({"trip_id": fx.trip_id, "search_days": 3}),
        ),
        call(
            "c4",
            "simulate_cash",
            json!({"trip_id": fx.trip_id, "option": {"kind": "swap_vessel", "new_vessel_id": fx.busy_vessel_id}}),
        ),
        call(
            "c5",
            "simulate_cash",
            json!({"trip_id": fx.trip_id, "option": {"kind": "swap_vessel", "new_vessel_id": fx.foreign_vessel_id}}),
        ),
        call(
            "c6",
            "submit_for_approval",
            json!({"options": [{"trip_id": fx.trip_id, "kind": "swap_vessel", "new_vessel_id": fx.tiny_vessel_id, "summary": "Kapal terlalu kecil"}]}),
        ),
    ]);

    let tools = AgentTools::new(pool.clone(), now());
    let out = run_agent(&pool, &llm, &tools, fx.op_id, fx.case_id, "Susun draf")
        .await
        .unwrap();
    assert!(matches!(out, RunOutcome::NeedsManualHandling { .. }));

    let saved: i64 = sqlx::query_scalar("SELECT count(*) FROM trip_options WHERE operator_id = $1")
        .bind(fx.op_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(saved, 0);

    let outputs: Vec<Value> = sqlx::query_scalar(
        "SELECT content->'output' FROM agent_messages
         WHERE operator_id = $1 AND case_id = $2 AND role = 'tool' ORDER BY seq",
    )
    .bind(fx.op_id)
    .bind(fx.case_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    for idx in [0, 1, 3, 4, 5] {
        assert!(
            outputs[idx].get("error").is_some(),
            "step {idx} harus error"
        );
    }
}

#[sqlx::test]
async fn handles_empty_windows_invalid_args_low_wave_vessel_and_past_postpone(pool: PgPool) {
    let fx = seed_trip_a(&pool, None).await;
    sqlx::query("UPDATE vessels SET max_wave_m = 1.0 WHERE operator_id = $1 AND id = $2")
        .bind(fx.op_id)
        .bind(fx.small_vessel_id)
        .execute(&pool)
        .await
        .unwrap();

    // Pindah keberangkatan Trip ke 10 Jan 12:00 WIB dan now = 11 Jan 10:00 WIB:
    // window 12 Jan terbuka, tapi 11 Jan 08:00 WIB < now.
    let later_now = wib(2027, 1, 11, 10);
    let llm = ScriptedLlm::new(vec![
        call(
            "c1",
            "find_weather_window",
            json!({"trip_id": fx.trip_id, "search_days": 1}),
        ),
        call(
            "c2",
            "check_spare_vessels",
            json!({"date": "10-01-2027", "min_wave_m": 2.5, "min_capacity": 2}),
        ),
        call(
            "c3",
            "simulate_cash",
            json!({"trip_id": fx.trip_id, "option": {"kind": "postpone", "new_departure_at": "2027-01-11T08:00:00+07:00"}}),
        ),
        call(
            "c4",
            "simulate_cash",
            json!({"trip_id": fx.trip_id, "option": {"kind": "postpone", "new_departure_at": "2027-01-12T08:00:00+07:00"}}),
        ),
        Ok(LlmResponse {
            content: Some("Selesai cek edge case.".into()),
            tool_calls: vec![],
        }),
    ]);

    let tools = AgentTools::new(pool.clone(), later_now);
    let out = run_agent(&pool, &llm, &tools, fx.op_id, fx.case_id, "Uji edge case")
        .await
        .unwrap();
    assert_eq!(
        out,
        RunOutcome::Done {
            reply: "Selesai cek edge case.".into()
        }
    );

    let outputs: Vec<Value> = sqlx::query_scalar(
        "SELECT content->'output' FROM agent_messages
         WHERE operator_id = $1 AND case_id = $2 AND role = 'tool' ORDER BY seq",
    )
    .bind(fx.op_id)
    .bind(fx.case_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(outputs[0], json!({"windows": []}));
    assert!(outputs[1].get("error").is_some());
    assert!(
        outputs[2]["error"]
            .as_str()
            .is_some_and(|e| e.contains("sudah lewat"))
    );
    assert!(outputs[3].get("error").is_none());
    assert_eq!(outputs[3]["all_join"]["held"], json!(1500000));
}

async fn book_small_vessel(pool: &PgPool, fx: &TripAFixture, day: u32, status: &str) {
    sqlx::query(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at, status)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(fx.op_id)
    .bind(fx.route_id)
    .bind(fx.small_vessel_id)
    .bind(wib(2027, 1, day, 14))
    .bind(status)
    .execute(pool)
    .await
    .unwrap();
}

async fn windows_for_trip_a(pool: &PgPool, fx: &TripAFixture) -> Value {
    AgentTools::new(pool.clone(), now())
        .execute(
            fx.op_id,
            fx.case_id,
            "find_weather_window",
            &json!({"trip_id": fx.trip_id, "search_days": 4}),
        )
        .await
        .unwrap()
        .output
}

#[sqlx::test]
async fn weather_window_skips_dates_when_trip_vessel_is_booked(pool: PgPool) {
    let fx = seed_trip_a(&pool, None).await;
    // Tanpa jadwal lain, tanggal yang tidak terdampak adalah 12, 13, dan 14 Jan.
    book_small_vessel(&pool, &fx, 13, "scheduled").await;
    book_small_vessel(&pool, &fx, 14, "cancelled").await;

    assert_eq!(
        windows_for_trip_a(&pool, &fx).await,
        json!({"windows": [
            {"date": "2027-01-12", "wave_max_m": 1.25},
            {"date": "2027-01-14", "wave_max_m": 1.25}
        ]})
    );
}

#[sqlx::test]
async fn weather_window_is_empty_when_trip_vessel_is_booked_every_day(pool: PgPool) {
    let fx = seed_trip_a(&pool, None).await;
    for day in 12..=14 {
        book_small_vessel(&pool, &fx, day, "scheduled").await;
    }

    assert_eq!(windows_for_trip_a(&pool, &fx).await, json!({"windows": []}));
}

// Tanpa peringatan, wave_max_m bernilai bawaan 1,25 m. Kapal berbatas 1,0 m tetap boleh
// ditunda ke tanggal itu, jadi tanggalnya tidak boleh ikut tersaring.
#[sqlx::test]
async fn weather_window_keeps_free_dates_for_low_wave_limit_vessel(pool: PgPool) {
    let fx = seed_trip_a(&pool, None).await;
    sqlx::query("UPDATE vessels SET max_wave_m = 1.0 WHERE operator_id = $1 AND id = $2")
        .bind(fx.op_id)
        .bind(fx.small_vessel_id)
        .execute(&pool)
        .await
        .unwrap();

    let output = windows_for_trip_a(&pool, &fx).await;
    assert_eq!(output["windows"].as_array().map(Vec::len), Some(3));
}
