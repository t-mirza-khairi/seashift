use serde_json::{Value, json};
use sqlx::types::Uuid;

use crate::{affected, agent::ToolOutput, trip_data};

use super::{AgentTools, req_uuid, tool_def, trip_data_err};

#[derive(Debug)]
pub struct Args {
    pub trip_id: Uuid,
}

pub(super) struct AlternativeRoute {
    pub id: Uuid,
    pub name: String,
    pub extra_cost: i64,
}

pub(super) fn schema() -> Value {
    tool_def(
        "list_alternative_routes",
        "Daftar Rute alternatif milik Operator yang tidak terdampak.",
        json!({
            "type": "object",
            "required": ["trip_id"],
            "properties": {"trip_id": {"type": "string"}}
        }),
    )
}

pub(super) fn parse(args: &Value) -> Result<Args, String> {
    Ok(Args {
        trip_id: req_uuid(args, "trip_id")?,
    })
}

pub(super) async fn find_alternative_routes(
    tools: &AgentTools,
    operator_id: Uuid,
    case_id: Uuid,
    trip_id: Uuid,
) -> Result<Vec<AlternativeRoute>, String> {
    let candidates =
        trip_data::load_alternative_routes(&tools.pool, operator_id, case_id, trip_id)
            .await
            .map_err(|e| {
                trip_data_err(
                    "Trip tidak ditemukan dalam kasus aktif ini",
                    "muat Rute alternatif",
                    e,
                )
            })?;

    let (warnings, notices) = tools.load_trigger_inputs(operator_id, case_id).await?;

    Ok(candidates
        .into_iter()
        .filter(|c| !affected::is_trip_affected(&c.trip, &warnings, &notices))
        .map(|c| AlternativeRoute {
            id: c.id,
            name: c.name,
            extra_cost: c.extra_cost,
        })
        .collect())
}

pub(super) async fn execute(
    tools: &AgentTools,
    operator_id: Uuid,
    case_id: Uuid,
    args: Args,
) -> Result<ToolOutput, String> {
    let routes = find_alternative_routes(tools, operator_id, case_id, args.trip_id).await?;
    let items: Vec<Value> = routes
        .iter()
        .map(|r| json!({"route_id": r.id, "name": r.name, "extra_cost": r.extra_cost}))
        .collect();

    Ok(ToolOutput {
        args_summary: format!("Trip {}", args.trip_id),
        result_summary: format!("{} Rute alternatif tidak terdampak", items.len()),
        output: json!({"routes": items}),
    })
}
