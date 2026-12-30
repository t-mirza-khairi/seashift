use seashift::{
    agent::{RunOutcome, ToolExecutor, ToolOutput, run_agent},
    llm::{LlmMessage, LlmResponse, ScriptedLlm, ToolCall},
};

use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};
use std::sync::atomic::{AtomicUsize, Ordering};

struct FakeTools(AtomicUsize);

impl ToolExecutor for FakeTools {
    async fn execute(
        &self, _op: Uuid, _case: Uuid, name: &str, _args: &Value,
    ) -> Result<ToolOutput, String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(ToolOutput{
            output: json!({"trips": []}),
            args_summary: format!("argumen {name}"),
            result_summary: "0 Trip Terdampak".into()
        })
    }
}

#[sqlx::test]
async fn normal_flow_runs_tool_and_saves_trace(pool: PgPool) {
    let (op, case) = (Uuid::from_u128(1), Uuid::from_u128(10));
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
    let (op, case) = (Uuid::from_u128(1), Uuid::from_u128(11));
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
    let (op, case) = (Uuid::from_u128(1), Uuid::from_u128(12));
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
    let (op1, op2, case) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(13));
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
