use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgExecutor, PgPool, types::Uuid};

const MAX_REJECTIONS: i32 = 2;
const REVIEWABLE_STATUSES: [CaseStatus; 2] = [CaseStatus::Draft, CaseStatus::Submitted];
const DRAFTABLE_STATUSES: [CaseStatus; 2] = [CaseStatus::Draft, CaseStatus::Rejected];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum CaseStatus {
    Draft,
    Submitted,
    Approved,
    AwaitingResponses,
    Done,
    Rejected,
    NeedsManualHandling,
}

impl CaseStatus {
    /// Selama Kasus berjalan, Opsi Trip, Simulasi Kas, dan Keputusan Trip bergantung pada data Trip.
    pub(crate) fn locks_trip(self) -> bool {
        match self {
            Self::Draft
            | Self::Submitted
            | Self::Rejected
            | Self::Approved
            | Self::AwaitingResponses => true,
            Self::Done | Self::NeedsManualHandling => false,
        }
    }
}

impl fmt::Display for CaseStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Draft => "draft",
            Self::Submitted => "submitted",
            Self::Approved => "approved",
            Self::AwaitingResponses => "awaiting_responses",
            Self::Done => "done",
            Self::Rejected => "rejected",
            Self::NeedsManualHandling => "needs_manual_handling",
        };
        f.write_str(label)
    }
}

#[derive(Debug)]
pub(crate) enum TransitionError {
    NotFound,
    WrongStatus(CaseStatus),
    MissingOptions,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for TransitionError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(error)
    }
}

pub(crate) struct ApprovalDetails<'a> {
    pub approved_by: Uuid,
    pub approved_at: DateTime<Utc>,
    pub response_deadline: DateTime<Utc>,
    pub message_template: Option<&'a str>,
}

async fn lock_status(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
) -> Result<CaseStatus, TransitionError> {
    sqlx::query_scalar("SELECT status FROM cases WHERE operator_id = $1 AND id = $2 FOR UPDATE")
        .bind(operator_id)
        .bind(case_id)
        .fetch_optional(conn)
        .await?
        .ok_or(TransitionError::NotFound)
}

pub(crate) async fn all_active_trips_have_options<'e>(
    executor: impl PgExecutor<'e>,
    operator_id: Uuid,
    case_id: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) > 0 AND bool_and(EXISTS (
             SELECT 1 FROM trip_options o
             WHERE o.operator_id = ct.operator_id
               AND o.case_id = ct.case_id
               AND o.trip_id = ct.trip_id))
         FROM case_trips ct
         WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.active",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_one(executor)
    .await
}

/// Kasus baru berstatus draft sebelum agen selesai, jadi status saja belum cukup.
async fn require_complete_options(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
) -> Result<(), TransitionError> {
    if all_active_trips_have_options(conn, operator_id, case_id).await? {
        Ok(())
    } else {
        Err(TransitionError::MissingOptions)
    }
}

/// Mengecek apakah Trip sedang dikunci Kasus berjalan. Kuncinya bertahan sampai transaksi selesai.
/// Urutan kunci Operator, Kasus, lalu Trip sama dengan pembukaan Kasus dan `approve`.
pub(crate) async fn trip_is_locked(
    conn: &mut PgConnection,
    operator_id: Uuid,
    trip_id: Uuid,
) -> Result<bool, sqlx::Error> {
    // Menahan pembukaan Kasus baru. FOR SHARE, bukan FOR UPDATE, supaya tidak menghalangi
    // foreign key ke Operator yang ditulis `approve`.
    sqlx::query("SELECT id FROM operators WHERE id = $1 FOR SHARE")
        .bind(operator_id)
        .execute(&mut *conn)
        .await?;
    // `active` tetap true setelah Kasus selesai, jadi status Kasus ikut diperiksa.
    let status: Option<CaseStatus> = sqlx::query_scalar(
        "SELECT c.status
         FROM case_trips ct
         JOIN cases c ON c.operator_id = ct.operator_id AND c.id = ct.case_id
         WHERE ct.operator_id = $1 AND ct.trip_id = $2 AND ct.active
         FOR SHARE OF c",
    )
    .bind(operator_id)
    .bind(trip_id)
    .fetch_optional(conn)
    .await?;
    Ok(status.is_some_and(CaseStatus::locks_trip))
}

