//! Menjalankan agen AI di latar belakang per Kasus.
//! Menjamin satu Kasus hanya dikerjakan satu agen pada satu waktu dan melanjutkan
//! Kasus yang terputus saat server restart.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

use sqlx::{PgPool, types::Uuid};
use tokio::sync::Notify;

use crate::{
    agent::{self, RunOutcome},
    cases,
    clock::{Clock, SystemClock},
    llm::{LlmMessage, SharedLlm},
    tools::AgentTools,
    trace::{CaseStatus, CaseStatusEvent, TraceHub},
};

#[derive(Default)]
struct RunnerState {
    running: HashSet<Uuid>,
    pending: HashMap<Uuid, (Uuid, bool)>,
}

#[derive(Clone)]
pub struct CaseRunner {
    pool: PgPool,
    llm: Option<SharedLlm>,
    trace_hub: TraceHub,
    clock: Arc<dyn Clock>,
    state: Arc<Mutex<RunnerState>>,
    idle: Arc<Notify>,
}

struct ActiveGuard {
    state: Arc<Mutex<RunnerState>>,
    idle: Arc<Notify>,
    case_id: Uuid,
    armed: bool,
}

impl Drop for ActiveGuard {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.running.remove(&self.case_id);
        st.pending.remove(&self.case_id);
        drop(st);
        self.idle.notify_waiters();
    }
}

impl CaseRunner {
    pub fn new(pool: PgPool, llm: Option<SharedLlm>, trace_hub: TraceHub) -> Self {
        Self::with_clock(pool, llm, trace_hub, Arc::new(SystemClock))
    }

    pub fn with_clock(
        pool: PgPool,
        llm: Option<SharedLlm>,
        trace_hub: TraceHub,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            pool,
            llm,
            trace_hub,
            clock,
            state: Arc::new(Mutex::new(RunnerState::default())),
            idle: Arc::new(Notify::new()),
        }
    }

    pub fn llm(&self) -> Option<&SharedLlm> {
        self.llm.as_ref()
    }

    pub(crate) fn publish_reset(&self, operator_id: Uuid, case_id: Uuid) {
        self.trace_hub.publish_status(
            operator_id,
            CaseStatusEvent {
                case_id,
                status: CaseStatus::Draft,
                reason: None,
            },
        );
    }

    /// Antrekan penyusunan draf atau penyusunan ulang di latar belakang tanpa menahan HTTP.
    pub fn enqueue(&self, operator_id: Uuid, case_id: Uuid) -> bool {
        self.enqueue_case(operator_id, case_id, false)
    }

    /// Antrekan Kasus; `force_redraft = true` memastikan rerun setelah Pemicu baru tidak dilewati
    /// meskipun proses agen sebelumnya sempat menyimpan opsi lama.
    pub fn enqueue_case(&self, operator_id: Uuid, case_id: Uuid, force_redraft: bool) -> bool {
        if self.llm.is_none() {
            return false;
        }
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.running.contains(&case_id) {
                let entry = st
                    .pending
                    .entry(case_id)
                    .or_insert((operator_id, force_redraft));
                entry.0 = operator_id;
                entry.1 |= force_redraft;
                return true;
            }
            st.running.insert(case_id);
        }

        let runner = self.clone();
        tokio::spawn(async move {
            let mut guard = ActiveGuard {
                state: runner.state.clone(),
                idle: runner.idle.clone(),
                case_id,
                armed: true,
            };
            let mut current_op = operator_id;
            let mut current_force = force_redraft;
            loop {
                if let Err(err) = runner
                    .process_case(current_op, case_id, current_force)
                    .await
                {
                    eprintln!("agen gagal memproses kasus {case_id}: {err}");
                }
                let next = {
                    let mut st = runner.state.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(item) = st.pending.remove(&case_id) {
                        Some(item)
                    } else {
                        st.running.remove(&case_id);
                        guard.armed = false;
                        None
                    }
                };
                match next {
                    Some((op, force)) => {
                        current_op = op;
                        current_force = force;
                    }
                    None => {
                        runner.idle.notify_waiters();
                        break;
                    }
                }
            }
        });
        true
    }

    /// Lanjutkan Kasus `draft` tanpa Opsi Trip lengkap atau `rejected` yang terputus saat restart.
    pub async fn resume_interrupted(&self) -> Result<usize, sqlx::Error> {
        if self.llm.is_none() {
            return Ok(0);
        }
        let rows: Vec<(Uuid, Uuid)> = sqlx::query_as(
            "SELECT c.operator_id, c.id
             FROM cases c
             WHERE c.status = 'rejected'
                OR (
                    c.status = 'draft'
                    AND EXISTS (
                        SELECT 1 FROM case_trips ct
                        WHERE ct.operator_id = c.operator_id
                          AND ct.case_id = c.id
                          AND ct.active
                          AND NOT EXISTS (
                              SELECT 1 FROM trip_options o
                              WHERE o.operator_id = ct.operator_id
                                AND o.case_id = ct.case_id
                                AND o.trip_id = ct.trip_id
                          )
                    )
                )
             ORDER BY c.created_at ASC, c.id ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let count = rows.len();
        for (operator_id, case_id) in rows {
            self.enqueue(operator_id, case_id);
        }
        Ok(count)
    }

    /// Tunggu sampai seluruh tugas latar belakang selesai (untuk pengujian).
    pub async fn wait_idle(&self) {
        loop {
            let notified = self.idle.notified();
            {
                let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if st.running.is_empty() {
                    return;
                }
            }
            notified.await;
        }
    }

    async fn process_case(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        force_redraft: bool,
    ) -> Result<(), sqlx::Error> {
        let Some(llm) = self.llm.as_ref() else {
            return Ok(());
        };
        let row: Option<(CaseStatus, Option<String>, String, Option<Uuid>)> = sqlx::query_as(
            "SELECT c.status, c.rejection_note, t.kind, t.notice_id
             FROM cases c
             JOIN triggers t ON t.operator_id = c.operator_id AND t.id = c.trigger_id
             WHERE c.operator_id = $1 AND c.id = $2",
        )
        .bind(operator_id)
        .bind(case_id)
        .fetch_optional(&self.pool)
        .await?;

        let Some((status, rejection_note, trigger_kind, notice_id)) = row else {
            return Ok(());
        };

        let (prompt, allowed_fail_statuses): (String, &[CaseStatus]) = match status {
            CaseStatus::Draft => {
                if !force_redraft
                    && cases::all_active_trips_have_options(&self.pool, operator_id, case_id)
                        .await?
                {
                    return Ok(());
                }
                let history = agent::load_session(&self.pool, operator_id, case_id).await?;
                let prompt = if force_redraft {
                    "Ada Pemicu baru sebelum Kasus ini disetujui Owner. Cek ulang Trip Terdampak dengan find_affected_trips, susun ulang Opsi Trip beserta Simulasi Kasnya, lalu simpan dengan submit_for_approval.".into()
                } else {
                    draft_prompt(&history, &trigger_kind, notice_id)
                };
                (prompt, &[CaseStatus::Draft])
            }
            CaseStatus::Rejected => {
                let history = agent::load_session(&self.pool, operator_id, case_id).await?;
                let prompt = rejection_prompt(&history, rejection_note.as_deref());
                (prompt, &[CaseStatus::Rejected, CaseStatus::Draft])
            }
            _ => return Ok(()),
        };

        let tools = AgentTools::new(self.pool.clone(), self.clock.now());
        let outcome = agent::run_agent_with_trace(
            &self.pool,
            llm,
            &tools,
            Some(&self.trace_hub),
            operator_id,
            case_id,
            &prompt,
        )
        .await?;

        let current: CaseStatus =
            sqlx::query_scalar("SELECT status FROM cases WHERE operator_id = $1 AND id = $2")
                .bind(operator_id)
                .bind(case_id)
                .fetch_one(&self.pool)
                .await?;
        let complete =
            cases::all_active_trips_have_options(&self.pool, operator_id, case_id).await?;

        if matches!(outcome, RunOutcome::Done { .. })
            && current == CaseStatus::Draft
            && complete
        {
            self.trace_hub.publish_status(
                operator_id,
                CaseStatusEvent {
                    case_id,
                    status: CaseStatus::Draft,
                    reason: None,
                },
            );
            return Ok(());
        }

        let reason = failure_reason(outcome);
        let res = sqlx::query(
            "UPDATE cases SET status = $3
             WHERE operator_id = $1 AND id = $2 AND status = ANY($4)",
        )
        .bind(operator_id)
        .bind(case_id)
        .bind(CaseStatus::NeedsManualHandling)
        .bind(allowed_fail_statuses)
        .execute(&self.pool)
        .await?;

        if res.rows_affected() > 0 {
            self.trace_hub.publish_status(
                operator_id,
                CaseStatusEvent {
                    case_id,
                    status: CaseStatus::NeedsManualHandling,
                    reason: Some(reason),
                },
            );
        }
        Ok(())
    }
}

