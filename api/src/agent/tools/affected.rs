use chrono::TimeDelta;
use serde_json::{Value, json};
use sqlx::types::Uuid;

use crate::{
    affected::{self, Reason},
    agent::ToolOutput,
    trip_data,
};

use super::{AgentTools, req_i64, tool_def, trip_data_err};

#[derive(Debug)]
pub struct Args {
    pub horizon_hours: i64,
}

pub(super) fn schema() -> Value {
    tool_def(
        "find_affected_trips",
        "Cari Trip Terdampak dalam horizon jam, beserta jumlah Pesertanya (participant_count).",
        json!({
            "type": "object",
            "required": ["horizon_hours"],
            "properties": {"horizon_hours": {"type": "integer"}}
        }),
    )
}

pub(super) fn parse(args: &Value) -> Result<Args, String> {
    Ok(Args {
        horizon_hours: req_i64(args, "horizon_hours", 1, 168)?,
    })
}

fn affected_trip_json(a: &affected::AffectedTrip) -> Value {
    let worst_wave = a
        .reasons
        .iter()
        .filter_map(|r| match r {
            Reason::Wave {
                wave_max_m,
                vessel_max_wave_m,
                ..
            } => Some((*wave_max_m, *vessel_max_wave_m)),
            _ => None,
        })
        .max_by(|x, y| x.0.total_cmp(&y.0));

    if let Some((wave_max_m, vessel_max_wave_m)) = worst_wave {
        return json!({
            "trip_id": a.trip_id,
            "departure_at": a.departure_at.to_rfc3339(),
            "vessel_id": a.vessel_id,
            "reason": "wave",
            "wave_max_m": wave_max_m,
            "vessel_max_wave_m": vessel_max_wave_m
        });
    }

    let reason = match a.reasons.first() {
        Some(Reason::NoticeDestination { .. }) => "notice_destination",
        _ => "notice_vessel_type",
    };
    json!({
        "trip_id": a.trip_id,
        "departure_at": a.departure_at.to_rfc3339(),
        "vessel_id": a.vessel_id,
        "reason": reason
    })
}

pub(super) async fn execute(
    tools: &AgentTools,
    operator_id: Uuid,
    case_id: Uuid,
    args: Args,
) -> Result<ToolOutput, String> {
    let (warnings, notices) = tools.load_trigger_inputs(operator_id, case_id).await?;

    let trips = trip_data::load_case_trips(
        &tools.pool,
        operator_id,
        case_id,
        tools.now,
        tools.now + TimeDelta::hours(args.horizon_hours),
    )
    .await
    .map_err(|e| trip_data_err("Kasus tidak ditemukan", "muat Trip Kasus", e))?;

    let mut items: Vec<Value> = Vec::new();
    for a in affected::find_affected_trips(&trips, &warnings, &notices, tools.now) {
        let mut item = affected_trip_json(&a);
        item["participant_count"] =
            json!(tools.count_trip_participants(operator_id, case_id, a.trip_id).await?);
        items.push(item);
    }

    Ok(ToolOutput {
        result_summary: format!("{} Trip Terdampak", items.len()),
        args_summary: format!("horizon {} jam", args.horizon_hours),
        output: json!({"trips": items}),
    })
}
