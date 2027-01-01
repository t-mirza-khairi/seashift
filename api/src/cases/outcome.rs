//! Hasil Kasus: rekap jawaban Peserta dan uang nyata setelah Kasus disetujui.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{PgPool, types::Uuid};

use crate::cash::{CashError, ParticipantChoice, add};

#[derive(sqlx::FromRow)]
struct DecidedTrip {
    trip_id: Uuid,
    mixed_out: i64,
    all_join_out: i64,
}

#[derive(sqlx::FromRow)]
struct Answer {
    trip_id: Uuid,
    choice: Option<ParticipantChoice>,
    is_default: bool,
    refund: i64,
    refund_paid: bool,
    voucher: i64,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct AnswerCounts {
    pub join: u32,
    pub voucher: u32,
    pub refund: u32,
    pub pending: u32,
    pub defaulted: u32,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct MoneyOut {
    pub actual_out: i64,
    pub simulated_mixed_out: i64,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct RefundTotals {
    pub total: i64,
    pub paid: i64,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct OutcomeSummary {
    pub provisional: bool,
    pub answers: AnswerCounts,
    pub money: MoneyOut,
    pub refund: RefundTotals,
    pub voucher_total: i64,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct CaseOutcome {
    pub case_id: Uuid,
    #[serde(flatten)]
    pub summary: OutcomeSummary,
    pub opened_at: DateTime<Utc>,
    pub approved_at: DateTime<Utc>,
}

#[derive(Debug)]
pub enum OutcomeError {
    NotFound,
    NotApproved,
    Cash(CashError),
    Db(sqlx::Error),
}

impl From<sqlx::Error> for OutcomeError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(error)
    }
}

impl From<CashError> for OutcomeError {
    fn from(error: CashError) -> Self {
        Self::Cash(error)
    }
}

fn summarize(trips: &[DecidedTrip], answers: &[Answer]) -> Result<OutcomeSummary, CashError> {
    let mut summary = OutcomeSummary::default();
    let mut running_trips = HashSet::new();

    for answer in answers {
        match answer.choice {
            Some(ParticipantChoice::Join) => {
                summary.answers.join += 1;
                running_trips.insert(answer.trip_id);
            }
            Some(ParticipantChoice::Voucher) => summary.answers.voucher += 1,
            Some(ParticipantChoice::Refund) => summary.answers.refund += 1,
            None => summary.answers.pending += 1,
        }
        if answer.is_default {
            summary.answers.defaulted += 1;
        }
        summary.refund.total = add(summary.refund.total, answer.refund)?;
        if answer.refund_paid {
            summary.refund.paid = add(summary.refund.paid, answer.refund)?;
        }
        summary.voucher_total = add(summary.voucher_total, answer.voucher)?;
    }

    summary.provisional = summary.answers.pending > 0;
    summary.money.actual_out = summary.refund.total;
    for trip in trips {
        summary.money.simulated_mixed_out = add(summary.money.simulated_mixed_out, trip.mixed_out)?;
        // Biaya tambahan Rute hanya keluar kalau Trip tetap berangkat.
        if running_trips.contains(&trip.trip_id) {
            summary.money.actual_out = add(summary.money.actual_out, trip.all_join_out)?;
        }
    }
    Ok(summary)
}

/// Hanya membaca data. Trip yang sudah pindah ke Kasus lain tidak ikut dihitung.
pub async fn case_outcome(
    pool: &PgPool,
    operator_id: Uuid,
    case_id: Uuid,
) -> Result<CaseOutcome, OutcomeError> {
    // Satu snapshot untuk semua query, supaya Trip yang pindah Kasus di tengah jalan tidak membuat
    // daftar Trip dan jawaban Peserta berbeda.
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .await?;

    let (opened_at, approved_at): (DateTime<Utc>, Option<DateTime<Utc>>) = sqlx::query_as(
        "SELECT created_at, approved_at FROM cases WHERE operator_id = $1 AND id = $2",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(OutcomeError::NotFound)?;
    let approved_at = approved_at.ok_or(OutcomeError::NotApproved)?;

    // LEFT JOIN: Trip tanpa Opsi Trip atau simulasi yang tidak lengkap menghasilkan NULL dan gagal
    // dibaca sebagai i64, bukan hilang atau dianggap nol.
    let trips: Vec<DecidedTrip> = sqlx::query_as(
        "SELECT ct.trip_id,
                (o.cash_simulation #>> '{mixed,out}')::bigint AS mixed_out,
                (o.cash_simulation #>> '{all_join,out}')::bigint AS all_join_out
         FROM case_trips ct
         LEFT JOIN trip_options o ON o.operator_id = ct.operator_id AND o.id = ct.decision_option_id
         WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.active",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_all(&mut *tx)
    .await?;

    let answers: Vec<Answer> = sqlx::query_as(
        "SELECT ct.trip_id, l.choice, l.is_default,
                coalesce(r.amount, 0) AS refund,
                r.paid_at IS NOT NULL AS refund_paid,
                coalesce(v.amount, 0) AS voucher
         FROM case_trips ct
         JOIN participants p ON p.operator_id = ct.operator_id AND p.trip_id = ct.trip_id
         JOIN option_links l ON l.operator_id = ct.operator_id AND l.case_id = ct.case_id
              AND l.participant_id = p.id
         LEFT JOIN refund_obligations r ON r.operator_id = l.operator_id AND r.case_id = l.case_id
              AND r.participant_id = l.participant_id
         LEFT JOIN vouchers v ON v.operator_id = l.operator_id AND v.case_id = l.case_id
              AND v.participant_id = l.participant_id
         WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.active",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(CaseOutcome {
        case_id,
        summary: summarize(&trips, &answers)?,
        opened_at,
        approved_at,
    })
}

#[cfg(test)]
mod tests {
    use super::ParticipantChoice::{Join, Refund, Voucher};
    use super::*;

    fn trip(id: u128, mixed_out: i64, all_join_out: i64) -> DecidedTrip {
        DecidedTrip {
            trip_id: Uuid::from_u128(id),
            mixed_out,
            all_join_out,
        }
    }

    fn answer(trip: u128, choice: Option<ParticipantChoice>) -> Answer {
        Answer {
            trip_id: Uuid::from_u128(trip),
            choice,
            is_default: false,
            refund: if choice == Some(Refund) { 800_000 } else { 0 },
            refund_paid: false,
            voucher: if choice == Some(Voucher) {
                1_200_000
            } else {
                0
            },
        }
    }

    #[test]
    fn all_join_only_costs_the_extra_route_cost() {
        let trips = [trip(1, 950_000, 150_000)];
        let answers = [answer(1, Some(Join)), answer(1, Some(Join))];
        let result = summarize(&trips, &answers).unwrap();
        assert_eq!(result.answers.join, 2);
        assert_eq!(result.money.actual_out, 150_000);
        assert_eq!(result.money.simulated_mixed_out, 950_000);
        assert!(!result.provisional);
    }

    #[test]
    fn all_refund_separates_paid_from_total() {
        let mut paid = answer(1, Some(Refund));
        paid.refund_paid = true;
        let answers = [paid, answer(1, Some(Refund))];
        let result = summarize(&[trip(1, 800_000, 0)], &answers).unwrap();
        assert_eq!(result.answers.refund, 2);
        assert_eq!(
            result.refund,
            RefundTotals {
                total: 1_600_000,
                paid: 800_000
            }
        );
        assert_eq!(result.money.actual_out, 1_600_000);
    }

    #[test]
    fn mixed_answers_charge_only_trips_that_run() {
        let trips = [trip(1, 500_000, 150_000), trip(2, 300_000, 250_000)];
        let answers = [
            answer(1, Some(Join)),
            answer(1, Some(Refund)),
            answer(2, Some(Voucher)),
        ];
        let result = summarize(&trips, &answers).unwrap();
        assert_eq!(result.money.actual_out, 950_000);
        assert_eq!(result.money.simulated_mixed_out, 800_000);
        assert_eq!(result.voucher_total, 1_200_000);
    }

    #[test]
    fn reroute_without_joiners_has_no_route_cost() {
        let answers = [answer(1, Some(Refund)), answer(1, Some(Voucher))];
        let result = summarize(&[trip(1, 950_000, 150_000)], &answers).unwrap();
        assert_eq!(result.money.actual_out, 800_000);
    }

    #[test]
    fn unanswered_participant_makes_result_provisional() {
        let mut defaulted = answer(1, Some(Join));
        defaulted.is_default = true;
        let result = summarize(&[trip(1, 0, 0)], &[defaulted, answer(1, None)]).unwrap();
        assert!(result.provisional);
        assert_eq!(
            result.answers,
            AnswerCounts {
                join: 1,
                pending: 1,
                defaulted: 1,
                ..Default::default()
            }
        );
    }

    #[test]
    fn overflow_is_an_error_not_a_panic() {
        let trips = [trip(1, i64::MAX, 0), trip(2, 1, 0)];
        assert_eq!(summarize(&trips, &[]), Err(CashError::Overflow));
    }
}
