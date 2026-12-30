use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};
use std::{
    collections::{HashSet, VecDeque},
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
};

use crate::trace::{TraceHub, TraceStep};

pub const MAX_STEPS: usize = 15;
pub const MAX_CONSECUTIVE_ERRORS: usize = 3;
pub const DEFAULT_MODEL: &str = "deepseek-flash";
pub const DEFAULT_BASE_URL: &str = "https://api.deepseek.com/v1";


pub const SYSTEM_PROMPT: &str = "\
Kamu adalah agen penjadwalan ulang trip bahari Seashift.
Aturan wajib:
1. Semua angka (tinggi gelombang, kapasitas, nominal refund/voucher, dan Simulasi Kas) WAJIB berasal dari hasil tool. Dilarang menghitung atau mengarang angka sendiri.
2. Jangan pernah menyebut sebuah Trip \"aman\"; gunakan istilah \"tidak terdampak menurut data\". Keputusan berlayar tetap milik KSOP dan nakhoda.
3. Jangan pernah mengarang Rute atau Kapal di luar hasil tool.
4. Setiap kali memanggil tool, tuliskan tepat satu kalimat singkat alasan dalam Bahasa Indonesia tanpa rantai pikir panjang.
5. Gunakan hanya tool yang tersedia. Jika tool mengembalikan {\"error\": ...}, perbaiki argumen sesuai kontrak.
6. Field summary pada setiap Opsi Trip di submit_for_approval ditujukan untuk dibaca Owner dalam Bahasa Indonesia menggunakan istilah: tunda, ganti Kapal, alih Rute, batal, Trip, Kapal, Rute, Peserta, Destinasi, Perairan, Maklumat Pelayaran. Dilarang mencampur istilah Inggris atau kode seperti Postpone, swap_vessel, reroute, cancel.
7. Isi summary cukup 1-2 kalimat alasan operasional singkat (misalnya ketersediaan Kapal, kapasitas, batas gelombang, jendela cuaca, atau alasan bila suatu jenis opsi tidak tersedia). Dilarang menulis nominal rupiah Simulasi Kas atau nama field seperti all_join, all_refund, mixed, held, out, vendor_lost karena tabel Simulasi Kas tampil terpisah.
";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value
}

#[derive(Debug, Clone, PartialEq)]
pub enum LlmMessage {
    System {content: String},
    User {content: String},
    Assistant {content: Option<String>, tool_calls: Vec<ToolCall>},
    Tool {tool_call_id: String, name: String, content: Value},
    UserAttachment{text: String, media_type: String, data_base64: String}
}

#[derive(Debug, Clone, PartialEq)]
pub struct LlmResponse {
    pub content: Option<String>,
    pub tool_calls: Vec<ToolCall>
}

#[derive(Debug, Clone)]
pub struct ToolOutput {
    pub output: Value,
    pub args_summary: String,
    pub result_summary: String
}

#[derive(Debug, Clone, PartialEq)]
pub enum RunOutcome {
    Done {reply: String},
    NeedsManualHandling {reason: String}
}

pub trait LlmClient {
    fn chat(
        &self,
        message: &[LlmMessage],
        tools: &[Value],
    ) -> impl Future<Output = Result<LlmResponse, String>> + Send;
}

pub struct ScriptedLlm {
    responses: Mutex<VecDeque<Result<LlmResponse, String>>>,
    seen: Mutex<Vec<Vec<LlmMessage>>>
}

impl ScriptedLlm {
    pub fn new(responses: Vec<Result<LlmResponse, String>>) -> Self {
        Self {
            responses: Mutex::new(responses.into()),
            seen: Mutex::new(Vec::new())
        }
    }

