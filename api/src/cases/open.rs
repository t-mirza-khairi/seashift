use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};
use sqlx::{
    PgConnection, PgPool, Postgres, Transaction,
    types::{Json as SqlJson, Uuid},
};

use super::lifecycle::{self, CaseStatus, TransitionError};
use crate::{
    affected::{self, AffectedTrip, HORIZON_HOURS, Reason, SailingNotice, Trip},
    trip_data::{self, TripDataError},
    weather::Warning,
};

pub const DAILY_CASE_LIMIT: i64 = 20;

#[derive(Debug)]
pub enum OpenCaseError {
    SimulationRateLimited,
    DailyLimitReached,
    IncompleteRoute(Uuid),
    Db(sqlx::Error),
}

impl From<TripDataError> for OpenCaseError {
    fn from(error: TripDataError) -> Self {
        match error {
            TripDataError::IncompleteRoute { route_id } => Self::IncompleteRoute(route_id),
            TripDataError::Db(e) => Self::Db(e),
            TripDataError::NotFound | TripDataError::InvalidTriggerData(_) => {
                Self::Db(sqlx::Error::Protocol(error.to_string()))
            }
        }
    }
}

impl From<sqlx::Error> for OpenCaseError {
    fn from(error: sqlx::Error) -> Self {
        Self::Db(error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedCase {
    pub id: Uuid,
    pub operator_id: Uuid,
    pub trigger_id: Uuid,
    pub status: CaseStatus,
    pub trip_ids: Vec<Uuid>,
    pub updated: bool,
}

/// Hasil satu putaran polling. Kegagalan satu Operator dihitung, bukan menghentikan yang lain.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SnapshotCases {
    pub opened: Vec<OpenedCase>,
    pub failed_operators: usize,
}

#[derive(sqlx::FromRow)]
struct ActiveCaseTrip {
    trip_id: Uuid,
    case_id: Uuid,
    status: CaseStatus,
    decision_kind: Option<String>,
}

async fn load_active_case_trips(
    conn: &mut PgConnection,
    operator_id: Uuid,
    affected_ids: &[Uuid],
) -> Result<HashMap<Uuid, ActiveCaseTrip>, sqlx::Error> {
    let rows: Vec<ActiveCaseTrip> = sqlx::query_as(
        "SELECT ct.trip_id, ct.case_id, c.status, o.kind AS decision_kind
                 FROM case_trips ct
                 JOIN cases c ON c.operator_id = ct.operator_id AND c.id = ct.case_id
                 LEFT JOIN trip_options o ON o.operator_id = ct.operator_id AND o.id = ct.decision_option_id
                 WHERE ct.operator_id = $1 AND ct.active AND ct.trip_id = ANY($2)
                 ORDER BY c.created_at, c.id
                 FOR UPDATE OF c",
    )
    .bind(operator_id)
    .bind(affected_ids)
    .fetch_all(&mut *conn)
    .await?;

    Ok(rows.into_iter().map(|r| (r.trip_id, r)).collect())
}

/// Kasus belum disetujui yang diperbarui Pemicu baru: yang sudah memuat salah satu Trip Terdampak.
/// Untuk BMKG, Kasus dengan Pemicu BMKG juga dicari, karena peringatan yang mereda bisa
/// mengeluarkan Trip dari sana. Kunci Operator sudah dipegang pemanggil.
async fn find_unapproved_case(
    conn: &mut PgConnection,
    operator_id: Uuid,
    affected_ids: &[Uuid],
    from_bmkg: bool,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT c.id
         FROM cases c
         CROSS JOIN LATERAL (
             SELECT EXISTS (
                        SELECT 1 FROM case_trips ct
                        WHERE ct.operator_id = c.operator_id AND ct.case_id = c.id
                          AND ct.active AND ct.trip_id = ANY($2)
                    ) AS has_affected_trip,
                    EXISTS (
                        SELECT 1 FROM triggers t
                        WHERE t.operator_id = c.operator_id AND t.snapshot_id IS NOT NULL
                          AND (t.id = c.trigger_id OR t.id IN (
                              SELECT p.trigger_id FROM case_previous_triggers p
                              WHERE p.operator_id = c.operator_id AND p.case_id = c.id))
                    ) AS has_bmkg
         ) m
         WHERE c.operator_id = $1 AND c.status = ANY($3)
           AND (m.has_affected_trip OR ($4 AND m.has_bmkg))
         ORDER BY m.has_affected_trip DESC, c.created_at, c.id
         LIMIT 1
         FOR UPDATE OF c",
    )
    .bind(operator_id)
    .bind(affected_ids)
    .bind([CaseStatus::Draft, CaseStatus::Submitted, CaseStatus::Rejected].as_slice())
    .bind(from_bmkg)
    .fetch_optional(conn)
    .await
}

/// Ganti isi draf: Trip aktif Kasus menjadi persis `trips`, Opsi Trip dan keputusan lama dihapus.
async fn replace_case_trips(
    tx: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
    trips: &[&AffectedTrip],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE case_trips
         SET active = false, decision_option_id = NULL, decided_by = NULL, decided_at = NULL
         WHERE operator_id = $1 AND case_id = $2",
    )
    .bind(operator_id)
    .bind(case_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM trip_options WHERE operator_id = $1 AND case_id = $2")
        .bind(operator_id)
        .bind(case_id)
        .execute(&mut *tx)
        .await?;

    for item in trips {
        sqlx::query(
            "INSERT INTO case_trips (case_id, trip_id, operator_id, active,
                                     original_vessel_id, original_route_id, affected_reasons)
             SELECT $1, t.id, t.operator_id, true, t.vessel_id, t.route_id, $4
             FROM trips t WHERE t.operator_id = $3 AND t.id = $2
             ON CONFLICT (case_id, trip_id) DO UPDATE
             SET active = true,
                 original_vessel_id = EXCLUDED.original_vessel_id,
                 original_route_id = EXCLUDED.original_route_id,
                 affected_reasons = EXCLUDED.affected_reasons",
        )
        .bind(case_id)
        .bind(item.trip_id)
        .bind(operator_id)
        .bind(SqlJson(&item.reasons))
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

/// Membandingkan isi tanpa melihat urutan, karena urutan peringatan BMKG tidak tetap.
fn same_items<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    let count = |items: &[T], x: &T| items.iter().filter(|y| *y == x).count();
    a.len() == b.len() && a.iter().all(|x| count(a, x) == count(b, x))
}

/// Peringatan untuk Perairan yang dilewati salah satu Trip.
fn warnings_on_trips<'a>(warnings: &'a [Warning], trips: &[&Trip]) -> Vec<&'a Warning> {
    warnings
        .iter()
        .filter(|w| {
            trips
                .iter()
                .flat_map(|t| &t.destinations)
                .any(|d| d.sea_area_name == w.sea_area_name)
        })
        .collect()
}

