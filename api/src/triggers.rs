use std::time::Duration;

use axum::{
    Json,
    extract::{
        Path, State,
        rejection::{JsonRejection, PathRejection},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, TimeDelta, Utc};
use serde::Deserialize;
use serde_json::json;
use sqlx::{PgPool, types::Uuid};
use tokio::time::{MissedTickBehavior, interval};

use crate::{
    AppState, affected, api_error,
    cases::{self, CaseStatus, OpenCaseError, OpenedCase},
    internal, invalid_input,
    notice::{self, ConfirmNoticeError, NoticeCorrection},
    runner::CaseRunner,
    session::SessionUser,
    trace::CaseStatusEvent,
    weather::{self, Warning, WeatherSource},
};

pub const POLL_INTERVAL: Duration = Duration::from_secs(60 * 60);

pub async fn poll_once(
    pool: &PgPool,
    source: &impl WeatherSource,
    now: DateTime<Utc>,
    hc_url: Option<&str>,
) -> Result<Vec<OpenedCase>, sqlx::Error> {
    poll_once_with_runner(pool, source, now, hc_url, None).await
}

pub async fn poll_once_with_runner(
    pool: &PgPool,
    source: &impl WeatherSource,
    now: DateTime<Utc>,
    hc_url: Option<&str>,
    runner: Option<&CaseRunner>,
) -> Result<Vec<OpenedCase>, sqlx::Error> {
    let Some(snapshot_id) = weather::fetch_and_store(pool, source).await? else {
        return Ok(Vec::new());
    };

    let opened = cases::open_cases_for_snapshot(pool, snapshot_id, now).await?;
    if let Some(runner) = runner {
        for case in &opened {
            if case.updated {
                runner.publish_reset(case.operator_id, case.id);
            }
            runner.enqueue_case(case.operator_id, case.id, case.updated);
        }
    }
    if let Some(url) = hc_url.map(str::trim).filter(|u| !u.is_empty()) {
        ping_healthcheck(url).await;
    }
    Ok(opened)
}

pub async fn run_poller(
    pool: PgPool,
    source: impl WeatherSource,
    period: Duration,
    hc_url: Option<String>,
) {
    run_poller_with_runner(pool, source, period, hc_url, None).await;
}

pub async fn run_poller_with_runner(
    pool: PgPool,
    source: impl WeatherSource,
    period: Duration,
    hc_url: Option<String>,
    runner: Option<CaseRunner>,
) {
    let mut ticker = interval(period);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        ticker.tick().await;
        if let Err(e) = poll_once_with_runner(
            &pool,
            &source,
            Utc::now(),
            hc_url.as_deref(),
            runner.as_ref(),
        )
        .await
        {
            eprintln!("bmkg poller gagal: {e}");
        }
    }
}

async fn ping_healthcheck(url: &str) {
    let res = reqwest::Client::new()
        .get(url)
        .timeout(Duration::from_secs(10))
        .send()
        .await;
    match res {
        Ok(r) if r.status().is_success() => {}
        Ok(r) => eprintln!("healthcheck BMKG menjawab {}", r.status()),
        // Hilangkan URL dari pesan error agar token ping HC_BMKG_URL tidak bocor ke log.
        Err(e) => eprintln!("healthcheck BMKG gagal: {}", e.without_url()),
    }
}

#[derive(Deserialize)]
pub struct StormSimulationInput {
    sea_area_code: String,
    category: String,
}

