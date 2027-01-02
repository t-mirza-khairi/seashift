use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use seashift::agent::{RunOutcome, run_agent};
use seashift::agent::llm::{LlmResponse, ScriptedLlm, ToolCall};
use seashift::cases::open_cases_for_snapshot;
use seashift::agent::tools::AgentTools;
use seashift::weather::{FixtureSource, poll};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};

const SABANG: &str = "Perairan Sabang Banda Aceh";

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 1, 10, 0, 0, 0).unwrap()
}

async fn seed_trip(pool: &PgPool, op_name: &str) -> (Uuid, Uuid, Uuid) {
    let op_id: Uuid = sqlx::query_scalar("INSERT INTO operators (name) VALUES ($1) RETURNING id")
        .bind(op_name)
        .fetch_one(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO cancellation_policies (operator_id, weather_refund_pct, voucher_value_pct) VALUES ($1, 80, 120)")
        .bind(op_id).execute(pool).await.unwrap();
    let vessel_id: Uuid = sqlx::query_scalar(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m) VALUES ($1, 'KM Weh', 'open_deck', 12, 1.5) RETURNING id",
    ).bind(op_id).fetch_one(pool).await.unwrap();
    let dest_id: Uuid = sqlx::query_scalar(
        "INSERT INTO destinations (operator_id, name, sea_area_code) VALUES ($1, 'Rubiah', 'P.A.04') RETURNING id",
    ).bind(op_id).fetch_one(pool).await.unwrap();
    let route_id: Uuid = sqlx::query_scalar(
        "INSERT INTO routes (operator_id, name, destination_ids) VALUES ($1, 'Rubiah', $2) RETURNING id",
    ).bind(op_id).bind(vec![dest_id]).fetch_one(pool).await.unwrap();
    let trip_id: Uuid = sqlx::query_scalar(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at) VALUES ($1, $2, $3, $4) RETURNING id",
    ).bind(op_id).bind(route_id).bind(vessel_id).bind(now() + TimeDelta::hours(12)).fetch_one(pool).await.unwrap();
    (op_id, trip_id, vessel_id)
}

async fn seed_snapshot(pool: &PgPool) -> Uuid {
    let raw = json!({"regions": {"Aceh": {
        "valid_from": "2027-01-10T07:00", "valid_until": "2027-01-13T07:00",
        "time_zone": "WIB", "warning": {"sedang": [{"code": "P.A.04", "id": SABANG}]}
    }}});
    poll(pool, &FixtureSource(Ok(raw)))
        .await
        .unwrap()
        .unwrap()
        .id
}