/// True bila Trip Terdampak, alasannya, dan peringatan di Perairannya sama dengan yang sudah
/// dipakai Kasus. Hanya untuk Pemicu BMKG; Maklumat dan Simulasi Badai baru selalu mengubah Kasus.
async fn case_is_unchanged(
    tx: &mut PgConnection,
    operator_id: Uuid,
    case_id: Uuid,
    trips: &[&Trip],
    affected: &[&AffectedTrip],
    old_warnings: &[Warning],
    warnings: &[Warning],
) -> Result<bool, sqlx::Error> {
    let old_trips: Vec<(Uuid, Option<SqlJson<Vec<Reason>>>)> = sqlx::query_as(
        "SELECT trip_id, affected_reasons FROM case_trips
         WHERE operator_id = $1 AND case_id = $2 AND active",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_all(&mut *tx)
    .await?;
    let same_trips = old_trips.len() == affected.len()
        && affected.iter().all(|item| {
            old_trips.iter().any(|(trip_id, reasons)| {
                *trip_id == item.trip_id
                    && reasons.as_ref().is_some_and(|r| same_items(&r.0, &item.reasons))
            })
        });

    // Masa berlaku tidak tersimpan di `affected_reasons`, padahal menentukan `find_weather_window`.
    Ok(same_trips
        && same_items(
            &warnings_on_trips(old_warnings, trips),
            &warnings_on_trips(warnings, trips),
        ))
}

enum TriggerSource {
    BmkgWarning(Uuid),
    StormSimulation,
    SailingNotice(Uuid),
}

async fn open_case_in_tx(
    tx: &mut PgConnection,
    operator_id: Uuid,
    source: TriggerSource,
    warnings: &[Warning],
    notices: &[SailingNotice],
    now: DateTime<Utc>,
) -> Result<Option<OpenedCase>, OpenCaseError> {
    // Kunci baris Operator sebelum membaca Trip, supaya perubahan Trip yang baru di-commit ikut
    // terbaca. Kunci yang sama membuat cek batas pemakaian aman dari request paralel.
    sqlx::query("SELECT id FROM operators WHERE id = $1 FOR UPDATE")
        .bind(operator_id)
        .execute(&mut *tx)
        .await?;

    let horizon_end = now + TimeDelta::hours(HORIZON_HOURS);
    let trips = trip_data::load_operator_trips(&mut *tx, operator_id, now, horizon_end).await?;
    let newly_affected: Vec<Uuid> = affected::find_affected_trips(&trips, warnings, notices, now)
        .iter()
        .map(|item| item.trip_id)
        .collect();
    let from_bmkg = matches!(source, TriggerSource::BmkgWarning(_));
    let target = find_unapproved_case(&mut *tx, operator_id, &newly_affected, from_bmkg).await?;
    let nothing_to_do = newly_affected.is_empty() && target.is_none();
    if from_bmkg && nothing_to_do {
        return Ok(None);
    }

    if matches!(source, TriggerSource::StormSimulation) {
        let recently_simulated: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1 FROM triggers
                WHERE operator_id = $1
                  AND kind = 'storm_simulation'
                  AND created_at > now() - interval '1 minute'
            )",
        )
        .bind(operator_id)
        .fetch_one(&mut *tx)
        .await?;
        if recently_simulated {
            return Err(OpenCaseError::SimulationRateLimited);
        }
    }

    let cases_today: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM cases
         WHERE operator_id = $1
           AND created_at >= date_trunc('day', now() AT TIME ZONE 'Asia/Jakarta') AT TIME ZONE 'Asia/Jakarta'",
    )
    .bind(operator_id)
    .fetch_one(&mut *tx)
    .await?;
    if cases_today >= DAILY_CASE_LIMIT {
        return Err(OpenCaseError::DailyLimitReached);
    }

    if nothing_to_do {
        return Ok(None);
    }

    let trigger_id: Option<Uuid> = match source {
        TriggerSource::BmkgWarning(snapshot_id) => {
            sqlx::query_scalar(
                "INSERT INTO triggers (operator_id, kind, snapshot_id)
             VALUES ($1, 'bmkg_warning', $2)
             ON CONFLICT (operator_id, snapshot_id) WHERE snapshot_id IS NOT NULL DO NOTHING
             RETURNING id",
            )
            .bind(operator_id)
            .bind(snapshot_id)
            .fetch_optional(&mut *tx)
            .await?
        }
        TriggerSource::StormSimulation => {
            let serialized =
                serde_json::to_value(warnings).unwrap_or_else(|_| serde_json::json!([]));
            Some(
                sqlx::query_scalar(
                    "INSERT INTO triggers (operator_id, kind, simulated_warnings)
                 VALUES ($1, 'storm_simulation', $2) RETURNING id",
                )
                .bind(operator_id)
                .bind(serialized)
                .fetch_one(&mut *tx)
                .await?,
            )
        }
        TriggerSource::SailingNotice(notice_id) => Some(
            sqlx::query_scalar(
                "INSERT INTO triggers (operator_id, kind, notice_id)
             VALUES ($1, 'sailing_notice', $2) RETURNING id",
            )
            .bind(operator_id)
            .bind(notice_id)
            .fetch_one(&mut *tx)
            .await?,
        ),
    };
    let Some(trigger_id) = trigger_id else {
        return Ok(None);
    };

    // Sejak titik ini, `None` membuat pemanggil me-rollback, jadi Pemicu dan Kasus di bawah ikut batal.
    let (case_id, old_inputs) = match target {
        Some(case_id) => {
            let old = trip_data::load_trigger_inputs(&mut *tx, operator_id, case_id).await?;
            lifecycle::replace_trigger(&mut *tx, operator_id, case_id, trigger_id).await?;
            (case_id, Some(old))
        }
        None => (
            lifecycle::insert_draft(&mut *tx, operator_id, trigger_id).await?,
            None,
        ),
    };

    // Hitung dari semua Pemicu Kasus lewat fungsi yang sama dengan tool agen, supaya Trip yang
    // masih terkena Pemicu lama tidak keluar dan hasilnya sama dengan yang dilihat agen.
    let inputs = trip_data::load_trigger_inputs(&mut *tx, operator_id, case_id).await?;
    let all_warnings = inputs.warnings.unwrap_or_default();
    let affected = affected::find_affected_trips(&trips, &all_warnings, &inputs.notices, now);

    let affected_ids: Vec<Uuid> = affected.iter().map(|item| item.trip_id).collect();
    let active_map = load_active_case_trips(&mut *tx, operator_id, &affected_ids).await?;
    let mut to_deactivate: Vec<(Uuid, Uuid)> = Vec::new();
    let mut trip_ids: Vec<Uuid> = Vec::new();

    for &trip_id in &affected_ids {
        match active_map.get(&trip_id) {
            None => trip_ids.push(trip_id),
            Some(act) if act.case_id == case_id => trip_ids.push(trip_id),
            Some(act)
                if matches!(
                    act.status,
                    CaseStatus::Approved | CaseStatus::AwaitingResponses | CaseStatus::Done
                ) && act.decision_kind.as_deref() == Some("postpone") =>
            {
                to_deactivate.push((act.case_id, trip_id));
                trip_ids.push(trip_id);
            }
            Some(_) => {}
        }
    }
    if trip_ids.is_empty() {
        return Ok(None);
    }
    let case_affected: Vec<&AffectedTrip> =
        affected.iter().filter(|a| trip_ids.contains(&a.trip_id)).collect();

    if from_bmkg && let Some(old) = &old_inputs {
        let case_trips: Vec<&Trip> = trips.iter().filter(|t| trip_ids.contains(&t.id)).collect();
        if case_is_unchanged(
            &mut *tx,
            operator_id,
            case_id,
            &case_trips,
            &case_affected,
            old.warnings.as_deref().unwrap_or_default(),
            &all_warnings,
        )
        .await?
        {
            return Ok(None);
        }
    }

    for (old_case_id, trip_id) in to_deactivate {
        sqlx::query(
            "UPDATE case_trips SET active = false
             WHERE operator_id = $1 AND case_id = $2 AND trip_id = $3 AND active",
        )
        .bind(operator_id)
        .bind(old_case_id)
        .bind(trip_id)
        .execute(&mut *tx)
        .await?;
    }
    replace_case_trips(&mut *tx, operator_id, case_id, &case_affected).await?;

    Ok(Some(OpenedCase {
        id: case_id,
        operator_id,
        trigger_id,
        status: CaseStatus::Draft,
        trip_ids,
        updated: target.is_some(),
    }))
}

