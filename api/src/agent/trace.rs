use std::{
    collections::HashMap,
    convert::Infallible,
    sync::{Arc, Mutex},
};

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{PgPool, types::Uuid};
use tokio::sync::{
    broadcast::{self, error::RecvError},
    mpsc,
};
use tokio_stream::wrappers::ReceiverStream;

use crate::{AppState, api_error, cases::CaseStatus, internal, session::SessionUser};

const MAX_REASON_CHARS: usize = 240;
const CHANNEL_CAPACITY: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct CaseKey {
    operator_id: Uuid,
    case_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TraceStep {
    pub case_id: Uuid,
    pub seq: i32,
    pub tool: String,
    pub args_summary: String,
    pub result_summary: String,
    pub reason: String,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CaseStatusEvent {
    pub case_id: Uuid,
    pub status: CaseStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone)]
pub enum TraceEvent {
    Step(TraceStep),
    Status(CaseStatusEvent),
}

type ChannelMap = HashMap<CaseKey, broadcast::Sender<TraceEvent>>;

#[derive(Clone, Default)]
pub struct TraceHub {
    channels: Arc<Mutex<ChannelMap>>,
}

impl TraceHub {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn subscribe(&self, operator_id: Uuid, case_id: Uuid) -> broadcast::Receiver<TraceEvent> {
        let mut map = self.channels.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, tx| tx.receiver_count() > 0);
        let key = CaseKey { operator_id, case_id };
        let tx = map
            .entry(key)
            .or_insert_with(|| broadcast::channel(CHANNEL_CAPACITY).0);
        tx.subscribe()
    }

    pub fn publish_step(&self, operator_id: Uuid, mut step: TraceStep) {
        step.reason = sanitize_reason(&step.reason);
        self.publish(CaseKey { operator_id, case_id: step.case_id }, TraceEvent::Step(step));
    }

    pub fn publish_status(&self, operator_id: Uuid, event: CaseStatusEvent) {
        self.publish(CaseKey { operator_id, case_id: event.case_id }, TraceEvent::Status(event));
    }

    fn publish(&self, key: CaseKey, event: TraceEvent) {
        let mut map = self.channels.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(tx) = map.get(&key)
            && tx.send(event).is_err()
        {
            map.remove(&key);
        }
    }
}

pub fn sanitize_reason(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = find_ascii_ci(rest, "<think>") {
        cleaned.push_str(&rest[..start]);
        let after_open = &rest[start + "<think>".len()..];
        if let Some(end) = find_ascii_ci(after_open, "</think>") {
            rest = &after_open[end + "</think>".len()..];
        } else {
            rest = "";
            break;
        }
    }
    cleaned.push_str(rest);

    let first_line = cleaned
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("");
    let collapsed = first_line.split_whitespace().collect::<Vec<_>>().join(" ");

    let mut sentence = collapsed.as_str();
    for (idx, ch) in collapsed.char_indices() {
        if matches!(ch, '.' | '!' | '?') {
            let next_idx = idx + ch.len_utf8();
            if collapsed[next_idx..].starts_with(char::is_whitespace) {
                sentence = &collapsed[..next_idx];
                break;
            }
        }
    }

    if sentence.chars().count() > MAX_REASON_CHARS {
        let mut out: String = sentence.chars().take(MAX_REASON_CHARS - 1).collect();
        out.push('…');
        out
    } else {
        sentence.to_string()
    }
}

fn find_ascii_ci(haystack: &str, needle: &str) -> Option<usize> {
    haystack.to_ascii_lowercase().find(needle)
}

async fn load_steps(
    pool: &PgPool,
    key: CaseKey,
    after_seq: i32,
) -> Result<Vec<TraceStep>, sqlx::Error> {
    let rows: Vec<(i32, Value, DateTime<Utc>)> = sqlx::query_as(
        "SELECT seq, content, created_at
         FROM agent_messages
         WHERE operator_id = $1 AND case_id = $2 AND role = 'tool' AND seq > $3
         ORDER BY seq ASC",
    )
    .bind(key.operator_id)
    .bind(key.case_id)
    .bind(after_seq)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|(seq, c, at)| TraceStep {
            case_id: key.case_id,
            seq,
            tool: c["tool"].as_str().unwrap_or_default().to_string(),
            args_summary: c["args_summary"].as_str().unwrap_or_default().to_string(),
            result_summary: c["result_summary"].as_str().unwrap_or_default().to_string(),
            reason: sanitize_reason(c["reason"].as_str().unwrap_or_default()),
            at,
        })
        .collect())
}

