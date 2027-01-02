use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{Map, Value, json};
use sqlx::types::Uuid;

use crate::{
    affected::{self, Trip},
    agent::ToolOutput,
    cash::{
        self, CancellationPolicy, CashScenario, CashSimulation, Participant, ParticipantChoice,
        TripOptionKind, VendorCost,
    },
    reschedule::{self, wib_date},
};

use super::{AgentTools, db_err, req_uuid, routes, schedule, tool_def};

#[derive(Debug)]
pub(super) enum ParsedOption {
    Postpone(DateTime<Utc>),
    SwapVessel(Uuid),
    Reroute(Uuid),
    Cancel,
}

impl ParsedOption {
    pub(super) fn kind(&self) -> &'static str {
        match self {
            Self::Postpone(_) => "postpone",
            Self::SwapVessel(_) => "swap_vessel",
            Self::Reroute(_) => "reroute",
            Self::Cancel => "cancel",
        }
    }

    pub(super) fn target_fields(&self) -> (Option<DateTime<Utc>>, Option<Uuid>, Option<Uuid>) {
        match *self {
            Self::Postpone(dt) => (Some(dt), None, None),
            Self::SwapVessel(vid) => (None, Some(vid), None),
            Self::Reroute(rid) => (None, None, Some(rid)),
            Self::Cancel => (None, None, None),
        }
    }
}

#[derive(Debug)]
pub struct Args {
    pub trip_id: Uuid,
    pub(super) option: ParsedOption,
}

pub(super) fn option_properties() -> Map<String, Value> {
    let Value::Object(map) = json!({
        "kind": {"type": "string", "enum": ["postpone", "swap_vessel", "reroute", "cancel"]},
        "new_departure_at": {"type": "string"},
        "new_vessel_id": {"type": "string"},
        "new_route_id": {"type": "string"}
    }) else {
        unreachable!()
    };
    map
}

pub(super) fn schema() -> Value {
    tool_def(
        "simulate_cash",
        "Hitung Simulasi Kas Tiga skenario untuk satu Opsi Trip.",
        json!({
            "type": "object",
            "required": ["trip_id", "option"],
            "properties": {
                "trip_id": {"type": "string"},
                "option": {
                    "type": "object",
                    "required": ["kind"],
                    "properties": Value::Object(option_properties())
                }
            }
        }),
    )
}

pub(super) fn parse_option(obj: &Value) -> Result<ParsedOption, String> {
    match obj.get("kind").and_then(Value::as_str) {
        Some("postpone") => {
            let raw = obj
                .get("new_departure_at")
                .and_then(Value::as_str)
                .ok_or("new_departure_at wajib")?;
            let dt =
                DateTime::parse_from_rfc3339(raw).map_err(|_| "new_departure_at bukan ISO 8601")?;
            Ok(ParsedOption::Postpone(dt.with_timezone(&Utc)))
        }
        Some("swap_vessel") => Ok(ParsedOption::SwapVessel(req_uuid(obj, "new_vessel_id")?)),
        Some("reroute") => Ok(ParsedOption::Reroute(req_uuid(obj, "new_route_id")?)),
        Some("cancel") => Ok(ParsedOption::Cancel),
        _ => Err("kind harus postpone, swap_vessel, reroute, atau cancel".into()),
    }
}

pub(super) fn parse(args: &Value) -> Result<Args, String> {
    let trip_id = req_uuid(args, "trip_id")?;
    let opt_val = args
        .get("option")
        .filter(|v| v.is_object())
        .ok_or("option wajib objek")?;
    let option = parse_option(opt_val)?;
    Ok(Args { trip_id, option })
}

fn scenario_json(s: &CashScenario) -> Value {
    json!({"held": s.held, "out": s.outflow, "vendor_lost": s.vendor_forfeited})
}

pub(super) fn simulation_json(sim: &CashSimulation) -> Value {
    json!({
        "all_join": scenario_json(&sim.all_join),
        "all_refund": scenario_json(&sim.all_refund),
        "mixed": scenario_json(&sim.mixed)
    })
}

fn choice_str(choice: ParticipantChoice) -> &'static str {
    match choice {
        ParticipantChoice::Join => "join",
        ParticipantChoice::Voucher => "voucher",
        ParticipantChoice::Refund => "refund",
    }
}