fn draft_prompt(history: &[LlmMessage], trigger_kind: &str, notice_id: Option<Uuid>) -> String {
    if history.is_empty() {
        return match (trigger_kind, notice_id) {
            ("sailing_notice", Some(nid)) => format!(
                "Kasus dibuka dari Maklumat Pelayaran (notice_id: {nid}). Baca Maklumat dengan read_notice, cek Trip Terdampak dengan find_affected_trips, susun Opsi Trip beserta Simulasi Kasnya untuk setiap Trip, lalu simpan dengan submit_for_approval."
            ),
            _ => "Kasus dibuka karena peringatan cuaca. Cek Trip Terdampak dengan find_affected_trips, susun Opsi Trip beserta Simulasi Kasnya untuk setiap Trip, lalu simpan dengan submit_for_approval.".into(),
        };
    }

    match history.last() {
        Some(LlmMessage::Assistant { tool_calls, .. }) if tool_calls.is_empty() => {
            "Ada Pemicu baru atau draf sebelumnya belum lengkap. Cek ulang Trip Terdampak dengan find_affected_trips, susun ulang Opsi Trip beserta Simulasi Kasnya, lalu simpan dengan submit_for_approval.".into()
        }
        _ => String::new(),
    }
}

fn rejection_prompt(history: &[LlmMessage], note: Option<&str>) -> String {
    let prompt = format!(
        "Owner menolak draf Kasus ini. Catatan Owner: {}\nSusun ulang Opsi Trip sesuai catatan, lalu simpan dengan submit_for_approval.",
        note.unwrap_or_default()
    );
    // Hanya lewati prompt jika pesan penolakan yang sama sudah ada sebagai pesan user terakhir
    // (artinya server sempat restart di tengah proses redraft ini).
    let already_prompted = history.iter().rev().find_map(|msg| match msg {
        LlmMessage::User { content } => Some(content == &prompt),
        _ => None,
    });
    if already_prompted == Some(true) {
        String::new()
    } else {
        prompt
    }
}

fn failure_reason(outcome: RunOutcome) -> String {
    match outcome {
        RunOutcome::NeedsManualHandling { reason } => reason,
        RunOutcome::Done { .. } => {
            "agen selesai tanpa menyimpan Opsi Trip lengkap untuk semua Trip Terdampak".into()
        }
    }
}
