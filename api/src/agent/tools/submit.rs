use std::collections::HashSet;

use serde_json::{Value, json};
use sqlx::types::Uuid;

use crate::{
    agent::ToolOutput,
    cases::lifecycle::{self, TransitionError},
};

use super::{
    AgentTools,
    cash::{self, ParsedOption},
    db_err, req_uuid, tool_def,
};

pub const MAX_SUMMARY_CHARS: usize = 500;

#[derive(Debug)]
pub(super) struct DraftOption {
    pub trip_id: Uuid,
    pub option: ParsedOption,
    pub summary: String,
}

#[derive(Debug)]
pub struct Args {
    pub(super) options: Vec<DraftOption>,
}

pub(super) fn schema() -> Value {
    let mut item_props = cash::option_properties();
    item_props.insert("trip_id".into(), json!({"type": "string"}));
    item_props.insert(
        "summary".into(),
        json!({
            "type": "string",
            "maxLength": MAX_SUMMARY_CHARS,
            "description": "Alasan operasional singkat 1-2 kalimat dalam Bahasa Indonesia untuk Owner (contoh: 'KM Weh Jaya kosong pada 30 Des dan muat 12 orang. Batas gelombangnya 3 m.' atau alasan bila opsi lain tidak tersedia). Pakai 'tidak terdampak menurut data', bukan 'aman'. Dilarang memuat nominal Simulasi Kas atau istilah kode seperti all_join, held, vendor_lost, Postpone."
        }),
    );

    tool_def(
        "submit_for_approval",
        "Simpan draf Opsi Trip agar siap diajukan ke Owner. Tulis summary sebagai alasan operasional singkat untuk Owner tanpa nominal atau nama field Simulasi Kas.",
        json!({
            "type": "object",
            "required": ["options"],
            "properties": {
                "options": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "required": ["trip_id", "kind", "summary"],
                        "properties": Value::Object(item_props)
                    }
                }
            }
        }),
    )
}

pub(super) fn parse(args: &Value) -> Result<Args, String> {
    let items = args
        .get("options")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or("options wajib array tidak kosong")?;

    let mut options = Vec::with_capacity(items.len());
    for item in items {
        let trip_id = req_uuid(item, "trip_id")?;
        let option = cash::parse_option(item)?;
        let summary = item
            .get("summary")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or("summary wajib diisi")?;
        if summary.chars().count() > MAX_SUMMARY_CHARS {
            return Err(format!("summary maksimal {MAX_SUMMARY_CHARS} karakter"));
        }
        options.push(DraftOption {
            trip_id,
            option,
            summary: summary.to_string(),
        });
    }

    Ok(Args { options })
}

async fn prepare_draft_options(
    tools: &AgentTools,
    operator_id: Uuid,
    case_id: Uuid,
    options: Vec<DraftOption>,
) -> Result<Vec<(DraftOption, Value)>, String> {
    let active_trips: HashSet<Uuid> = sqlx::query_scalar(
        "SELECT trip_id FROM case_trips WHERE operator_id = $1 AND case_id = $2 AND active",
    )
    .bind(operator_id)
    .bind(case_id)
    .fetch_all(&tools.pool)
    .await
    .map_err(|e| db_err("muat Trip aktif kasus", e))?
    .into_iter()
    .collect();

    let mut prepared = Vec::with_capacity(options.len());
    let mut covered = HashSet::new();
    for item in options {
        let (sim, _) =
            cash::compute_option_cash(tools, operator_id, case_id, item.trip_id, &item.option)
                .await?;
        covered.insert(item.trip_id);
        prepared.push((item, cash::simulation_json(&sim)));
    }
    if covered != active_trips {
        return Err("setiap Trip aktif di Kasus wajib memiliki minimal satu Opsi Trip".into());
    }
    Ok(prepared)
}

fn draft_transition_err(err: TransitionError) -> String {
    match err {
        TransitionError::NotFound => "Kasus tidak ditemukan".into(),
        TransitionError::WrongStatus(status) => {
            format!("Kasus berstatus {status}, tidak bisa menyimpan draf")
        }
        TransitionError::MissingOptions => "setiap Trip di Kasus wajib punya Opsi Trip".into(),
        TransitionError::Db(e) => db_err("perbarui status Kasus", e),
    }
}

pub(super) async fn execute(
    tools: &AgentTools,
    operator_id: Uuid,
    case_id: Uuid,
    args: Args,
) -> Result<ToolOutput, String> {
    let prepared = prepare_draft_options(tools, operator_id, case_id, args.options).await?;

    let mut tx = tools
        .pool
        .begin()
        .await
        .map_err(|e| db_err("mulai transaksi", e))?;
    lifecycle::lock_for_draft(&mut tx, operator_id, case_id)
        .await
        .map_err(draft_transition_err)?;

    sqlx::query(
        "UPDATE case_trips SET decision_option_id = NULL, decided_by = NULL,
        decided_at = NULL WHERE operator_id = $1 AND case_id = $2",
    )
    .bind(operator_id)
    .bind(case_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| db_err("reset keputusan draf", e))?;

    sqlx::query("DELETE FROM trip_options WHERE operator_id = $1 AND case_id = $2")
        .bind(operator_id)
        .bind(case_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err("hapus opsi lama", e))?;

    let mut option_ids = Vec::with_capacity(prepared.len());
    for (draft, sim_json) in prepared {
        let (new_departure_at, new_vessel_id, new_route_id) = draft.option.target_fields();
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO trip_options (operator_id, case_id, trip_id, kind, new_departure_at, new_vessel_id,
             new_route_id, cash_simulation, summary) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id"
        )
        .bind(operator_id)
        .bind(case_id)
        .bind(draft.trip_id)
        .bind(draft.option.kind())
        .bind(new_departure_at)
        .bind(new_vessel_id)
        .bind(new_route_id)
        .bind(sim_json)
        .bind(draft.summary)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db_err("simpan Opsi Trip", e))?;

        option_ids.push(id);
    }

    lifecycle::mark_draft(&mut tx, operator_id, case_id)
        .await
        .map_err(draft_transition_err)?;

    tx.commit()
        .await
        .map_err(|e| db_err("commit draf Kasus", e))?;

    Ok(ToolOutput {
        result_summary: format!("{} Opsi Trip tersimpan (status: draft)", option_ids.len()),
        args_summary: format!("{} Opsi Trip", option_ids.len()),
        output: json!({"case_status": "draft", "option_ids": option_ids}),
    })
}