    pub fn seen_calls(&self) -> Vec<Vec<LlmMessage>> {
        self.seen.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl LlmClient for ScriptedLlm {
    async fn chat(&self, message: &[LlmMessage], _tools: &[Value]) -> Result<LlmResponse, String> {
        let Ok(mut seen) = self.seen.lock() else {
            return Err("mutex ScriptedLlm rusak".into())
        };
        seen.push(message.to_vec());
        let Ok(mut queue) = self.responses.lock() else {
            return Err("mutex ScriptedLlm rusak".into())
        };
        queue.pop_front().unwrap_or_else(|| Err("skrip LLM habis".into()))
    }
}

type BoxChatFuture<'a> = Pin<Box<dyn Future<Output = Result<LlmResponse, String>> + Send + 'a>>;

trait ErasedLlm: Send + Sync {
    fn chat_boxed<'a>(
        &'a self,
        message: &'a [LlmMessage],
        tools: &'a [Value],
    ) -> BoxChatFuture<'a>;
}

impl<T: LlmClient + Send + Sync> ErasedLlm for T {
    fn chat_boxed<'a>(
        &'a self,
        message: &'a [LlmMessage],
        tools: &'a [Value],
    ) -> BoxChatFuture<'a> {
        Box::pin(self.chat(message, tools))
    }
}

#[derive(Clone)]
pub struct SharedLlm(Arc<dyn ErasedLlm>);

impl SharedLlm {
    pub fn new<T: LlmClient + Send + Sync + 'static>(client: T) -> Self {
        Self(Arc::new(client))
    }
}

impl LlmClient for SharedLlm {
    async fn chat(&self, message: &[LlmMessage], tools: &[Value]) -> Result<LlmResponse, String> {
        self.0.chat_boxed(message, tools).await
    }
}

pub struct DeepSeekClient {
    http: reqwest::Client,
    base_url: String,
    api_key: String,
    model: String,
}

impl DeepSeekClient {
    pub fn new(api_key: String) -> Self {
        Self::with_config(DEFAULT_BASE_URL.into(), api_key, DEFAULT_MODEL.into())
    }

    pub fn with_config(base_url: String, api_key: String, model: String) -> Self {
        Self {
            http: reqwest::Client::new(),
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key,
            model,
        }
    }

    pub fn from_env() -> Option<Self> {
        let api_key = std::env::var("LLM_API_KEY").ok()?.trim().to_string();
        if api_key.is_empty() {
            return None;
        }
        let base_url = std::env::var("LLM_BASE_URL")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.into());
        let model = std::env::var("LLM_MODEL")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| DEFAULT_MODEL.into());
        Some(Self::with_config(base_url, api_key, model))
    }
}

fn to_openai_message(msg: &LlmMessage) -> Value {
    match msg {
        LlmMessage::System {content} => json!({"role": "system", "content": content}),
        LlmMessage::User {content } => json!({"role": "user", "content": content}),
        LlmMessage::Tool {tool_call_id, content, ..} => {
            json!({"role": "tool", "tool_call_id": tool_call_id, "content": content.to_string()})
        }
        LlmMessage::Assistant {content, tool_calls} if tool_calls.is_empty() => {
            json!({"role": "assistant", "content": content.as_deref().unwrap_or("")})
        }
        LlmMessage::Assistant {content, tool_calls} => {
            let calls: Vec<Value> = tool_calls.iter().map(|tc| json!({
                "id": tc.id,
                "type": "function",
                "function": {"name": tc.name, "arguments": tc.arguments.to_string()},
            })).collect();
            json!({"role": "assistant", "content": content, "tool_calls": calls})
        }
        LlmMessage::UserAttachment {text, media_type, data_base64} => {
            let data_url = format!("data:{media_type};base64,{data_base64}");
            let part = if media_type == "application/pdf" {
                json!({"type": "file", "file": {"filename": "maklumat.pdf", "file_data": data_url}})
            } else {
                json!({"type": "image_url", "image_url": {"url": data_url}})
            };
            json!({"role": "user", "content": [{"type": "text", "text": text}, part]})
        }
    }
}

#[derive(Deserialize)]
struct ChatCompletion { choices: Vec<Choice>, usage: Option<Usage>}

// default: penyedia yang tidak mengirim salah satu angka tidak boleh menggagalkan balasan agen.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Usage {prompt_tokens: u64, prompt_cache_hit_tokens: u64, completion_tokens: u64}

#[derive(Deserialize)]
struct Choice {message: RawMessage}

#[derive(Deserialize)]
struct RawMessage {content: Option<String>, tool_calls: Option<Vec<RawToolCall>>}

