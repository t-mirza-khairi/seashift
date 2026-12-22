pub struct CancellationPolicy {
    pub weather_refund_pct: u32,
    pub voucher_value_pct: u32,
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