pub(crate) async fn insert_draft(
    conn: &mut PgConnection,
    operator_id: Uuid,
    trigger_id: Uuid,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO cases (operator_id, trigger_id, status)
         VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(operator_id)
    .bind(trigger_id)
    .bind(CaseStatus::Draft)
    .fetch_one(conn)
    .await
}

/// Kembalikan Kasus ke draf karena Pemicu baru. Pemicu yang digantikan tetap dicatat.
pub(crate) async fn replace_trigger(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
    trigger_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO case_previous_triggers (operator_id, case_id, trigger_id)
         SELECT operator_id, id, trigger_id FROM cases WHERE operator_id = $1 AND id = $2",
    )
    .bind(operator_id)
    .bind(case_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "UPDATE cases SET trigger_id = $3, status = $4, submitted_by = NULL
         WHERE operator_id = $1 AND id = $2",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(trigger_id)
    .bind(CaseStatus::Draft)
    .execute(conn)
    .await?;
    Ok(())
}

/// Kasus Perlu Penanganan Manual kembali ke draf atas permintaan pengguna. Jatah penolakan Owner
/// dimulai dari nol. `rejection_note` dibiarkan supaya agen bisa membacanya.
pub(crate) async fn reopen_manual(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
) -> Result<(), TransitionError> {
    let status = lock_status(conn, operator_id, case_id).await?;
    if status != CaseStatus::NeedsManualHandling {
        return Err(TransitionError::WrongStatus(status));
    }
    sqlx::query(
        "UPDATE cases SET status = $3, submitted_by = NULL, rejection_count = 0
         WHERE operator_id = $1 AND id = $2",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(CaseStatus::Draft)
    .execute(conn)
    .await?;
    Ok(())
}

pub(crate) async fn submit(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
    submitted_by: Uuid,
) -> Result<CaseStatus, TransitionError> {
    let status = lock_status(conn, operator_id, case_id).await?;
    if status != CaseStatus::Draft {
        return Err(TransitionError::WrongStatus(status));
    }
    require_complete_options(conn, operator_id, case_id).await?;
    sqlx::query(
        "UPDATE cases SET status = $3, submitted_by = $4 WHERE operator_id = $1 AND id = $2",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(CaseStatus::Submitted)
    .bind(submitted_by)
    .execute(&mut *conn)
    .await?;
    Ok(CaseStatus::Submitted)
}

async fn ensure_updated(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
    rows_affected: u64,
) -> Result<(), TransitionError> {
    if rows_affected == 0 {
        let current = lock_status(conn, operator_id, case_id).await?;
        return Err(TransitionError::WrongStatus(current));
    }
    Ok(())
}

pub(crate) async fn lock_for_review(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
) -> Result<CaseStatus, TransitionError> {
    let status = lock_status(conn, operator_id, case_id).await?;
    if !REVIEWABLE_STATUSES.contains(&status) {
        return Err(TransitionError::WrongStatus(status));
    }
    require_complete_options(conn, operator_id, case_id).await?;
    Ok(status)
}

pub(crate) async fn mark_awaiting_responses(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
    details: ApprovalDetails<'_>,
) -> Result<CaseStatus, TransitionError> {
    let res = sqlx::query(
        "UPDATE cases
         SET status = $3, approved_by = $4, approved_at = $5,
             response_deadline = $6, message_template = $7
         WHERE operator_id = $1 AND id = $2 AND status = ANY($8)",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(CaseStatus::AwaitingResponses)
    .bind(details.approved_by)
    .bind(details.approved_at)
    .bind(details.response_deadline)
    .bind(details.message_template)
    .bind(REVIEWABLE_STATUSES.as_slice())
    .execute(&mut *conn)
    .await?;
    ensure_updated(conn, operator_id, case_id, res.rows_affected()).await?;
    Ok(CaseStatus::AwaitingResponses)
}

pub(crate) async fn reject(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
    note: &str,
) -> Result<CaseStatus, TransitionError> {
    lock_for_review(conn, operator_id, case_id).await?;
    let next: CaseStatus = sqlx::query_scalar(
        "UPDATE cases
         SET rejection_count = rejection_count + 1, rejection_note = $3,
             status = CASE WHEN rejection_count + 1 >= $4 THEN $5 ELSE $6 END
         WHERE operator_id = $1 AND id = $2
         RETURNING status",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(note)
    .bind(MAX_REJECTIONS)
    .bind(CaseStatus::NeedsManualHandling)
    .bind(CaseStatus::Rejected)
    .fetch_one(&mut *conn)
    .await?;
    Ok(next)
}

pub(crate) async fn lock_for_draft(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
) -> Result<CaseStatus, TransitionError> {
    let status = lock_status(conn, operator_id, case_id).await?;
    if !DRAFTABLE_STATUSES.contains(&status) {
        return Err(TransitionError::WrongStatus(status));
    }
    Ok(status)
}

pub(crate) async fn mark_draft(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
) -> Result<CaseStatus, TransitionError> {
    let res = sqlx::query(
        "UPDATE cases SET status = $3
         WHERE operator_id = $1 AND id = $2 AND status = ANY($4)",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(CaseStatus::Draft)
    .bind(DRAFTABLE_STATUSES.as_slice())
    .execute(&mut *conn)
    .await?;
    ensure_updated(conn, operator_id, case_id, res.rows_affected()).await?;
    Ok(CaseStatus::Draft)
}

pub(crate) async fn mark_manual_handling(
    pool: &PgPool,
    operator_id: Uuid,
    case_id: Uuid,
    started_from: CaseStatus,
) -> Result<bool, sqlx::Error> {
    let allowed_from: &[CaseStatus] = match started_from {
        CaseStatus::Draft => &[CaseStatus::Draft],
        CaseStatus::Rejected => &DRAFTABLE_STATUSES,
        _ => return Ok(false),
    };
    let res = sqlx::query(
        "UPDATE cases SET status = $3
         WHERE operator_id = $1 AND id = $2 AND status = ANY($4)",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(CaseStatus::NeedsManualHandling)
    .bind(allowed_from)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub(crate) async fn mark_done(
    conn: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        "UPDATE cases SET status = $3
         WHERE operator_id = $1 AND id = $2 AND status = $4",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(CaseStatus::Done)
    .bind(CaseStatus::AwaitingResponses)
    .execute(conn)
    .await?;
    Ok(res.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::CaseStatus;

    #[test]
    fn active_case_statuses_lock_trip_and_terminal_statuses_do_not() {
        for status in [
            CaseStatus::Draft,
            CaseStatus::Submitted,
            CaseStatus::Rejected,
            CaseStatus::Approved,
            CaseStatus::AwaitingResponses,
        ] {
            assert!(status.locks_trip(), "{status} seharusnya mengunci Trip");
        }
        for status in [CaseStatus::Done, CaseStatus::NeedsManualHandling] {
            assert!(!status.locks_trip(), "{status} seharusnya tidak mengunci Trip");
        }
    }

    #[test]
    fn status_display_uses_snake_case_db_values() {
        assert_eq!(CaseStatus::Draft.to_string(), "draft");
        assert_eq!(CaseStatus::AwaitingResponses.to_string(), "awaiting_responses");
        assert_eq!(
            CaseStatus::NeedsManualHandling.to_string(),
            "needs_manual_handling"
        );
    }
}
