use std::time::Duration;

use axum::{
    Json,
    extract::{
        Multipart, Path, State,
        multipart::MultipartRejection,
        rejection::{JsonRejection, PathRejection},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{PgPool, types::Uuid};
use tokio::time::{MissedTickBehavior, interval};

use crate::{
    AppState, affected, api_error,
    cases::{self, CaseStatus, OpenCaseError, OpenedCase},
    internal, invalid_input,
    notice::{self, ConfirmNoticeError, NoticeCorrection, UploadNoticeError},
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

#[derive(Serialize, sqlx::FromRow)]
struct WeatherWarningOut {
    sea_area_name: String,
    category: String,
    wave_max_m: f64,
}

#[derive(Serialize)]
pub struct LatestWeather {
    fetched_at: Option<DateTime<Utc>>,
    stale: bool,
    warnings: Vec<WeatherWarningOut>,
}

pub async fn latest_weather(
    State(state): State<AppState>,
    _user: SessionUser,
) -> Result<Json<LatestWeather>, Response> {
    let Some(snapshot) = weather::latest_snapshot(&state.pool)
        .await
        .map_err(internal)?
    else {
        return Ok(Json(LatestWeather {
            fetched_at: None,
            stale: true,
            warnings: Vec::new(),
        }));
    };

    let warnings: Vec<WeatherWarningOut> = sqlx::query_as(
        "SELECT sea_area_name, category, wave_max_m::float8 AS wave_max_m
         FROM weather_warnings
         WHERE snapshot_id = $1
         ORDER BY sea_area_name, category",
    )
    .bind(snapshot.id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal)?;

    Ok(Json(LatestWeather {
        fetched_at: Some(snapshot.fetched_at),
        stale: snapshot.stale,
        warnings,
    }))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct SeaAreaOut {
    pub code: String,
    pub name: String,
}

pub async fn list_sea_areas(
    State(state): State<AppState>,
    _user: SessionUser,
) -> Result<Json<Vec<SeaAreaOut>>, Response> {
    let areas: Vec<SeaAreaOut> = sqlx::query_as(
        "SELECT code, name FROM sea_areas
         UNION
         SELECT DISTINCT w.sea_area_name AS code, w.sea_area_name AS name
         FROM weather_warnings w
         WHERE NOT EXISTS (SELECT 1 FROM sea_areas s WHERE s.name = w.sea_area_name)
         ORDER BY name",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(internal)?;

    Ok(Json(areas))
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

fn infer_media_type(content_type: Option<&str>, file_name: Option<&str>) -> Option<String> {
    if let Some(ct) = content_type {
        let base = ct.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
        if matches!(
            base.as_str(),
            "image/jpeg" | "image/png" | "image/webp" | "application/pdf"
        ) {
            return Some(base);
        }
    }
    let ext = file_name?
        .rsplit('.')
        .next()?
        .trim()
        .to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => Some("image/jpeg".into()),
        "png" => Some("image/png".into()),
        "webp" => Some("image/webp".into()),
        "pdf" => Some("application/pdf".into()),
        _ => None,
    }
}

pub async fn upload_sailing_notice(
    State(state): State<AppState>,
    user: SessionUser,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<Response, Response> {
    let Some(llm) = state.runner.llm() else {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "llm_unconfigured",
            "layanan AI belum dikonfigurasi (LLM_API_KEY kosong)",
        ));
    };
    let Some(store) = state.notice_store.as_ref() else {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "storage_unconfigured",
            "penyimpanan berkas Maklumat belum dikonfigurasi",
        ));
    };

    let mut multipart = multipart.map_err(|_| invalid_input("format multipart tidak valid"))?;
    let mut file_data: Option<(String, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| invalid_input("gagal membaca berkas unggahan"))?
    {
        if field.name() != Some("file") {
            continue;
        }
        let content_type = field.content_type().map(str::to_string);
        let file_name = field.file_name().map(str::to_string);
        let bytes = field
            .bytes()
            .await
            .map_err(|_| invalid_input("berkas terlalu besar atau tidak terbaca"))?;
        let media_type = infer_media_type(content_type.as_deref(), file_name.as_deref())
            .ok_or_else(|| invalid_input("tipe berkas harus PDF, JPEG, PNG, atau WebP"))?;
        file_data = Some((media_type, bytes.to_vec()));
        break;
    }

    let Some((media_type, bytes)) = file_data else {
        return Err(invalid_input("field 'file' wajib diisi"));
    };

    let saved = notice::read_and_save_notice_typed(
        &state.pool,
        store.as_ref(),
        llm,
        user.operator_id,
        &media_type,
        bytes,
    )
    .await
    .map_err(|err| match err {
        UploadNoticeError::InvalidInput(msg) => invalid_input(&msg),
        UploadNoticeError::Upstream(msg) => {
            eprintln!("vision maklumat gagal: {msg}");
            api_error(
                StatusCode::BAD_GATEWAY,
                "vision_failed",
                "gagal membaca Maklumat dengan layanan AI",
            )
        }
        UploadNoticeError::Internal(msg) => internal(msg),
    })?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": saved.id,
            "status": saved.status,
            "parsed": saved.parsed,
        })),
    )
        .into_response())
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
