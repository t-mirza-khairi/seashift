use chrono::NaiveDate;

#[derive(Debug, Clone, Copy, PartialEq)]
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
