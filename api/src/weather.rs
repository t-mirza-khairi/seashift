use axum::{Json, extract::State, response::Response};
use chrono::{DateTime, NaiveDateTime, Utc, TimeDelta};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use sqlx::{PgPool, types::Uuid};

use crate::{AppState, internal, session::SessionUser};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Warning {
    pub sea_area_name: String,
    pub category: String,
    pub wave_max_m: f64,
    pub valid_from: DateTime<Utc>,
    pub valid_until: DateTime<Utc>,
}

pub fn wave_max_m(category: &str) -> Option<f64> {
    match category {
        "sedang" => Some(2.5),
        "tinggi" => Some(4.0),
        "sangat_tinggi" => Some(6.0),
        "ekstrem" => Some(9.0),
        _ => None,
    }
}

fn to_utc(local: &str, time_zone: &str) -> Result<DateTime<Utc>, String> {
    let offset_hours = match time_zone {
        "WIB" => 7,
        "WITA" => 8,
        "WIT" => 9,
        other => return Err(format!("zona waktu tidak dikenal: {other}")),
    };
    let naive = NaiveDateTime::parse_from_str(local, "%Y-%m-%dT%H:%M")
        .map_err(|e| format!("waktu '{local}' tidak terbaca: {e}"))?;
    Ok((naive - TimeDelta::hours(offset_hours)).and_utc())
}

#[derive(Deserialize)]
struct WaveWarningResponse {
    regions: HashMap<String, RegionData>,
}

#[derive(Deserialize)]
struct RegionData {
    valid_from: String,
    valid_until: String,
    time_zone: String,
    warning: HashMap<String, Vec<WarningArea>>,
}

#[derive(Deserialize)]
struct WarningArea {
    id: String,
}

pub fn parse_warnings(raw: &Value) -> Result<Vec<Warning>, String> {
    let parsed = WaveWarningResponse::deserialize(raw)
        .map_err(|e| format!("bentuk response BMKG berubah: {e}"))?;

    let mut warnings = Vec::new();
    for (region, data) in parsed.regions {
        let valid_from = to_utc(&data.valid_from, &data.time_zone)?;
        let valid_until = to_utc(&data.valid_until, &data.time_zone)?;
        if valid_from >= valid_until {
            return Err(format!("{region}: valid_from tidak lebih awal dari valid_until"));
        }

        for (category, areas) in data.warning {
            let wave_max_m = wave_max_m(&category)
                .ok_or_else(|| format!("{region}: kategori tidak dikenal: {category}"))?;

            for area in areas {
                let sea_area_name = area.id.trim().to_string();
                if sea_area_name.is_empty() {
                    return Err(format!("{region}: nama Perairan kosong"));
                }
                warnings.push(Warning {
                    sea_area_name,
                    category: category.clone(),
                    wave_max_m,
                    valid_from,
                    valid_until,
                });
            }
        }
    }
    Ok(warnings)
}

pub trait WeatherSource {
    fn fetch(&self) -> impl Future<Output = Result<Value, String>> + Send;
}

const BMKG_WARNINGS_URL: &str =
    "https://dataweb.bmkg.go.id/maritim/fisp/multi-api/wave-warning.json";

pub struct BmkgSource;

impl WeatherSource for BmkgSource {
    async fn fetch(&self) -> Result<Value, String> {
        let response = reqwest::Client::new()
            .get(BMKG_WARNINGS_URL)
            .header(reqwest::header::USER_AGENT, "seashift/0.1")
            .timeout(std::time::Duration::from_secs(20))
            .send()
            .await
            .map_err(|e| format!("BMKG tidak terjangkau: {e}"))?;

        if !response.status().is_success() {
            return Err(format!("BMKG menjawab {}", response.status()));
        }
        response.json().await.map_err(|e| format!("response BMKG bukan JSON: {e}"))
    }
}

pub struct FixtureSource(pub Result<Value, String>);

impl WeatherSource for FixtureSource {
    async fn fetch(&self) -> Result<Value, String> {
        self.0.clone()
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct Snapshot {
    pub id: Uuid,
    pub fetched_at: DateTime<Utc>,
    pub stale: bool
}

pub async fn latest_snapshot(pool: &PgPool) -> Result<Option<Snapshot>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, fetched_at,
                fetched_at < (SELECT max(fetched_at) FROM weather_snapshots) AS stale
         FROM weather_snapshots
         WHERE ok
         ORDER BY fetched_at DESC
         LIMIT 1",
    )
        .fetch_optional(pool)
        .await
}

pub async fn fetch_and_store(
    pool: &PgPool,
    source: &impl WeatherSource,
) -> Result<Option<Uuid>, sqlx::Error> {
    let (ok, raw, warnings) = match source.fetch().await {
        Err(e) => (false, json!({"error": e}),
        Vec::new()),
        Ok(raw) => match parse_warnings(&raw) {
            Ok(warnings) => (true, raw, warnings),
            Err(e) => (false, json!({"error": e, "response": raw}), Vec::new()),
        },
    };

    let mut tx = pool.begin().await?;
    let snapshot_id: Uuid = sqlx::query_scalar("INSERT INTO weather_snapshots (ok, raw) VALUES ($1, $2) RETURNING id")
        .bind(ok)
        .bind(&raw)
        .fetch_one(&mut *tx)
        .await?;

    for w in &warnings {
        sqlx::query(
            "INSERT INTO weather_warnings (snapshot_id, sea_area_name, category,
                 wave_max_m, valid_from, valid_until)
                 VALUES ($1, $2, $3, $4::numeric, $5, $6)",
        )
            .bind(snapshot_id)
            .bind(&w.sea_area_name)
            .bind(&w.category)
            .bind(w.wave_max_m)
            .bind(w.valid_from)
            .bind(w.valid_until)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;

    Ok(ok.then_some(snapshot_id))
}

pub async fn poll(pool: &PgPool, source: &impl WeatherSource) -> Result<Option<Snapshot>, sqlx::Error> {
    fetch_and_store(pool, source).await?;
    latest_snapshot(pool).await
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
    let Some(snapshot) = latest_snapshot(&state.pool)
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