async fn resolve_option_kind(
    tools: &AgentTools,
    operator_id: Uuid,
    case_id: Uuid,
    trip_id: Uuid,
    opt: &ParsedOption,
) -> Result<TripOptionKind, String> {
    let in_case: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM case_trips WHERE operator_id = $1 AND case_id = $2 AND trip_id = $3 AND active)",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(trip_id)
    .fetch_one(&tools.pool)
    .await
    .map_err(|e| db_err("cek Trip di kasus", e))?;

    if !in_case {
        return Err("Trip tidak ditemukan dalam kasus aktif ini".into());
    }

    match *opt {
        ParsedOption::Postpone(new_departure_at) => {
            if new_departure_at < tools.now {
                return Err("waktu keberangkatan tunda sudah lewat".into());
            }
            let target_date = wib_date(new_departure_at);
            let trip = tools.load_active_trip(operator_id, case_id, trip_id).await?;
            let (warnings, notices) = tools.load_trigger_inputs(operator_id, case_id).await?;

            let has_window = reschedule::find_weather_windows(
                &trip,
                &warnings,
                &notices,
                reschedule::MAX_SEARCH_DAYS,
                tools.now,
            )
            .map_err(|e| format!("gagal cek weather window: {e:?}"))?
            .into_iter()
            .any(|w| w.date == target_date);
            if !has_window {
                return Err("tanggal tunda tidak ada di weather window yang tersedia".into());
            }

            let postponed = Trip {
                departure_at: new_departure_at,
                ..trip
            };
            if affected::is_trip_affected(&postponed, &warnings, &notices) {
                return Err("waktu keberangkatan tunda masih terdampak Pemicu".into());
            }

            let min_capacity = tools.count_trip_participants(operator_id, case_id, trip_id).await?;
            if !schedule::trip_vessel_is_free(tools, operator_id, &postponed, &warnings, min_capacity)
                .await?
            {
                return Err("Kapal Trip tidak kosong pada tanggal tunda".into());
            }

            Ok(TripOptionKind::Postpone {
                new_date: target_date,
            })
        }

        ParsedOption::SwapVessel(vid) => {
            let trip = tools.load_active_trip(operator_id, case_id, trip_id).await?;
            let (warnings, notices) = tools.load_trigger_inputs(operator_id, case_id).await?;

            let min_wave_m = schedule::required_wave_m(&trip, &warnings);
            let min_capacity = tools.count_trip_participants(operator_id, case_id, trip_id).await?;
            let spare = schedule::find_spare_vessels_for_operator(
                tools,
                operator_id,
                wib_date(trip.departure_at),
                min_wave_m,
                min_capacity,
            )
            .await?;
            let chosen = spare
                .into_iter()
                .find(|v| v.vessel_id == vid)
                .ok_or("Kapal pengganti tidak tersedia atau tidak memenuhi syarat")?;

            let vessel_type: String = sqlx::query_scalar(
                "SELECT vessel_type FROM vessels WHERE operator_id = $1 AND id = $2",
            )
            .bind(operator_id)
            .bind(vid)
            .fetch_one(&tools.pool)
            .await
            .map_err(|e| db_err("muat jenis Kapal pengganti", e))?;

            let swapped = Trip {
                vessel_id: vid,
                vessel_type,
                vessel_max_wave_m: chosen.max_wave_m,
                ..trip
            };
            if affected::is_trip_affected(&swapped, &warnings, &notices) {
                return Err("Kapal pengganti tetap terdampak Pemicu".into());
            }

            Ok(TripOptionKind::SwapVessel)
        }

        ParsedOption::Reroute(rid) => {
            let route = routes::find_alternative_routes(tools, operator_id, case_id, trip_id)
                .await?
                .into_iter()
                .find(|r| r.id == rid)
                .ok_or("Rute pengganti tidak tersedia atau ikut terdampak")?;

            Ok(TripOptionKind::Reroute {
                extra_cost: route.extra_cost,
            })
        }

        ParsedOption::Cancel => Ok(TripOptionKind::Cancel),
    }
}

