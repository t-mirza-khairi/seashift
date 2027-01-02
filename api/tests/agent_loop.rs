#[allow(dead_code)]
mod common;

use common::{register, seed_case};
use seashift::agent::{
    RunOutcome, ToolExecutor, ToolOutput,
    llm::{LlmMessage, LlmResponse, ScriptedLlm, ToolCall},
    run_agent,
    tools::ParsedCall,
};

use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};
use std::sync::atomic::{AtomicUsize, Ordering};

struct FakeTools(AtomicUsize);

/// Kasus sungguhan, karena pesan agen wajib merujuk Kasus yang masih ada.
async fn new_case(pool: &PgPool) -> (Uuid, Uuid) {
    seashift::session::migrate(pool).await.unwrap();
    register(pool, "owner@uji.id", "Operator Uji").await;
    let seeded = seed_case(pool, "owner@uji.id").await;
    (seeded.operator_id, seeded.case_id)
}

impl ToolExecutor for FakeTools {
    async fn execute(
        &self,
        _op: Uuid,
        _case: Uuid,
        call: ParsedCall,
    ) -> Result<ToolOutput, String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(ToolOutput {
            output: json!({"trips": []}),
            args_summary: format!("argumen {}", call.name()),
            result_summary: "0 Trip Terdampak".into(),
        })
    }
}

#[sqlx::test]
async fn normal_flow_runs_tool_and_saves_trace(pool: PgPool) {
    let (op, case) = new_case(&pool).await;
    let llm = ScriptedLlm::new(vec![
        Ok(LlmResponse{
            content: Some("Mengecek trip yang terdampak gelombang".into()),
            tool_calls: vec![ToolCall {
                id: "c1".into(),
                name: "find_affected_trips".into(),
                arguments: json!({"horizon_hours": 72}),
            }],
        }),
        Ok(LlmResponse{content: Some("Draf selesai".into()), tool_calls: vec![]}),
    ]);

    let tools = FakeTools(AtomicUsize::new(0));

    let out = run_agent(&pool, &llm, &tools, op, case, "Pemicu BMKG baru").await.unwrap();
    assert_eq!(out, RunOutcome::Done {reply: "Draf selesai".into()});
    assert_eq!(tools.0.load(Ordering::SeqCst), 1);

    let trace: Value = sqlx::query_scalar(
        "SELECT content FROM agent_messages WHERE operator_id = $1 AND case_id = $2 AND role = 'tool'"
    )
        .bind(op).bind(case).fetch_one(&pool).await.unwrap();

    assert_eq!(trace["reason"], "Mengecek trip yang terdampak gelombang");
    assert_eq!(trace["result_summary"], "0 Trip Terdampak");
}

#[sqlx::test]
async fn repeated_invalid_args_trigger_manual_handling(pool: PgPool) {
    let (op, case) = new_case(&pool).await;
    let bad = || Ok(LlmResponse {
        content: None,
        tool_calls: vec![ToolCall{
            id: "bad".into(), name: "find_affected_trips".into(),
            arguments: json!({"horizon_hours": 0})
        }],
    });

    let llm = ScriptedLlm::new(vec![bad(), bad(), bad(), bad()]);
    let tools = FakeTools(AtomicUsize::new(0));

    let out = run_agent(&pool, &llm, &tools, op, case, "Pemicu").await.unwrap();
    assert!(matches!(out, RunOutcome::NeedsManualHandling{..}));
    assert_eq!(tools.0.load(Ordering::SeqCst), 0);

    let err_msg: Option<String> = sqlx::query_scalar(
        "SELECT content->'output'->>'error' FROM agent_messages WHERE operator_id = $1 AND case_id = $2 AND role = 'tool' LIMIT 1",
    ).bind(op).bind(case).fetch_one(&pool).await.unwrap();
    assert!(err_msg.as_deref().is_some_and(|s| !s.is_empty()));
}