async fn open_case_for_operator(
    pool: &PgPool,
    operator_id: Uuid,
    source: TriggerSource,
    warnings: &[Warning],
    now: DateTime<Utc>,
) -> Result<Option<OpenedCase>, OpenCaseError> {
    let mut tx = pool.begin().await?;
    let opened = open_case_in_tx(&mut tx, operator_id, source, warnings, &[], now).await?;
    if opened.is_some() {
        tx.commit().await?;
    } else {
        tx.rollback().await?;
    }
    Ok(opened)
}

pub(crate) async fn open_case_for_notice_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    operator_id: Uuid,
    notice_id: Uuid,
    notice: &SailingNotice,
    now: DateTime<Utc>,
) -> Result<Option<OpenedCase>, OpenCaseError> {
    open_case_in_tx(
        tx,
        operator_id,
        TriggerSource::SailingNotice(notice_id),
        &[],
        std::slice::from_ref(notice),
        now,
    )
    .await
}

pub async fn open_cases_for_snapshot(
    pool: &PgPool,
    snapshot_id: Uuid,
    now: DateTime<Utc>,
) -> Result<SnapshotCases, sqlx::Error> {
    // Snapshot tanpa peringatan tetap diproses, karena bisa mengeluarkan Trip dari Kasus.
    let warnings = trip_data::load_snapshot_warnings(pool, snapshot_id).await?;

    let horizon_end = now + TimeDelta::hours(HORIZON_HOURS);
    let operator_ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT operator_id FROM trips
         WHERE status <> 'cancelled' AND departure_at >= $1 AND departure_at <= $2
         ORDER BY operator_id",
    )
    .bind(now)
    .bind(horizon_end)
    .fetch_all(pool)
    .await?;

    let mut result = SnapshotCases::default();
    for operator_id in operator_ids {
        match open_case_for_operator(
            pool,
            operator_id,
            TriggerSource::BmkgWarning(snapshot_id),
            &warnings,
            now,
        )
        .await
        {
            Ok(Some(case)) => result.opened.push(case),
            Ok(None)
            | Err(OpenCaseError::DailyLimitReached | OpenCaseError::SimulationRateLimited) => {}
            Err(OpenCaseError::IncompleteRoute(route_id)) => {
                eprintln!(
                    "open_cases_for_snapshot: lewati Operator {operator_id}, Destinasi Rute {route_id} tidak lengkap"
                );
            }
            Err(OpenCaseError::Db(e)) => {
                eprintln!("open_cases_for_snapshot: gagal membuka Kasus Operator {operator_id}: {e}");
                result.failed_operators += 1;
            }
        }
    }
    Ok(result)
}