#[derive(Deserialize)]
struct RawToolCall {id: String, function: RawFunction}

#[derive(Deserialize)]
struct RawFunction {name: String, arguments: String}

impl LlmClient for DeepSeekClient {
    async fn chat(&self, message: &[LlmMessage], tools: &[Value]) -> Result<LlmResponse, String> {
        let mut body = json!({
            "model": self.model,
            "messages": message.iter().map(to_openai_message).collect::<Vec<_>>(),
        });
        if !tools.is_empty() {
            body["tools"] = json!(tools)
        }
        let res = self.http
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(&self.api_key)
            .timeout(std::time::Duration::from_secs(60))
            .json(&body)
            .send().await.map_err(|e| format!("LLM tidak terjangkau: {e}"))?;
        if !res.status().is_success() {
            return Err(format!("LLM menjawab {}", res.status()))
        }
        let parsed: ChatCompletion = res.json().await.map_err(|e| format!("response LLM tidak terbaca: {e}"))?;
        if let Some(u) = &parsed.usage {
            println!("token LLM: model={} masuk={} cache={} keluar={}", self.model, u.prompt_tokens, u.prompt_cache_hit_tokens, u.completion_tokens);
        }
        let msg = parsed.choices.into_iter().next().ok_or("response LLM kosong")?.message;
        let mut tool_calls = Vec::new();
        for tc in msg.tool_calls.unwrap_or_default() {
            let arguments = serde_json::from_str(&tc.function.arguments)
                .map_err(|e| format!("argument tool '{}' bukan JSON valid: {e}", tc.function.name))?;
            tool_calls.push(ToolCall{id: tc.id, name: tc.function.name, arguments});
        }
        Ok(LlmResponse{ content: msg.content, tool_calls })
    }
}

pub trait ToolExecutor {
    fn execute(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        name: &str,
        args: &Value,
    ) -> impl Future<Output = Result<ToolOutput, String>> + Send;
}

fn tool_def(name: &str, description: &str, parameters: Value) -> Value {
    json!({
        "type": "function",
        "function": {"name": name, "description": description, "parameters": parameters},
    })
}

pub fn tool_definitions() -> Vec<Value> {
    let option_props = json!({
        "kind" : {"type": "string", "enum": ["postpone", "swap_vessel", "reroute", "cancel"]},
        "new_departure_at": {"type": "string"}, "new_vessel_id": {"type": "string"}, "new_route_id": {"type": "string"}
    });

    vec![
        tool_def("find_affected_trips", "Cari Trip Terdampak dalam horizon jam, beserta jumlah Pesertanya (participant_count).",
        json!({"type": "object", "required": ["horizon_hours"], "properties": {"horizon_hours": {"type": "integer"}}})),
        tool_def("find_weather_window", "Cari tanggal yang tidak terdampak menurut data dan Kapal Trip kosong.",
        json!({"type": "object", "required": ["trip_id", "search_days"], "properties":
            {"trip_id": {"type": "string"}, "search_days": {"type": "integer"}}})),
        tool_def("check_spare_vessels", "Cari kapal cadangan milik Operator yang kosong. Isi min_capacity dengan participant_count Trip dari find_affected_trips.",
        json!({"type": "object", "required": ["date", "min_wave_m", "min_capacity"],"properties":
            {"date": {"type": "string"}, "min_wave_m": {"type": "number"}, "min_capacity": {"type": "integer"}}})),
        tool_def("list_alternative_routes", "Daftar Rute alternatif milik Operator yang tidak terdampak.",
        json!({"type": "object", "required": ["trip_id"], "properties": {"trip_id": {"type": "string"}}})),
        tool_def("simulate_cash", "Hitung Simulasi Kas Tiga skenario untuk satu Opsi Trip.",
        json!({"type": "object", "required": ["trip_id", "option"], "properties":
            {"trip_id": {"type": "string"}, "option": {"type": "object", "required": ["kind"], "properties": option_props}}})),
        tool_def(
            "submit_for_approval",
            "Simpan draf Opsi Trip agar siap diajukan ke Owner. Tulis summary sebagai alasan operasional singkat untuk Owner tanpa nominal atau nama field Simulasi Kas.",
            json!({
                "type": "object",
                "required": ["options"],
                "properties": {
                    "options": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["trip_id", "kind", "summary"],
                            "properties": {
                                "trip_id": {"type": "string"},
                                "kind": {"type": "string"},
                                "new_departure_at": {"type": "string"},
                                "new_vessel_id": {"type": "string"},
                                "new_route_id": {"type": "string"},
                                "summary": {
                                    "type": "string",
                                    "description": "Alasan operasional singkat 1-2 kalimat dalam Bahasa Indonesia untuk Owner (contoh: 'KM Weh Jaya kosong pada 30 Des dan muat 12 orang. Batas gelombangnya 3 m.' atau alasan bila opsi lain tidak tersedia). Pakai 'tidak terdampak menurut data', bukan 'aman'. Dilarang memuat nominal Simulasi Kas atau istilah kode seperti all_join, held, vendor_lost, Postpone."
                                }
                            }
                        }
                    }
                }
            }),
        ),
        tool_def("read_notice", "Baca hasil ekstraksi Maklumat Pelayaran.",
        json!({"type": "object", "required": ["notice_id"], "properties": {"notice_id": {"type": "string"}}})),
    ]
}