#[sqlx::test]
async fn exceeding_step_limit_triggers_manual_handling(pool: PgPool) {
    let (op, case) = new_case(&pool).await;
    let step = |_| Ok(LlmResponse {
        content: None,
        tool_calls: vec![ToolCall{
            id: "s".into(), name: "find_affected_trips".into(),
            arguments: json!({"horizon_hours": 72}),
        }],
    });

    let llm = ScriptedLlm::new((0..16).map(step).collect());
    let tools = FakeTools(AtomicUsize::new(0));

    let out = run_agent(&pool, &llm, &tools, op, case, "Pemicu").await.unwrap();
    assert!(matches!(out, RunOutcome::NeedsManualHandling{..}));
    assert_eq!(tools.0.load(Ordering::SeqCst), 15);
}

#[sqlx::test]
async fn session_resumes_after_restart_and_isolates_operator(pool: PgPool) {
    let (op1, case) = new_case(&pool).await;
    let op2 = Uuid::from_u128(2);
    let tools = FakeTools(AtomicUsize::new(0));

    let llm1 = ScriptedLlm::new(vec![Ok(LlmResponse {
        content: Some("Draf 1 siap.".into()),
        tool_calls: vec![],
    })]);
    run_agent(&pool, &llm1, &tools, op1, case, "Pemicu awal").await.unwrap();

    let llm2 = ScriptedLlm::new(vec![Ok(LlmResponse {
        content: Some("Draf 2 diperbarui.".into()),
        tool_calls: vec![],
    })]);
    run_agent(&pool, &llm2, &tools, op1, case, "Owner menolak: cari tanggal lain").await.unwrap();

    let sent = &llm2.seen_calls()[0];
    assert!(matches!(&sent[0], LlmMessage::System { content } if content.contains("tool")));
    assert_eq!(sent.len(), 4);
    assert_eq!(sent[1], LlmMessage::User { content: "Pemicu awal".into() });
    assert!(seashift::agent::load_session(&pool, op2, case).await.unwrap().is_empty());
}

#[test]
fn summary_rules_exist_in_prompt_and_submit_tool() {
    let prompt = seashift::agent::SYSTEM_PROMPT;
    assert!(prompt.contains("summary"));
    assert!(prompt.contains("tidak terdampak menurut data"));
    assert!(prompt.contains("all_join") && prompt.contains("vendor_lost"));
    assert!(prompt.contains("tidak tersedia"));

    let defs = seashift::agent::tool_definitions();
    let submit = defs
        .iter()
        .find(|t| t["function"]["name"] == "submit_for_approval")
        .expect("definisi submit_for_approval wajib ada");

    let summary_desc = submit["function"]["parameters"]["properties"]["options"]["items"]
        ["properties"]["summary"]["description"]
        .as_str()
        .expect("properti summary wajib punya description");

    assert!(summary_desc.contains("Owner"));
    assert!(summary_desc.contains("Simulasi Kas"));
    assert!(!summary_desc.trim().is_empty());
}

#[test]
fn simulate_cash_and_submit_share_kind_schema() {
    let defs = seashift::agent::tool_definitions();
    let find = |name: &str| {
        defs.iter()
            .find(|t| t["function"]["name"] == name)
            .unwrap_or_else(|| panic!("definisi {name} wajib ada"))
    };

    let cash_kind =
        &find("simulate_cash")["function"]["parameters"]["properties"]["option"]["properties"]["kind"];
    let submit_kind = &find("submit_for_approval")["function"]["parameters"]["properties"]["options"]
        ["items"]["properties"]["kind"];

    assert_eq!(
        cash_kind,
        &json!({"type": "string", "enum": ["postpone", "swap_vessel", "reroute", "cancel"]})
    );
    assert_eq!(submit_kind, cash_kind);
}