pub async fn open_case_for_simulation(
    pool: &PgPool,
    operator_id: Uuid,
    warnings: &[Warning],
    now: DateTime<Utc>,
) -> Result<Option<OpenedCase>, OpenCaseError> {
    if warnings.is_empty() {
        return Ok(None);
    }
    open_case_for_operator(
        pool,
        operator_id,
        TriggerSource::StormSimulation,
        warnings,
        now,
    )
    .await
}

#[derive(Debug)]
pub(crate) enum RedraftError {
    Transition(TransitionError),
    NoAffectedTrips,
    TripData(TripDataError),
}

impl From<TransitionError> for RedraftError {
    fn from(error: TransitionError) -> Self {
        Self::Transition(error)
    }
}

impl From<TripDataError> for RedraftError {
    fn from(error: TripDataError) -> Self {
        Self::TripData(error)
    }
}

impl From<sqlx::Error> for RedraftError {
    fn from(error: sqlx::Error) -> Self {
        Self::TripData(TripDataError::Db(error))
    }
}

/// Kembalikan Kasus Perlu Penanganan Manual ke draf kosong. Trip-nya dihitung ulang, karena selama
/// status itu Trip boleh diubah manual, sudah berangkat, atau tidak lagi terdampak.
pub(crate) async fn redraft_manual_case(
    pool: &PgPool,
    operator_id: Uuid,
    case_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), RedraftError> {
    let mut tx = pool.begin().await?;
    // Urutan kunci Operator lalu Kasus sama dengan pembukaan Kasus. Permintaan kedua yang bersamaan
    // menunggu di sini, lalu ditolak karena statusnya sudah draf.
    sqlx::query("SELECT id FROM operators WHERE id = $1 FOR UPDATE")
        .bind(operator_id)
        .execute(&mut *tx)
        .await?;
    lifecycle::reopen_manual(&mut tx, operator_id, case_id).await?;

    let case_trip_ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT trip_id FROM case_trips WHERE operator_id = $1 AND case_id = $2 AND active",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_all(&mut *tx)
    .await?;
    let inputs = trip_data::load_trigger_inputs(&mut tx, operator_id, case_id).await?;
    let horizon_end = now + TimeDelta::hours(HORIZON_HOURS);
    let trips = trip_data::load_operator_trips(&mut tx, operator_id, now, horizon_end).await?;
    let affected = affected::find_affected_trips(
        &trips,
        &inputs.warnings.unwrap_or_default(),
        &inputs.notices,
        now,
    );
    let still_affected: Vec<&AffectedTrip> =
        affected.iter().filter(|a| case_trip_ids.contains(&a.trip_id)).collect();
    if still_affected.is_empty() {
        return Err(RedraftError::NoAffectedTrips);
    }
    replace_case_trips(&mut tx, operator_id, case_id, &still_affected).await?;
    tx.commit().await?;
    Ok(())
}