fn req_uuid(args: &Value, key: &str) -> Result<(), String> {
    let raw = args.get(key).and_then(Value::as_str).ok_or_else(|| format!("{key} wajib diisi"))?;
    Uuid::parse_str(raw).map(|_| ()).map_err(|_| format!("{key} bukan UUID valid"))
}

fn req_i64(args: &Value, key: &str, min: i64, max: i64) -> Result<(), String> {
    let n = args.get(key).and_then(Value::as_i64).ok_or_else(|| format!("{key} harus integer"))?;
    if (min..=max).contains(&n) {Ok(())} else { Err(format!("{key} harus di rentang {min}..={max}"))}
}

fn validate_option_kind(obj: &Value) -> Result<(), String> {
    match obj.get("kind").and_then(Value::as_str) {
        Some("postpone") => {
            let dt = obj.get("new_departure_at").and_then(Value::as_str).ok_or("new_departure_at wajib")?;
            DateTime::parse_from_rfc3339(dt).map(|_| ()).map_err(|_| "new_departure_at bukan ISO 8601".into())
        }
        Some("swap_vessel") => req_uuid(obj, "new_vessel_id"),
        Some("reroute") => req_uuid(obj, "new_route_id"),
        Some("cancel") => Ok(()),
        _ => Err("kind harus postpone, swap_vessel, reroute, atau cancel".into())

    }
}

pub fn validate_tool_args(name: &str, args: &Value) -> Result<(), String> {
    if !args.is_object() {
        return Err("argumen tool harus objek JSON".into())
    }
    match name {
        "find_affected_trips" => req_i64(args, "horizon_hours", 1, 168),
        "find_weather_window" => {
            req_uuid(args, "trip_id")?;
            req_i64(args, "search_days", 1, 30)
        }
        "check_spare_vessels" => {
            let date = args.get("date").and_then(Value::as_str).ok_or("date wajib diisi")?;
            NaiveDate::parse_from_str(date, "%Y-%m-%d").map_err(|_| "date harus YYYY-MM-DD")?;
            let wave = args.get("min_wave_m").and_then(Value::as_f64).ok_or("min_wave_m harus angka")?;

            if !wave.is_finite() || wave < 0.0 { return Err("min_wave_m tidak valid".into()); }
            req_i64(args, "min_capacity", 1, 500)
        }
        "list_alternative_routes" => req_uuid(args, "trip_id"),
        "simulate_cash" => {
            req_uuid(args, "trip_id")?;
            let opt = args.get("option").filter(|v| v.is_object()).ok_or("option wajib objek")?;
            validate_option_kind(opt)
        }
        "submit_for_approval" => {
            let items = args.get("options").and_then(Value::as_array).filter(|a| !a.is_empty())
                .ok_or("options wajib array tidak kosong")?;

            for item in items {
                req_uuid(item, "trip_id")?;
                validate_option_kind(item)?;
                if item.get("summary").and_then(Value::as_str).is_none_or(|s| s.trim().is_empty()) {
                    return Err("summary wajib diisi".into());
                }
            }
            Ok(())
        }
        "read_notice" => req_uuid(args, "notice_id"),
        other => Err(format!("tool tidak dikenal: {other}"))
    }
}

