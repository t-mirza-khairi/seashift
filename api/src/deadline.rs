//! Tenggat Jawaban: pengingat, Pilihan Bawaan, dan Kasus Selesai.
//! Tidak ada timer per Kasus; semua keadaan dibaca dari Postgres, jadi tahan restart.

use std::{sync::Arc, time::Duration};

use chrono::{DateTime, Utc};
use sqlx::{PgPool, types::Uuid};
use tokio::time::{MissedTickBehavior, interval};

use crate::{
    clock::Clock,
    option_link::{self, OptionLinkError},
    trace::{CaseStatus, CaseStatusEvent, TraceHub},
};

pub const CHECK_INTERVAL: Duration = Duration::from_secs(60);
const REMINDER_HOURS: i32 = 12;
const REMINDER_PREFIX: &str = "Pengingat: kami belum menerima pilihan Anda.\n\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub struct ClosedCase {
    pub operator_id: Uuid,
    pub case_id: Uuid,
}

pub async fn run_worker(pool: PgPool, hub: TraceHub, clock: Arc<dyn Clock>, period: Duration) {
    let mut ticker = interval(period);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        ticker.tick().await;
        match run_due(&pool, clock.now()).await {
            Ok(closed) => closed.into_iter().for_each(|case| publish_done(&hub, case)),
            Err(e) => eprintln!("pekerja tenggat gagal: {e}"),
        }
    }
}

fn publish_done(hub: &TraceHub, case: ClosedCase) {
    hub.publish_status(
        case.operator_id,
        CaseStatusEvent {
            case_id: case.case_id,
            status: CaseStatus::Done,
            reason: None,
        },
    );
}

/// Satu putaran; aman diulang. Mengembalikan Kasus yang baru saja Selesai.
pub async fn run_due(pool: &PgPool, now: DateTime<Utc>) -> Result<Vec<ClosedCase>, sqlx::Error> {
    create_reminders(pool, now).await?;
    let due: Vec<ClosedCase> = sqlx::query_as(
        "SELECT operator_id, id AS case_id FROM cases
         WHERE status = $1 AND response_deadline <= $2
         ORDER BY response_deadline, id",
    )
    .bind(CaseStatus::AwaitingResponses)
    .bind(now)
    .fetch_all(pool)
    .await?;

    let mut closed = Vec::new();
    for case in due {
        // Satu Kasus yang gagal tidak menahan Kasus lain; dicoba lagi di putaran berikutnya.
        match close_case(pool, case, now).await {
            Ok(true) => closed.push(case),
            Ok(false) => {}
            Err(e) => eprintln!("Kasus {} gagal ditutup: {e:?}", case.case_id),
        }
    }
    Ok(closed)
}

/// Isi pesan awal disalin karena token asli hanya ada di sana.
async fn create_reminders(pool: &PgPool, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO outbox_messages (operator_id, case_id, participant_id, kind, whatsapp, body)
         SELECT m.operator_id, m.case_id, m.participant_id, 'reminder', m.whatsapp, $3 || m.body
         FROM cases c
         JOIN case_trips ct ON ct.operator_id = c.operator_id AND ct.case_id = c.id AND ct.active
         JOIN participants p ON p.operator_id = c.operator_id AND p.trip_id = ct.trip_id
         JOIN option_links l ON l.operator_id = c.operator_id AND l.case_id = c.id
              AND l.participant_id = p.id AND l.choice IS NULL
         JOIN outbox_messages m ON m.operator_id = c.operator_id AND m.case_id = c.id
              AND m.participant_id = p.id AND m.kind = 'initial'
         WHERE c.status = 'awaiting_responses'
           AND c.response_deadline > $1
           AND c.response_deadline <= $1 + make_interval(hours => $2)
           AND c.response_deadline >= c.approved_at + make_interval(hours => $2)
         ON CONFLICT (case_id, participant_id, kind) DO NOTHING",
    )
    .bind(now)
    .bind(REMINDER_HOURS)
    .bind(REMINDER_PREFIX)
    .execute(pool)
    .await?;
    Ok(())
}

/// Pilihan Bawaan dan status Selesai tersimpan bersama atau tidak sama sekali.
async fn close_case(
    pool: &PgPool,
    case: ClosedCase,
    now: DateTime<Utc>,
) -> Result<bool, OptionLinkError> {
    let mut tx = pool.begin().await?;
    let updated = sqlx::query(
        "UPDATE cases SET status = $3 WHERE operator_id = $1 AND id = $2 AND status = $4",
    )
    .bind(case.operator_id)
    .bind(case.case_id)
    .bind(CaseStatus::Done)
    .bind(CaseStatus::AwaitingResponses)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Ok(false);
    }
    option_link::apply_defaults(&mut tx, case.operator_id, case.case_id, now).await?;
    tx.commit().await?;
    Ok(true)
}
