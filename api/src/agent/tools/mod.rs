mod affected;
mod cash;
mod routes;
mod schedule;
mod submit;

use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};

use crate::{
    affected::{SailingNotice, Trip},
    agent::{ToolExecutor, ToolOutput},
    notice,
    trip_data::{self, TripDataError},
    weather::Warning,
};

pub struct AgentTools {
    pub(super) pool: PgPool,
    pub(super) now: DateTime<Utc>,
    simulated_warnings: Vec<Warning>,
}

#[derive(Debug)]
pub enum ParsedCall {
    FindAffectedTrips(affected::Args),
    FindWeatherWindow(schedule::WeatherWindowArgs),
    CheckSpareVessels(schedule::SpareVesselsArgs),
    ListAlternativeRoutes(routes::Args),
    SimulateCash(cash::Args),
    SubmitForApproval(submit::Args),
    ReadNotice(notice::ReadNoticeArgs),
}

impl ParsedCall {
    pub fn name(&self) -> &'static str {
        match self {
            Self::FindAffectedTrips(_) => "find_affected_trips",
            Self::FindWeatherWindow(_) => "find_weather_window",
            Self::CheckSpareVessels(_) => "check_spare_vessels",
            Self::ListAlternativeRoutes(_) => "list_alternative_routes",
            Self::SimulateCash(_) => "simulate_cash",
            Self::SubmitForApproval(_) => "submit_for_approval",
            Self::ReadNotice(_) => "read_notice",
        }
    }
}

pub fn definitions() -> Vec<Value> {
    vec![
        affected::schema(),
        schedule::weather_window_schema(),
        schedule::spare_vessels_schema(),
        routes::schema(),
        cash::schema(),
        submit::schema(),
        notice::read_notice_schema(),
    ]
}

pub fn parse_call(name: &str, args: &Value) -> Result<ParsedCall, String> {
    if !args.is_object() {
        return Err("argumen tool harus objek JSON".into());
    }
    match name {
        "find_affected_trips" => affected::parse(args).map(ParsedCall::FindAffectedTrips),
        "find_weather_window" => {
            schedule::parse_weather_window(args).map(ParsedCall::FindWeatherWindow)
        }
        "check_spare_vessels" => {
            schedule::parse_spare_vessels(args).map(ParsedCall::CheckSpareVessels)
        }
        "list_alternative_routes" => routes::parse(args).map(ParsedCall::ListAlternativeRoutes),
        "simulate_cash" => cash::parse(args).map(ParsedCall::SimulateCash),
        "submit_for_approval" => submit::parse(args).map(ParsedCall::SubmitForApproval),
        "read_notice" => notice::parse_read_notice(args).map(ParsedCall::ReadNotice),
        other => Err(format!("tool tidak dikenal: {other}")),
    }
}

impl AgentTools {
    pub fn new(pool: PgPool, now: DateTime<Utc>) -> Self {
        Self {
            pool,
            now,
            simulated_warnings: Vec::new(),
        }
    }

    pub fn with_warnings(
        pool: PgPool,
        now: DateTime<Utc>,
        simulated_warnings: Vec<Warning>,
    ) -> Self {
        Self {
            pool,
            now,
            simulated_warnings,
        }
    }

    pub async fn execute(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        name: &str,
        args: &Value,
    ) -> Result<ToolOutput, String> {
        let parsed = parse_call(name, args)?;
        ToolExecutor::execute(self, operator_id, case_id, parsed).await
    }

    pub(super) async fn load_trigger_inputs(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
    ) -> Result<(Vec<Warning>, Vec<SailingNotice>), String> {
        let mut conn = self.pool.acquire().await.map_err(|e| db_err("muat pemicu kasus", e))?;
        let trigger = trip_data::load_trigger_inputs(&mut conn, operator_id, case_id)
            .await
            .map_err(|e| trip_data_err("Kasus tidak ditemukan", "muat pemicu kasus", e))?;
        let warnings = trigger
            .warnings
            .unwrap_or_else(|| self.simulated_warnings.clone());
        Ok((warnings, trigger.notices))
    }

    pub(super) async fn load_active_trip(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        trip_id: Uuid,
    ) -> Result<Trip, String> {
        trip_data::load_active_trip(&self.pool, operator_id, case_id, trip_id)
            .await
            .map_err(|e| {
                trip_data_err(
                    "Trip tidak ditemukan dalam kasus aktif ini",
                    "muat Trip kasus",
                    e,
                )
            })
    }

    pub(super) async fn count_trip_participants(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        trip_id: Uuid,
    ) -> Result<i32, String> {
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM case_participants
             WHERE operator_id = $1 AND case_id = $2 AND trip_id = $3",
        )
        .bind(operator_id)
        .bind(case_id)
        .bind(trip_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| db_err("hitung Peserta Trip", e))?;
        i32::try_from(count.max(1)).map_err(|_| "jumlah Peserta melebihi batas".into())
    }
}

impl ToolExecutor for AgentTools {
    async fn execute(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        call: ParsedCall,
    ) -> Result<ToolOutput, String> {
        match call {
            ParsedCall::FindAffectedTrips(args) => {
                affected::execute(self, operator_id, case_id, args).await
            }
            ParsedCall::FindWeatherWindow(args) => {
                schedule::find_weather_window(self, operator_id, case_id, args).await
            }
            ParsedCall::CheckSpareVessels(args) => {
                schedule::check_spare_vessels(self, operator_id, args).await
            }
            ParsedCall::ListAlternativeRoutes(args) => {
                routes::execute(self, operator_id, case_id, args).await
            }
            ParsedCall::SimulateCash(args) => cash::execute(self, operator_id, case_id, args).await,
            ParsedCall::SubmitForApproval(args) => {
                submit::execute(self, operator_id, case_id, args).await
            }
            ParsedCall::ReadNotice(args) => {
                notice::read_notice_parsed(&self.pool, operator_id, args).await
            }
        }
    }
}

pub(crate) fn tool_def(name: &str, description: &str, parameters: Value) -> Value {
    json!({
        "type": "function",
        "function": {"name": name, "description": description, "parameters": parameters},
    })
}

pub(crate) fn req_uuid(obj: &Value, key: &str) -> Result<Uuid, String> {
    let raw = obj
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{key} wajib diisi"))?;
    Uuid::parse_str(raw).map_err(|_| format!("{key} bukan UUID valid"))
}

pub(super) fn req_i64(obj: &Value, key: &str, min: i64, max: i64) -> Result<i64, String> {
    let n = obj
        .get(key)
        .and_then(Value::as_i64)
        .ok_or_else(|| format!("{key} harus integer"))?;
    if (min..=max).contains(&n) {
        Ok(n)
    } else {
        Err(format!("{key} harus di rentang {min}..={max}"))
    }
}

pub(super) fn db_err(context: &str, err: sqlx::Error) -> String {
    format!("gagal {context}: {err}")
}

pub(super) fn trip_data_err(not_found: &str, context: &str, err: TripDataError) -> String {
    match err {
        TripDataError::NotFound => not_found.into(),
        TripDataError::IncompleteRoute { .. } => "Destinasi Rute Trip tidak lengkap".into(),
        TripDataError::InvalidTriggerData(msg) => msg,
        TripDataError::Db(e) => db_err(context, e),
    }
}