pub async fn load_session(
    pool: &PgPool, operator_id: Uuid, case_id: Uuid
) -> Result<Vec<LlmMessage>, sqlx::Error> {
    let rows: Vec<(String, Value)> = sqlx::query_as(
        "SELECT role, content FROM agent_messages
            WHERE operator_id = $1 AND case_id = $2 ORDER BY seq ASC",
    )
        .bind(operator_id).bind(case_id).fetch_all(pool).await?;

    let mut messages = Vec::with_capacity(rows.len());
    for (role, c) in rows {
        let msg = match role.as_str() {
            "user" => LlmMessage::User {content: c["text"].as_str().unwrap_or_default().into()},
            "assistant" => LlmMessage::Assistant {
                content: c["text"].as_str().map(str::to_string),
                tool_calls: serde_json::from_value(c["tool_calls"].clone()).unwrap_or_default(),
            },
            "tool" => LlmMessage::Tool {
                tool_call_id: c["tool_call_id"].as_str().unwrap_or_default().into(),
                name: c["tool"].as_str().unwrap_or_default().into(),
                content: c["output"].clone(),
            },
            other => return Err(sqlx::Error::Decode(format!("role tidak dikenal: {other}").into())),
        };
        messages.push(msg)
    }
    Ok(messages)
}

async fn save_message(
    pool: &PgPool,
    operator_id: Uuid,
    case_id: Uuid,
    seq: i32,
    role: &str,
    content: &Value,
) -> Result<DateTime<Utc>, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO agent_messages (operator_id, case_id, seq, role, content)
         VALUES ($1, $2, $3, $4, $5) RETURNING created_at",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(seq)
    .bind(role)
    .bind(content)
    .fetch_one(pool)
    .await
}

fn pending_tool_calls(history: &[LlmMessage]) -> (String, Vec<ToolCall>) {
    let mut answered = HashSet::new();
    for msg in history.iter().rev() {
        match msg {
            LlmMessage::Tool { tool_call_id, .. } => {
                answered.insert(tool_call_id.as_str());
            }
            LlmMessage::Assistant { content, tool_calls } if !tool_calls.is_empty() => {
                let remaining: Vec<ToolCall> = tool_calls
                    .iter()
                    .filter(|tc| !answered.contains(tc.id.as_str()))
                    .cloned()
                    .collect();
                return (content.clone().unwrap_or_default(), remaining);
            }
            _ => break,
        }
    }
    (String::new(), Vec::new())
}

#[allow(clippy::too_many_arguments)]
async fn execute_tool_batch(
    pool: &PgPool,
    tools: &impl ToolExecutor,
    trace_hub: Option<&TraceHub>,
    operator_id: Uuid,
    case_id: Uuid,
    next_seq: &mut i32,
    messages: &mut Vec<LlmMessage>,
    consecutive_errors: &mut usize,
    reason: &str,
    calls: Vec<ToolCall>,
) -> Result<Option<RunOutcome>, sqlx::Error> {
    for call in calls {
        let exec = match validate_tool_args(&call.name, &call.arguments) {
            Ok(()) => tools.execute(operator_id, case_id, &call.name, &call.arguments).await,
            Err(err) => Err(err),
        };

        let (output, args_summary, result_summary, failed) = match exec {
            Ok(out) => {
                *consecutive_errors = 0;
                (out.output, out.args_summary, out.result_summary, None)
            }
            Err(err) => {
                *consecutive_errors += 1;
                (
                    json!({"error": err}),
                    "argumen/eksekusi gagal".into(),
                    err.clone(),
                    Some(err),
                )
            }
        };
        let step_seq = *next_seq;
        let saved_at = save_message(
            pool,
            operator_id,
            case_id,
            step_seq,
            "tool",
            &json!({
                "tool_call_id": call.id, "tool": call.name, "output": output,
                "args_summary": args_summary, "result_summary": result_summary, "reason": reason,
            }),
        )
        .await?;
        *next_seq += 1;

        if let Some(hub) = trace_hub {
            hub.publish_step(
                operator_id,
                TraceStep {
                    case_id,
                    seq: step_seq,
                    tool: call.name.clone(),
                    args_summary,
                    result_summary,
                    reason: reason.to_string(),
                    at: saved_at,
                },
            );
        }

        messages.push(LlmMessage::Tool {
            tool_call_id: call.id,
            name: call.name,
            content: output,
        });

        if let Some(err) = failed
            && *consecutive_errors >= MAX_CONSECUTIVE_ERRORS
        {
            return Ok(Some(RunOutcome::NeedsManualHandling {
                reason: format!("error berulang: {err}"),
            }));
        }
    }
    Ok(None)
}

