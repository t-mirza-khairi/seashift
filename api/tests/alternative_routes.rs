use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use seashift::agent::{RunOutcome, run_agent};
use seashift::agent::llm::{LlmResponse, ScriptedLlm, ToolCall};
use seashift::agent::tools::AgentTools;
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 1, 10, 0, 0, 0).unwrap()
}

struct TripBFixture {
    op_id: Uuid,
    case_id: Uuid,
    trip_id: Uuid,
    rondo_route_id: Uuid,
    combo_route_id: Uuid,
    rubiah_iboih_id: Uuid,
}

async fn add_route(
    pool: &PgPool,
    op_id: Uuid,
    name: &str,
    dests: &[Uuid],
    extra_cost: i64,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO routes (operator_id, name, destination_ids, extra_cost) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(op_id).bind(name).bind(dests).bind(extra_cost)
    .fetch_one(pool).await.unwrap()
}

async fn add_dest(pool: &PgPool, op_id: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO destinations (operator_id, name, sea_area_code) VALUES ($1, $2, 'P.A.04') RETURNING id",
    )
    .bind(op_id).bind(name).fetch_one(pool).await.unwrap()
}

async fn seed_trip_b(
    pool: &PgPool,
    op_name: &str,
    email: &str,
    closed_vessels: &[&str],
) -> TripBFixture {
    let op_id: Uuid = sqlx::query_scalar("INSERT INTO operators (name) VALUES ($1) RETURNING id")
        .bind(op_name)
        .fetch_one(pool)
        .await
        .unwrap();
    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (operator_id, email, password_hash, role) VALUES ($1, $2, 'hash', 'owner') RETURNING id",
    ).bind(op_id).bind(email).fetch_one(pool).await.unwrap();
    sqlx::query("INSERT INTO cancellation_policies (operator_id) VALUES ($1)")
        .bind(op_id)
        .execute(pool)
        .await
        .unwrap();
    let vessel_id: Uuid = sqlx::query_scalar(
        "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m) VALUES ($1, 'KM Diving', 'cabin', 12, 2.5) RETURNING id",
    ).bind(op_id).fetch_one(pool).await.unwrap();
    let (rondo, rubiah, iboih) = (
        add_dest(pool, op_id, "Pulau Rondo").await,
        add_dest(pool, op_id, "Pulau Rubiah").await,
        add_dest(pool, op_id, "Iboih").await,
    );
    let rondo_route_id = add_route(pool, op_id, "Pulau Rondo", &[rondo], 0).await;
    let combo_route_id = add_route(pool, op_id, "Rondo–Rubiah", &[rondo, rubiah], 50_000).await;
    let rubiah_iboih_id = add_route(pool, op_id, "Rubiah–Iboih", &[rubiah, iboih], 150_000).await;
    let trip_id: Uuid = sqlx::query_scalar(
        "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at) VALUES ($1, $2, $3, $4) RETURNING id",
    ).bind(op_id).bind(rondo_route_id).bind(vessel_id).bind(now() + TimeDelta::hours(12)).fetch_one(pool).await.unwrap();
    sqlx::query("INSERT INTO participants (operator_id, trip_id, name, whatsapp, amount_paid) VALUES ($1, $2, 'Budi', '628111111111', 1000000), ($1, $2, 'Siti', '628222222222', 1000000)")
        .bind(op_id).bind(trip_id).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO vendor_costs (operator_id, trip_id, name, amount, refundable) VALUES ($1, $2, 'Katering', 200000, false)")
        .bind(op_id).bind(trip_id).execute(pool).await.unwrap();
    let notice_id: Uuid = sqlx::query_scalar(
        "INSERT INTO sailing_notices (operator_id, file_path, status, closed_destination_ids, closed_vessel_types, valid_from, valid_until, confidence, confirmed_by) VALUES ($1, 'notices/rondo.png', 'confirmed', $2, $3, $4, $5, 'high', $6) RETURNING id",
    ).bind(op_id).bind(vec![rondo]).bind(closed_vessels).bind(now()).bind(now() + TimeDelta::hours(48)).bind(user_id).fetch_one(pool).await.unwrap();
    let trigger_id: Uuid = sqlx::query_scalar("INSERT INTO triggers (operator_id, kind, notice_id) VALUES ($1, 'sailing_notice', $2) RETURNING id")
        .bind(op_id).bind(notice_id).fetch_one(pool).await.unwrap();
    let case_id: Uuid = sqlx::query_scalar(
        "INSERT INTO cases (operator_id, trigger_id, status) VALUES ($1, $2, 'draft') RETURNING id",
    )
    .bind(op_id)
    .bind(trigger_id)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO case_trips (case_id, trip_id, operator_id, active) VALUES ($1, $2, $3, true)",
    )
    .bind(case_id)
    .bind(trip_id)
    .bind(op_id)
    .execute(pool)
    .await
    .unwrap();
    TripBFixture {
        op_id,
        case_id,
        trip_id,
        rondo_route_id,
        combo_route_id,
        rubiah_iboih_id,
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
async fn trip_b_reroutes_rondo_to_rubiah_iboih(pool: PgPool) {
    let fx = seed_trip_b(&pool, "Sabang A", "a@sabang.id", &[]).await;
    let _other = seed_trip_b(&pool, "Sabang B", "b@sabang.id", &[]).await;

    let llm = ScriptedLlm::new(vec![
        call("c1", "find_affected_trips", json!({"horizon_hours": 72})),
        call(
            "c2",
            "list_alternative_routes",
            json!({"trip_id": fx.trip_id}),
        ),
        call(
            "c3",
            "simulate_cash",
            json!({"trip_id": fx.trip_id, "option": {"kind": "reroute", "new_route_id": fx.rubiah_iboih_id}}),
        ),
        call(
            "c4",
            "submit_for_approval",
            json!({"options": [{"trip_id": fx.trip_id, "kind": "reroute", "new_route_id": fx.rubiah_iboih_id, "summary": "Alih rute ke Rubiah–Iboih"}]}),
        ),
        Ok(LlmResponse {
            content: Some("Draf alih rute siap.".into()),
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
        "Susun draf Trip B",
    )
    .await
    .unwrap();
    assert_eq!(
        out,
        RunOutcome::Done {
            reply: "Draf alih rute siap.".into()
        }
    );

    let outputs: Vec<Value> = sqlx::query_scalar(
        "SELECT content->'output' FROM agent_messages WHERE operator_id = $1 AND case_id = $2 AND role = 'tool' ORDER BY seq",
    ).bind(fx.op_id).bind(fx.case_id).fetch_all(&pool).await.unwrap();
    assert_eq!(
        outputs[0]["trips"][0]["reason"],
        json!("notice_destination")
    );
    assert_eq!(
        outputs[1],
        json!({"routes": [{"route_id": fx.rubiah_iboih_id, "name": "Rubiah–Iboih", "extra_cost": 150000}]})
    );

    let (kind, new_route_id, sim): (String, Option<Uuid>, Value) = sqlx::query_as(
        "SELECT kind, new_route_id, cash_simulation FROM trip_options WHERE operator_id = $1 AND case_id = $2 AND trip_id = $3",
    ).bind(fx.op_id).bind(fx.case_id).bind(fx.trip_id).fetch_one(&pool).await.unwrap();
    assert_eq!(
        (kind.as_str(), new_route_id),
        ("reroute", Some(fx.rubiah_iboih_id))
    );
    assert_eq!(
        sim,
        json!({"all_join": {"held": 2000000, "out": 150000, "vendor_lost": 0}, "all_refund": {"held": 0, "out": 2000000, "vendor_lost": 200000}, "mixed": {"held": 1000000, "out": 1150000, "vendor_lost": 0}})
    );
}

#[sqlx::test]
async fn rejects_invented_foreign_or_affected_route(pool: PgPool) {
    let fx = seed_trip_b(&pool, "Sabang A", "a@sabang.id", &[]).await;
    let other = seed_trip_b(&pool, "Sabang B", "b@sabang.id", &[]).await;
    let llm = ScriptedLlm::new(vec![
        call(
            "c1",
            "simulate_cash",
            json!({"trip_id": fx.trip_id, "option": {"kind": "reroute", "new_route_id": fx.rondo_route_id}}),
        ),
        call(
            "c2",
            "list_alternative_routes",
            json!({"trip_id": fx.trip_id}),
        ),
        call(
            "c3",
            "simulate_cash",
            json!({"trip_id": fx.trip_id, "option": {"kind": "reroute", "new_route_id": Uuid::new_v4()}}),
        ),
        call(
            "c4",
            "simulate_cash",
            json!({"trip_id": fx.trip_id, "option": {"kind": "reroute", "new_route_id": other.rubiah_iboih_id}}),
        ),
        call(
            "c5",
            "submit_for_approval",
            json!({"options": [{"trip_id": fx.trip_id, "kind": "reroute", "new_route_id": fx.combo_route_id, "summary": "Rute terdampak"}]}),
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
}

#[sqlx::test]
async fn returns_empty_routes_when_vessel_type_is_closed(pool: PgPool) {
    let fx = seed_trip_b(&pool, "Sabang C", "c@sabang.id", &["cabin"]).await;
    let llm = ScriptedLlm::new(vec![
        call(
            "c1",
            "list_alternative_routes",
            json!({"trip_id": fx.trip_id}),
        ),
        Ok(LlmResponse {
            content: Some("Tidak ada rute alternatif.".into()),
            tool_calls: vec![],
        }),
    ]);

    let tools = AgentTools::new(pool.clone(), now());
    run_agent(&pool, &llm, &tools, fx.op_id, fx.case_id, "Cari rute")
        .await
        .unwrap();
    let out: Value = sqlx::query_scalar(
        "SELECT content->'output' FROM agent_messages WHERE operator_id = $1 AND case_id = $2 AND role = 'tool'",
    ).bind(fx.op_id).bind(fx.case_id).fetch_one(&pool).await.unwrap();
    assert_eq!(out, json!({"routes": []}));
}