fn step_event(step: &TraceStep) -> Option<Event> {
    Event::default()
        .event("step")
        .id(step.seq.to_string())
        .json_data(step)
        .ok()
}

fn status_event(status: &CaseStatusEvent) -> Option<Event> {
    Event::default().event("status").json_data(status).ok()
}

fn parse_last_event_id(headers: &HeaderMap) -> i32 {
    headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<i32>().ok())
        .map(|n| n.max(0))
        .unwrap_or(0)
}

async fn send_event(tx: &mpsc::Sender<Result<Event, Infallible>>, ev: Option<Event>) -> bool {
    match ev {
        Some(ev) => tx.send(Ok(ev)).await.is_ok(),
        None => true,
    }
}

async fn send_steps(
    tx: &mpsc::Sender<Result<Event, Infallible>>,
    steps: Vec<TraceStep>,
    last_seq: &mut i32,
) -> bool {
    for step in steps {
        *last_seq = (*last_seq).max(step.seq);
        if !send_event(tx, step_event(&step)).await {
            return false;
        }
    }
    true
}

pub async fn case_events(
    user: SessionUser,
    State(state): State<AppState>,
    Path(raw_case_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let Ok(case_id) = Uuid::parse_str(&raw_case_id) else {
        return api_error(
            StatusCode::BAD_REQUEST,
            "invalid_case_id",
            "ID Kasus bukan UUID valid",
        );
    };

    let key = CaseKey {
        operator_id: user.operator_id,
        case_id,
    };
    // Sebelum subscribe, supaya ID asing tidak sempat membuat channel dan koneksi yang menggantung.
    let owned: Result<bool, sqlx::Error> = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM cases WHERE operator_id = $1 AND id = $2)",
    )
    .bind(key.operator_id)
    .bind(key.case_id)
    .fetch_one(&state.pool)
    .await;
    match owned {
        Ok(true) => {}
        Ok(false) => {
            return api_error(StatusCode::NOT_FOUND, "not_found", "Kasus tidak ditemukan");
        }
        Err(e) => return internal(e),
    }

    let after_seq = parse_last_event_id(&headers);
    let mut live_rx = state.trace_hub.subscribe(key.operator_id, key.case_id);

    let replayed = match load_steps(&state.pool, key, after_seq).await {
        Ok(steps) => steps,
        Err(_) => {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "trace_load_failed",
                "gagal memuat riwayat langkah agen",
            );
        }
    };

    let pool = state.pool.clone();
    let (tx, rx) = mpsc::channel::<Result<Event, Infallible>>(CHANNEL_CAPACITY);

    tokio::spawn(async move {
        let mut last_seq = after_seq;
        if !send_steps(&tx, replayed, &mut last_seq).await {
            return;
        }

        loop {
            let received = tokio::select! {
                _ = tx.closed() => return,
                res = live_rx.recv() => res,
            };

            match received {
                Ok(TraceEvent::Step(step)) => {
                    if step.seq <= last_seq {
                        continue;
                    }
                    last_seq = step.seq;
                    if !send_event(&tx, step_event(&step)).await {
                        return;
                    }
                }
                Ok(TraceEvent::Status(status)) => {
                    if !send_event(&tx, status_event(&status)).await {
                        return;
                    }
                }
                Err(RecvError::Lagged(_)) => {
                    if let Ok(missed) = load_steps(&pool, key, last_seq).await
                        && !send_steps(&tx, missed, &mut last_seq).await
                    {
                        return;
                    }
                }
                Err(RecvError::Closed) => return,
            }
        }
    });

    Sse::new(ReceiverStream::new(rx))
        .keep_alive(KeepAlive::default())
        .into_response()
}
