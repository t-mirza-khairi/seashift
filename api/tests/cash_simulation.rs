use chrono::NaiveDate;
use seashift::cash::ParticipantChoice::{Join, Refund, Voucher};
use seashift::cash::{
    CancellationPolicy, CashError, ParticipantChoice, TripOptionKind, allowed_choices,
    default_choice, refund_amount, voucher_value,
};

fn policy(weather_refund_pct: u32, voucher_value_pct: u32) -> CancellationPolicy {
    CancellationPolicy {
        weather_refund_pct,
        voucher_value_pct,
        cancel_default_choice: ParticipantChoice::Voucher,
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

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn postpone_to(new_date: NaiveDate) -> TripOptionKind {
    TripOptionKind::Postpone { new_date }
}

#[test]
fn postpone_after_return_date_offers_only_voucher_or_refund() {
    let kind = postpone_to(date(2027, 1, 14));
    assert_eq!(
        allowed_choices(kind, Some(date(2027, 1, 12))),
        vec![Voucher, Refund]
    );
}

#[test]
fn postpone_on_return_date_can_still_join() {
    let kind = postpone_to(date(2027, 1, 12));
    assert_eq!(
        allowed_choices(kind, Some(date(2027, 1, 12))),
        vec![Join, Voucher, Refund]
    );
}

#[test]
fn postpone_without_return_date_can_join() {
    let kind = postpone_to(date(2027, 1, 14));
    assert_eq!(allowed_choices(kind, None), vec![Join, Voucher, Refund]);
}

#[test]
fn cancel_never_offers_join() {
    assert_eq!(
        allowed_choices(TripOptionKind::Cancel, None),
        vec![Voucher, Refund]
    );
}

#[test]
fn same_day_options_ignore_return_date() {
    let return_date = Some(date(2027, 1, 12));
    let reroute = TripOptionKind::Reroute {
        extra_cost: 250_000,
    };
    let all = vec![Join, Voucher, Refund];
    assert_eq!(
        allowed_choices(TripOptionKind::SwapVessel, return_date),
        all
    );
    assert_eq!(allowed_choices(reroute, return_date), all);
}

#[test]
fn default_is_join_when_participant_can_join() {
    let kind = postpone_to(date(2027, 1, 14));
    assert_eq!(default_choice(kind, None, &policy(80, 120)), Join);
}

#[test]
fn default_follows_policy_when_participant_cannot_join() {
    let kind = postpone_to(date(2027, 1, 14));
    let return_date = Some(date(2027, 1, 12));
    assert_eq!(default_choice(kind, return_date, &policy(80, 120)), Voucher);
}

#[test]
fn cancel_default_can_be_refund() {
    let refund_policy = CancellationPolicy {
        cancel_default_choice: Refund,
        ..policy(80, 120)
    };
    assert_eq!(
        default_choice(TripOptionKind::Cancel, None, &refund_policy),
        Refund
    );
}