#[test]
fn validate_tool_args_preserves_bounds_and_error_messages() {
    use seashift::agent::validate_tool_args;
    let id = Uuid::from_u128(1).to_string();

    assert_eq!(
        validate_tool_args("find_affected_trips", &json!("bukan-objek")).unwrap_err(),
        "argumen tool harus objek JSON"
    );
    assert_eq!(
        validate_tool_args("find_affected_trips", &json!({"horizon_hours": 0})).unwrap_err(),
        "horizon_hours harus di rentang 1..=168"
    );
    assert_eq!(
        validate_tool_args("find_affected_trips", &json!({"horizon_hours": 169})).unwrap_err(),
        "horizon_hours harus di rentang 1..=168"
    );
    assert!(validate_tool_args("find_affected_trips", &json!({"horizon_hours": 72})).is_ok());

    assert_eq!(
        validate_tool_args("find_weather_window", &json!({"trip_id": "bad", "search_days": 5}))
            .unwrap_err(),
        "trip_id bukan UUID valid"
    );
    assert_eq!(
        validate_tool_args("find_weather_window", &json!({"trip_id": id, "search_days": 31}))
            .unwrap_err(),
        "search_days harus di rentang 1..=30"
    );

    assert_eq!(
        validate_tool_args(
            "check_spare_vessels",
            &json!({"date": "10-01-2027", "min_wave_m": 2.0, "min_capacity": 5})
        )
        .unwrap_err(),
        "date harus YYYY-MM-DD"
    );
    assert_eq!(
        validate_tool_args(
            "check_spare_vessels",
            &json!({"date": "2027-01-10", "min_wave_m": -0.5, "min_capacity": 5})
        )
        .unwrap_err(),
        "min_wave_m tidak valid"
    );
    assert_eq!(
        validate_tool_args(
            "check_spare_vessels",
            &json!({"date": "2027-01-10", "min_wave_m": 2.0, "min_capacity": 501})
        )
        .unwrap_err(),
        "min_capacity harus di rentang 1..=500"
    );

    assert_eq!(
        validate_tool_args("list_alternative_routes", &json!({})).unwrap_err(),
        "trip_id wajib diisi"
    );

    assert_eq!(
        validate_tool_args("simulate_cash", &json!({"trip_id": id, "option": "x"})).unwrap_err(),
        "option wajib objek"
    );
    assert_eq!(
        validate_tool_args(
            "simulate_cash",
            &json!({"trip_id": id, "option": {"kind": "postpone", "new_departure_at": "besok"}})
        )
        .unwrap_err(),
        "new_departure_at bukan ISO 8601"
    );
    assert_eq!(
        validate_tool_args(
            "simulate_cash",
            &json!({"trip_id": id, "option": {"kind": "unknown"}})
        )
        .unwrap_err(),
        "kind harus postpone, swap_vessel, reroute, atau cancel"
    );

    assert_eq!(
        validate_tool_args("submit_for_approval", &json!({"options": []})).unwrap_err(),
        "options wajib array tidak kosong"
    );
    assert_eq!(
        validate_tool_args(
            "submit_for_approval",
            &json!({"options": [{"trip_id": id, "kind": "cancel", "summary": "   "}]})
        )
        .unwrap_err(),
        "summary wajib diisi"
    );

    assert_eq!(
        validate_tool_args("read_notice", &json!({"notice_id": "x"})).unwrap_err(),
        "notice_id bukan UUID valid"
    );
    assert_eq!(
        validate_tool_args("tidak_ada", &json!({})).unwrap_err(),
        "tool tidak dikenal: tidak_ada"
    );
}

#[test]
fn summary_enforces_max_length_and_system_prompt_guards_injection() {
    use seashift::agent::validate_tool_args;
    let id = Uuid::from_u128(1).to_string();

    let ok_summary = "a".repeat(500);
    assert!(
        validate_tool_args(
            "submit_for_approval",
            &json!({"options": [{"trip_id": id, "kind": "cancel", "summary": ok_summary}]}),
        )
        .is_ok()
    );

    let too_long = "a".repeat(501);
    assert!(
        validate_tool_args(
            "submit_for_approval",
            &json!({"options": [{"trip_id": id, "kind": "cancel", "summary": too_long}]}),
        )
        .is_err()
    );

    let defs = seashift::agent::tool_definitions();
    let submit = defs
        .iter()
        .find(|t| t["function"]["name"] == "submit_for_approval")
        .unwrap();
    assert_eq!(
        submit["function"]["parameters"]["properties"]["options"]["items"]["properties"]
            ["summary"]["maxLength"],
        json!(500)
    );
    assert!(seashift::agent::SYSTEM_PROMPT.contains("data tak tepercaya"));
}