#[sqlx::test]
async fn trigger_to_agent_saves_cancel_option_and_cash_simulation(pool: PgPool) {
    let (op_id, trip_id, vessel_id) = seed_trip(&pool, "Sabang A").await;
    sqlx::query("INSERT INTO participants (operator_id, trip_id, name, whatsapp, amount_paid) VALUES ($1, $2, 'Budi', '628111111111', 500000), ($1, $2, 'Siti', '628222222222', 1000000)")
        .bind(op_id).bind(trip_id).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO vendor_costs (operator_id, trip_id, name, amount, refundable) VALUES ($1, $2, 'Dermaga', 300000, true), ($1, $2, 'Katering', 200000, false)")
        .bind(op_id).bind(trip_id).execute(&pool).await.unwrap();

    let case = open_cases_for_snapshot(&pool, seed_snapshot(&pool).await, now())
        .await
        .unwrap()
        .opened
        .pop()
        .unwrap();
    let call = |id: &str, name: &str, arguments: Value| {
        Ok(LlmResponse {
            content: Some(format!("Menjalankan {name}.")),
            tool_calls: vec![ToolCall {
                id: id.into(),
                name: name.into(),
                arguments,
            }],
        })
    };
    let llm = ScriptedLlm::new(vec![
        call("c1", "find_affected_trips", json!({"horizon_hours": 72})),
        call(
            "c2",
            "simulate_cash",
            json!({"trip_id": trip_id, "option": {"kind": "cancel"}}),
        ),
        call(
            "c3",
            "submit_for_approval",
            json!({"options": [{"trip_id": trip_id, "kind": "cancel", "summary": "Batal karena gelombang 2,5 m"}]}),
        ),
        Ok(LlmResponse {
            content: Some("Draf siap diajukan.".into()),
            tool_calls: vec![],
        }),
    ]);

    let tools = AgentTools::new(pool.clone(), now());
    let out = run_agent(&pool, &llm, &tools, op_id, case.id, "Susun draf Kasus")
        .await
        .unwrap();
    assert_eq!(
        out,
        RunOutcome::Done {
            reply: "Draf siap diajukan.".into()
        }
    );

    let (kind, sim): (String, Value) = sqlx::query_as("SELECT kind, cash_simulation FROM trip_options WHERE operator_id = $1 AND case_id = $2 AND trip_id = $3")
        .bind(op_id).bind(case.id).bind(trip_id).fetch_one(&pool).await.unwrap();
    assert_eq!(kind, "cancel");
    assert_eq!(
        sim,
        json!({"all_join": {"held": 1500000, "out": 0, "vendor_lost": 200000}, "all_refund": {"held": 300000, "out": 1200000, "vendor_lost": 200000}, "mixed": {"held": 900000, "out": 600000, "vendor_lost": 200000}})
    );

    let outputs: Vec<Value> = sqlx::query_scalar("SELECT content->'output' FROM agent_messages WHERE operator_id = $1 AND case_id = $2 AND role = 'tool' ORDER BY seq")
        .bind(op_id).bind(case.id).fetch_all(&pool).await.unwrap();
    assert_eq!(outputs[0]["trips"][0]["vessel_id"], json!(vessel_id));
    assert_eq!(outputs[0]["trips"][0]["wave_max_m"], json!(2.5));
    assert_eq!(
        outputs[1]["per_participant"][0]["refund_amount"],
        json!(400000)
    );
    assert_eq!(
        outputs[1]["per_participant"][0]["voucher_amount"],
        json!(600000)
    );
    assert_eq!(
        outputs[1]["per_participant"][0]["allowed_choices"],
        json!(["voucher", "refund"])
    );
    assert_eq!(outputs[2]["case_status"], json!("draft"));
}

#[sqlx::test]
async fn tools_reject_other_operator_trip(pool: PgPool) {
    let (op_a, _trip_a, _) = seed_trip(&pool, "Sabang A").await;
    let (_op_b, trip_b, _) = seed_trip(&pool, "Sabang B").await;
    let cases = open_cases_for_snapshot(&pool, seed_snapshot(&pool).await, now())
        .await
        .unwrap()
        .opened;
    let case_a = cases.into_iter().find(|c| c.operator_id == op_a).unwrap();

    let call = |id: &str, name: &str, arguments: Value| {
        Ok(LlmResponse {
            content: Some("Coba akses trip lain.".into()),
            tool_calls: vec![ToolCall {
                id: id.into(),
                name: name.into(),
                arguments,
            }],
        })
    };
    let llm = ScriptedLlm::new(vec![
        call(
            "c1",
            "simulate_cash",
            json!({"trip_id": trip_b, "option": {"kind": "cancel"}}),
        ),
        call(
            "c2",
            "submit_for_approval",
            json!({"options": [{"trip_id": trip_b, "kind": "cancel", "summary": "Batal"}]}),
        ),
        call(
            "c3",
            "submit_for_approval",
            json!({"options": [{"trip_id": trip_b, "kind": "cancel", "summary": "Batal"}]}),
        ),
    ]);

    let tools = AgentTools::new(pool.clone(), now());
    let out = run_agent(&pool, &llm, &tools, op_a, case_a.id, "Susun draf")
        .await
        .unwrap();
    assert!(matches!(out, RunOutcome::NeedsManualHandling { .. }));

    let saved: i64 = sqlx::query_scalar("SELECT count(*) FROM trip_options WHERE operator_id = $1")
        .bind(op_a)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(saved, 0);
}
