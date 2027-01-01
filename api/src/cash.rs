use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ParticipantChoice {
    Join,
    Voucher,
    Refund,
}

pub struct CancellationPolicy {
    pub weather_refund_pct: u32,
    pub voucher_value_pct: u32,
    pub cancel_default_choice: ParticipantChoice,
}

#[derive(Debug, PartialEq)]
pub enum CashError {
    NegativeAmount,
    Overflow,
}

fn percent_of(amount: i64, pct: u32) -> Result<i64, CashError> {
    if amount < 0 {
        return Err(CashError::NegativeAmount);
    }
    let scaled = amount
        .checked_mul(i64::from(pct))
        .ok_or(CashError::Overflow)?;
    Ok(scaled / 100)
}

pub fn refund_amount(amount_paid: i64, policy: &CancellationPolicy) -> Result<i64, CashError> {
    percent_of(amount_paid, policy.weather_refund_pct)
}

pub fn voucher_value(amount_paid: i64, policy: &CancellationPolicy) -> Result<i64, CashError> {
    percent_of(amount_paid, policy.voucher_value_pct)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TripOptionKind {
    Postpone { new_date: NaiveDate },
    SwapVessel,
    Reroute { extra_cost: i64 },
    Cancel,
}

fn can_join(kind: TripOptionKind, return_date: Option<NaiveDate>) -> bool {
    match kind {
        TripOptionKind::Cancel => false,
        TripOptionKind::Postpone { new_date } => match return_date {
            Some(return_date) => return_date >= new_date,
            None => true,
        },
        TripOptionKind::SwapVessel | TripOptionKind::Reroute { .. } => true,
    }
}

pub fn allowed_choices(
    kind: TripOptionKind,
    return_date: Option<NaiveDate>,
) -> Vec<ParticipantChoice> {
    if can_join(kind, return_date) {
        vec![
            ParticipantChoice::Join,
            ParticipantChoice::Voucher,
            ParticipantChoice::Refund,
        ]
    } else {
        vec![ParticipantChoice::Voucher, ParticipantChoice::Refund]
    }
}

pub fn default_choice(
    kind: TripOptionKind,
    return_date: Option<NaiveDate>,
    policy: &CancellationPolicy,
) -> ParticipantChoice {
    if can_join(kind, return_date) {
        ParticipantChoice::Join
    } else {
        policy.cancel_default_choice
    }
}

pub struct Participant {
    pub amount_paid: i64,
    pub return_date: Option<NaiveDate>,
}

pub struct VendorCost {
    pub amount: i64,
    pub refundable: bool,
}

#[derive(Debug, PartialEq)]
pub struct CashScenario {
    pub held: i64,
    pub outflow: i64,
    pub vendor_recovered: i64,
    pub vendor_forfeited: i64,
    pub voucher_liability: i64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scenario {
    AllJoin,
    AllRefund,
    Mixed,
}

pub const MIXED_REFUND_PCT: u32 = 50;

fn refund_share_pct(scenario: Scenario) -> u32 {
    match scenario {
        Scenario::AllJoin => 0,
        Scenario::AllRefund => 100,
        Scenario::Mixed => MIXED_REFUND_PCT,
    }
}

pub(crate) fn add(total: i64, amount: i64) -> Result<i64, CashError> {
    total.checked_add(amount).ok_or(CashError::Overflow)
}

fn vendor_totals(vendor_costs: &[VendorCost]) -> Result<(i64, i64), CashError> {
    let mut recovered = 0;
    let mut forfeited = 0;
    for cost in vendor_costs {
        if cost.amount < 0 {
            return Err(CashError::NegativeAmount);
        }
        if cost.refundable {
            recovered = add(recovered, cost.amount)?;
        } else {
            forfeited = add(forfeited, cost.amount)?;
        }
    }
    Ok((recovered, forfeited))
}

fn route_cost(kind: TripOptionKind) -> Result<i64, CashError> {
    match kind {
        TripOptionKind::Reroute { extra_cost } if extra_cost < 0 => Err(CashError::NegativeAmount),
        TripOptionKind::Reroute { extra_cost } => Ok(extra_cost),
        _ => Ok(0),
    }
}

pub fn simulate_scenario(
    kind: TripOptionKind,
    participants: &[Participant],
    vendor_costs: &[VendorCost],
    policy: &CancellationPolicy,
    scenario: Scenario,
) -> Result<CashScenario, CashError> {
    let share = refund_share_pct(scenario);
    let mut total_paid = 0;
    let mut total_refund = 0;
    let mut voucher_liability = 0;
    let mut anyone_joins = false;

    for participant in participants {
        let refund = percent_of(refund_amount(participant.amount_paid, policy)?, share)?;
        total_paid = add(total_paid, participant.amount_paid)?;
        total_refund = add(total_refund, refund)?;
        if share == 100 {
            continue;
        }
        if can_join(kind, participant.return_date) {
            anyone_joins = true;
        } else {
            let voucher = voucher_value(participant.amount_paid, policy)?;
            voucher_liability = add(voucher_liability, percent_of(voucher, 100 - share)?)?;
        }
    }

    let trip_runs = anyone_joins;
    let vendor_applies = !trip_runs || matches!(kind, TripOptionKind::Postpone { .. });
    let (vendor_recovered, vendor_forfeited) = if vendor_applies {
        vendor_totals(vendor_costs)?
    } else {
        (0, 0)
    };
    let extra = route_cost(kind)?;

    Ok(CashScenario {
        held: total_paid - total_refund,
        outflow: add(total_refund, if trip_runs { extra } else { 0 })?,
        vendor_recovered,
        vendor_forfeited,
        voucher_liability,
    })
}

#[derive(Debug, PartialEq)]
pub struct CashSimulation {
    pub all_join: CashScenario,
    pub all_refund: CashScenario,
    pub mixed: CashScenario,
}

pub fn simulate_cash(
    kind: TripOptionKind,
    participants: &[Participant],
    vendor_costs: &[VendorCost],
    policy: &CancellationPolicy,
) -> Result<CashSimulation, CashError> {
    let run = |scenario| simulate_scenario(kind, participants, vendor_costs, policy, scenario);
    Ok(CashSimulation {
        all_join: run(Scenario::AllJoin)?,
        all_refund: run(Scenario::AllRefund)?,
        mixed: run(Scenario::Mixed)?,
    })
}
