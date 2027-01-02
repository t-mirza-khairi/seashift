use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

pub const DEFAULT_MODEL: &str = "deepseek-flash";
pub const DEFAULT_BASE_URL: &str = "https://api.deepseek.com/v1";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LlmMessage {
    System { content: String },
    User { content: String },
    Assistant { content: Option<String>, tool_calls: Vec<ToolCall> },
    Tool { tool_call_id: String, name: String, content: Value },
    UserAttachment { text: String, media_type: String, data_base64: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct LlmResponse {
    pub content: Option<String>,
    pub tool_calls: Vec<ToolCall>,
}

pub trait LlmClient {
    fn chat(
        &self,
        message: &[LlmMessage],
        tools: &[Value],
    ) -> impl Future<Output = Result<LlmResponse, String>> + Send;

    /// Jeda sebelum mencoba lagi setelah `chat` gagal. LLM tiruan di test tidak perlu menunggu sungguhan.
    fn pause(&self, delay: Duration) -> impl Future<Output = ()> + Send {
        tokio::time::sleep(delay)
    }
}

#[derive(Clone)]
pub struct ScriptedLlm {
    responses: Arc<Mutex<VecDeque<Result<LlmResponse, String>>>>,
    seen: Arc<Mutex<Vec<Vec<LlmMessage>>>>,
    pauses: Arc<Mutex<Vec<Duration>>>,
}

impl ScriptedLlm {
    pub fn new(responses: Vec<Result<LlmResponse, String>>) -> Self {
        Self {
            responses: Arc::new(Mutex::new(responses.into())),
            seen: Arc::new(Mutex::new(Vec::new())),
            pauses: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn pauses(&self) -> Vec<Duration> {
        self.pauses.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn seen_calls(&self) -> Vec<Vec<LlmMessage>> {
        self.seen.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl LlmClient for ScriptedLlm {
    async fn chat(&self, message: &[LlmMessage], _tools: &[Value]) -> Result<LlmResponse, String> {
        let Ok(mut seen) = self.seen.lock() else {
            return Err("mutex ScriptedLlm rusak".into());
        };
        seen.push(message.to_vec());
        let Ok(mut queue) = self.responses.lock() else {
            return Err("mutex ScriptedLlm rusak".into());
        };
        queue
            .pop_front()
            .unwrap_or_else(|| Err("skrip LLM habis".into()))
    }

    async fn pause(&self, delay: Duration) {
        if let Ok(mut pauses) = self.pauses.lock() {
            pauses.push(delay);
        }
    }
}

type BoxChatFuture<'a> = Pin<Box<dyn Future<Output = Result<LlmResponse, String>> + Send + 'a>>;

trait ErasedLlm: Send + Sync {
    fn chat_boxed<'a>(
        &'a self,
        message: &'a [LlmMessage],
        tools: &'a [Value],
    ) -> BoxChatFuture<'a>;

    fn pause_boxed(&self, delay: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

impl<T: LlmClient + Send + Sync> ErasedLlm for T {
    fn chat_boxed<'a>(
        &'a self,
        message: &'a [LlmMessage],
        tools: &'a [Value],
    ) -> BoxChatFuture<'a> {
        Box::pin(self.chat(message, tools))
    }

    fn pause_boxed(&self, delay: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.pause(delay))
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

    async fn pause(&self, delay: Duration) {
        self.0.pause_boxed(delay).await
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
        LlmMessage::System { content } => json!({"role": "system", "content": content}),
        LlmMessage::User { content } => json!({"role": "user", "content": content}),
        LlmMessage::Tool { tool_call_id, content, .. } => {
            json!({"role": "tool", "tool_call_id": tool_call_id, "content": content.to_string()})
        }
        LlmMessage::Assistant { content, tool_calls } if tool_calls.is_empty() => {
            json!({"role": "assistant", "content": content.as_deref().unwrap_or("")})
        }
        LlmMessage::Assistant { content, tool_calls } => {
            let calls: Vec<Value> = tool_calls
                .iter()
                .map(|tc| {
                    json!({
                        "id": tc.id,
                        "type": "function",
                        "function": {"name": tc.name, "arguments": tc.arguments.to_string()},
                    })
                })
                .collect();
            json!({"role": "assistant", "content": content, "tool_calls": calls})
        }
        LlmMessage::UserAttachment { text, media_type, data_base64 } => {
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
struct ChatCompletion {
    choices: Vec<Choice>,
    usage: Option<Usage>,
}

// default: penyedia yang tidak mengirim salah satu angka tidak boleh menggagalkan balasan agen.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Usage {
    prompt_tokens: u64,
    prompt_cache_hit_tokens: u64,
    completion_tokens: u64,
}

#[derive(Deserialize)]
struct Choice {
    message: RawMessage,
}

#[derive(Deserialize)]
struct RawMessage {
    content: Option<String>,
    tool_calls: Option<Vec<RawToolCall>>,
}

#[derive(Deserialize)]
struct RawToolCall {
    id: String,
    function: RawFunction,
}

#[derive(Deserialize)]
struct RawFunction {
    name: String,
    arguments: String,
}

impl LlmClient for DeepSeekClient {
    async fn chat(&self, message: &[LlmMessage], tools: &[Value]) -> Result<LlmResponse, String> {
        let mut body = json!({
            "model": self.model,
            "messages": message.iter().map(to_openai_message).collect::<Vec<_>>(),
        });
        if !tools.is_empty() {
            body["tools"] = json!(tools)
        }
        let res = self
            .http
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(&self.api_key)
            .timeout(Duration::from_secs(60))
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("LLM tidak terjangkau: {e}"))?;
        if !res.status().is_success() {
            return Err(format!("LLM menjawab {}", res.status()));
        }
        let parsed: ChatCompletion = res
            .json()
            .await
            .map_err(|e| format!("response LLM tidak terbaca: {e}"))?;
        if let Some(u) = &parsed.usage {
            println!(
                "token LLM: model={} masuk={} cache={} keluar={}",
                self.model, u.prompt_tokens, u.prompt_cache_hit_tokens, u.completion_tokens
            );
        }
        let msg = parsed
            .choices
            .into_iter()
            .next()
            .ok_or("response LLM kosong")?
            .message;
        let mut tool_calls = Vec::new();
        for tc in msg.tool_calls.unwrap_or_default() {
            let arguments = serde_json::from_str(&tc.function.arguments)
                .map_err(|e| format!("argument tool '{}' bukan JSON valid: {e}", tc.function.name))?;
            tool_calls.push(ToolCall {
                id: tc.id,
                name: tc.function.name,
                arguments,
            });
        }
        Ok(LlmResponse {
            content: msg.content,
            tool_calls,
        })
    }
}