pub async fn run_agent(
    pool: &PgPool,
    llm: &impl LlmClient,
    tools: &impl ToolExecutor,
    operator_id: Uuid,
    case_id: Uuid,
    prompt: &str,
) -> Result<RunOutcome, sqlx::Error> {
    run_agent_with_trace(pool, llm, tools, None, operator_id, case_id, prompt).await
}

pub async fn run_agent_with_trace(
    pool: &PgPool,
    llm: &impl LlmClient,
    tools: &impl ToolExecutor,
    trace_hub: Option<&TraceHub>,
    operator_id: Uuid,
    case_id: Uuid,
    prompt: &str,
) -> Result<RunOutcome, sqlx::Error> {
    let history = load_session(pool, operator_id, case_id).await?;
    let mut next_seq = history.len() as i32 + 1;
    let (pending_reason, pending_calls) = pending_tool_calls(&history);
    let mut messages = vec![LlmMessage::System {
        content: SYSTEM_PROMPT.into(),
    }];
    messages.extend(history);

    let mut consecutive_errors = 0usize;

    if !pending_calls.is_empty()
        && let Some(outcome) = execute_tool_batch(
            pool,
            tools,
            trace_hub,
            operator_id,
            case_id,
            &mut next_seq,
            &mut messages,
            &mut consecutive_errors,
            &pending_reason,
            pending_calls,
        )
        .await?
    {
        return Ok(outcome);
    }

    if !prompt.trim().is_empty() {
        save_message(
            pool,
            operator_id,
            case_id,
            next_seq,
            "user",
            &json!({"text": prompt}),
        )
        .await?;
        next_seq += 1;
        messages.push(LlmMessage::User {
            content: prompt.into(),
        });
    }

    let defs = tool_definitions();

    for _ in 0..MAX_STEPS {
        let res = match llm.chat(&messages, &defs).await {
            Ok(r) => r,
            Err(err) => {
                consecutive_errors += 1;
                if consecutive_errors >= MAX_CONSECUTIVE_ERRORS {
                    return Ok(RunOutcome::NeedsManualHandling {
                        reason: format!("gagal panggil LLM: {err}"),
                    });
                }
                continue;
            }
        };
        save_message(
            pool,
            operator_id,
            case_id,
            next_seq,
            "assistant",
            &json!({"text": res.content, "tool_calls": res.tool_calls}),
        )
        .await?;
        next_seq += 1;
        messages.push(LlmMessage::Assistant {
            content: res.content.clone(),
            tool_calls: res.tool_calls.clone(),
        });

        if res.tool_calls.is_empty() {
            return Ok(RunOutcome::Done {
                reply: res.content.unwrap_or_default(),
            });
        }

        let reason = res.content.as_deref().unwrap_or("");
        if let Some(outcome) = execute_tool_batch(
            pool,
            tools,
            trace_hub,
            operator_id,
            case_id,
            &mut next_seq,
            &mut messages,
            &mut consecutive_errors,
            reason,
            res.tool_calls,
        )
        .await?
        {
            return Ok(outcome);
        }
    }
    Ok(RunOutcome::NeedsManualHandling {
        reason: format!("melewati batas {MAX_STEPS} langkah"),
    })
}