pub(super) async fn compute_option_cash(
    tools: &AgentTools,
    operator_id: Uuid,
    case_id: Uuid,
    trip_id: Uuid,
    opt: &ParsedOption,
) -> Result<(CashSimulation, Vec<Value>), String> {
    let kind = resolve_option_kind(tools, operator_id, case_id, trip_id, opt).await?;

    let (refund_pct, voucher_pct, cancel_default): (i32, i32, String) = sqlx::query_as(
        "SELECT weather_refund_pct, voucher_value_pct, cancel_default_choice
         FROM cancellation_policies WHERE operator_id = $1",
    )
    .bind(operator_id)
    .fetch_optional(&tools.pool)
    .await
    .map_err(|e| db_err("muat Kebijakan Pembatalan", e))?
    .ok_or("Kebijakan Pembatalan Operator tidak ditemukan")?;

    let policy = CancellationPolicy {
        weather_refund_pct: u32::try_from(refund_pct)
            .map_err(|_| "weather_refund_pct negatif")?,
        voucher_value_pct: u32::try_from(voucher_pct)
            .map_err(|_| "voucher_value_pct negatif")?,
        cancel_default_choice: match cancel_default.as_str() {
            "voucher" => ParticipantChoice::Voucher,
            "refund" => ParticipantChoice::Refund,
            _ => return Err("cancel_default_choice tidak valid".into()),
        },
    };

    let p_rows: Vec<(Uuid, i64, Option<NaiveDate>)> = sqlx::query_as(
        "SELECT participant_id, amount_paid, return_date FROM case_participants
         WHERE operator_id = $1 AND case_id = $2 AND trip_id = $3 ORDER BY name, participant_id",
    )
    .bind(operator_id)
    .bind(case_id)
    .bind(trip_id)
    .fetch_all(&tools.pool)
    .await
    .map_err(|e| db_err("muat Peserta", e))?;

    let v_rows: Vec<(i64, bool)> = sqlx::query_as(
        "SELECT amount, refundable FROM vendor_costs WHERE operator_id = $1 AND trip_id = $2",
    )
    .bind(operator_id)
    .bind(trip_id)
    .fetch_all(&tools.pool)
    .await
    .map_err(|e| db_err("muat Biaya Vendor", e))?;

    let participants: Vec<Participant> = p_rows
        .iter()
        .map(|&(_, amount_paid, return_date)| Participant {
            amount_paid,
            return_date,
        })
        .collect();

    let vendor_costs: Vec<VendorCost> = v_rows
        .into_iter()
        .map(|(amount, refundable)| VendorCost { amount, refundable })
        .collect();

    let sim = cash::simulate_cash(kind, &participants, &vendor_costs, &policy)
        .map_err(|e| format!("gagal hitung Simulasi Kas: {e:?}"))?;

    let mut per_participant = Vec::with_capacity(p_rows.len());
    for (id, amount_paid, return_date) in p_rows {
        let choices: Vec<&str> = cash::allowed_choices(kind, return_date)
            .into_iter()
            .map(choice_str)
            .collect();

        let refund = cash::refund_amount(amount_paid, &policy)
            .map_err(|e| format!("gagal hitung refund: {e:?}"))?;

        let voucher = cash::voucher_value(amount_paid, &policy)
            .map_err(|e| format!("gagal hitung voucher: {e:?}"))?;
        per_participant.push(json!({
            "participant_id": id,
            "allowed_choices": choices,
            "refund_amount": refund,
            "voucher_amount": voucher
        }));
    }
    Ok((sim, per_participant))
}

pub(super) async fn execute(
    tools: &AgentTools,
    operator_id: Uuid,
    case_id: Uuid,
    args: Args,
) -> Result<ToolOutput, String> {
    let (sim, per_participant) =
        compute_option_cash(tools, operator_id, case_id, args.trip_id, &args.option).await?;

    let mut output = simulation_json(&sim);
    output["per_participant"] = json!(per_participant);
    Ok(ToolOutput {
        output,
        args_summary: format!("Trip {}, opsi {}", args.trip_id, args.option.kind()),
        result_summary: format!(
            "campuran: tertahan Rp{}, keluar Rp{}, vendor hangus Rp{}",
            sim.mixed.held, sim.mixed.outflow, sim.mixed.vendor_forfeited
        ),
    })
}