pub async fn simulate_storm(
    State(state): State<AppState>,
    user: SessionUser,
    body: Result<Json<StormSimulationInput>, JsonRejection>,
) -> Result<Response, Response> {
    let Json(body) = body.map_err(|_| invalid_input("isi request tidak valid"))?;
    let category = body.category.trim();
    let Some(wave_max_m) = weather::wave_max_m(category) else {
        return Err(invalid_input("kategori gelombang tidak valid"));
    };
    let sea_area_input = body.sea_area_code.trim();
    let Some(sea_area_name): Option<String> = sqlx::query_scalar(
        "SELECT name FROM sea_areas WHERE code = $1 OR name = $1
         UNION
         SELECT sea_area_name FROM weather_warnings WHERE sea_area_name = $1
         LIMIT 1",
    )
    .bind(sea_area_input)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal)?
    else {
        return Err(invalid_input("Perairan BMKG tidak dikenal"));
    };

    let now = Utc::now();
    let warning = Warning {
        sea_area_name,
        category: category.to_string(),
        wave_max_m,
        valid_from: now,
        valid_until: now + TimeDelta::hours(affected::HORIZON_HOURS) + TimeDelta::seconds(1),
    };

    let opened = cases::open_case_for_simulation(&state.pool, user.operator_id, &[warning], now)
        .await
        .map_err(|e| match e {
            OpenCaseError::SimulationRateLimited => api_error(
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "Simulasi Badai dibatasi 1 kali per menit per Operator",
            ),
            OpenCaseError::DailyLimitReached => api_error(
                StatusCode::TOO_MANY_REQUESTS,
                "daily_case_limit",
                "batas 20 Kasus per hari untuk Operator ini sudah tercapai",
            ),
            OpenCaseError::IncompleteRoute(route_id) => {
                internal(format!("Destinasi Rute {route_id} tidak lengkap"))
            }
            OpenCaseError::Db(err) => internal(err),
        })?;

    let Some(opened) = opened else {
        return Err(api_error(
            StatusCode::CONFLICT,
            "no_affected_trips",
            "tidak ada Trip Terdampak baru untuk disimulasikan",
        ));
    };

    if opened.updated {
        state.trace_hub.publish_status(
            user.operator_id,
            CaseStatusEvent {
                case_id: opened.id,
                status: CaseStatus::Draft,
                reason: None,
            },
        );
    }
    state.runner.enqueue_case(user.operator_id, opened.id, opened.updated);
    Ok((StatusCode::ACCEPTED, Json(json!({ "case_id": opened.id }))).into_response())
}

pub async fn confirm_sailing_notice(
    State(state): State<AppState>,
    user: SessionUser,
    id: Result<Path<Uuid>, PathRejection>,
    body: Result<Json<NoticeCorrection>, JsonRejection>,
) -> Result<Response, Response> {
    let Path(notice_id) =
        id.map_err(|_| api_error(StatusCode::NOT_FOUND, "not_found", "Maklumat tidak ditemukan"))?;
    let Json(correction) = body.map_err(|_| invalid_input("isi request tidak valid"))?;

    let opened = notice::confirm_notice(
        &state.pool,
        user.operator_id,
        user.user_id,
        notice_id,
        correction,
        Utc::now(),
    )
    .await
    .map_err(|e| match e {
        ConfirmNoticeError::NotFound => {
            api_error(StatusCode::NOT_FOUND, "not_found", "Maklumat tidak ditemukan")
        }
        ConfirmNoticeError::AlreadyConfirmed => api_error(
            StatusCode::CONFLICT,
            "already_confirmed",
            "Maklumat sudah dikonfirmasi sebelumnya",
        ),
        ConfirmNoticeError::InvalidInput(msg) => invalid_input(&msg),
        ConfirmNoticeError::NoAffectedTrips => api_error(
            StatusCode::CONFLICT,
            "no_affected_trips",
            "tidak ada Trip Terdampak baru untuk Maklumat ini",
        ),
        ConfirmNoticeError::DailyLimitReached => api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "daily_case_limit",
            "batas 20 Kasus per hari untuk Operator ini sudah tercapai",
        ),
        ConfirmNoticeError::IncompleteRoute(route_id) => {
            internal(format!("Destinasi Rute {route_id} tidak lengkap"))
        }
        ConfirmNoticeError::Db(err) => internal(err),
    })?;

    if opened.updated {
        state.trace_hub.publish_status(
            user.operator_id,
            CaseStatusEvent {
                case_id: opened.id,
                status: CaseStatus::Draft,
                reason: None,
            },
        );
    }
    state.runner.enqueue_case(user.operator_id, opened.id, opened.updated);
    Ok((StatusCode::ACCEPTED, Json(json!({ "case_id": opened.id }))).into_response())
}
