use seashift::cash::{CancellationPolicy, CashError, refund_amount, voucher_value};

fn policy(weather_refund_pct: u32, voucher_value_pct: u32) -> CancellationPolicy {
    CancellationPolicy {
        weather_refund_pct,
        voucher_value_pct,
    }
}

#[test]
fn refund_dp_is_based_on_amount_paid() {
    assert_eq!(refund_amount(500_000, &policy(80, 120)), Ok(400_000));
}

#[test]
fn voucher_above_100_percent() {
    assert_eq!(voucher_value(1_000_000, &policy(80, 150)), Ok(1_500_000));
}

#[test]
fn rounds_down_to_whole_rupiah() {
    let p = policy(80, 110);
    assert_eq!(refund_amount(333_333, &p), Ok(266_666));
    assert_eq!(voucher_value(333_333, &p), Ok(366_666));
}

#[test]
fn zero_amount_paid_gives_zero() {
    let p = policy(80, 120);
    assert_eq!(refund_amount(0, &p), Ok(0));
    assert_eq!(voucher_value(0, &p), Ok(0));
}

#[test]
fn negative_amount_is_rejected() {
    assert_eq!(
        refund_amount(-1, &policy(80, 120)),
        Err(CashError::NegativeAmount)
    );
}

#[test]
fn overflow_is_an_error_not_a_panic() {
    assert_eq!(
        voucher_value(i64::MAX, &policy(80, 110)),
        Err(CashError::Overflow)
    );
}
