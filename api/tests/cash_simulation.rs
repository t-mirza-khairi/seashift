use chrono::NaiveDate;
use seashift::cash::ParticipantChoice::{Join, Refund, Voucher};
use seashift::cash::{
    CancellationPolicy, CashError, CashScenario, CashSimulation, Participant, ParticipantChoice,
    Scenario, TripOptionKind, VendorCost, allowed_choices, default_choice, refund_amount,
    simulate_cash, simulate_scenario, voucher_value,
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

fn participants() -> Vec<Participant> {
    vec![
        Participant {
            amount_paid: 2_000_000,
            return_date: None,
        },
        Participant {
            amount_paid: 500_000,
            return_date: None,
        },
        Participant {
            amount_paid: 1_000_000,
            return_date: Some(date(2027, 1, 12)),
        },
    ]
}

fn vendor_costs() -> Vec<VendorCost> {
    vec![
        VendorCost {
            amount: 300_000,
            refundable: true,
        },
        VendorCost {
            amount: 200_000,
            refundable: false,
        },
    ]
}

fn all_refund(kind: TripOptionKind) -> Result<CashScenario, CashError> {
    simulate_scenario(
        kind,
        &participants(),
        &vendor_costs(),
        &policy(80, 120),
        Scenario::AllRefund,
    )
}

#[test]
fn all_refund_on_cancel() {
    let expected = CashScenario {
        held: 700_000,
        outflow: 2_800_000,
        vendor_recovered: 300_000,
        vendor_forfeited: 200_000,
        voucher_liability: 0,
    };
    assert_eq!(all_refund(TripOptionKind::Cancel), Ok(expected));
}

#[test]
fn all_refund_on_reroute_adds_no_route_cost() {
    let reroute = TripOptionKind::Reroute {
        extra_cost: 250_000,
    };
    assert_eq!(all_refund(reroute).map(|s| s.outflow), Ok(2_800_000));
}

fn scenario(held: i64, outflow: i64, vendor: (i64, i64), voucher_liability: i64) -> CashScenario {
    CashScenario {
        held,
        outflow,
        vendor_recovered: vendor.0,
        vendor_forfeited: vendor.1,
        voucher_liability,
    }
}

fn simulate(kind: TripOptionKind) -> Result<CashSimulation, CashError> {
    simulate_cash(kind, &participants(), &vendor_costs(), &policy(80, 120))
}

#[test]
fn cash_simulation_for_cancel() {
    let expected = CashSimulation {
        all_join: scenario(3_500_000, 0, (300_000, 200_000), 4_200_000),
        all_refund: scenario(700_000, 2_800_000, (300_000, 200_000), 0),
        mixed: scenario(2_100_000, 1_400_000, (300_000, 200_000), 2_100_000),
    };
    assert_eq!(simulate(TripOptionKind::Cancel), Ok(expected));
}

#[test]
fn cash_simulation_for_reroute() {
    let reroute = TripOptionKind::Reroute {
        extra_cost: 250_000,
    };
    let expected = CashSimulation {
        all_join: scenario(3_500_000, 250_000, (0, 0), 0),
        all_refund: scenario(700_000, 2_800_000, (300_000, 200_000), 0),
        mixed: scenario(2_100_000, 1_650_000, (0, 0), 0),
    };
    assert_eq!(simulate(reroute), Ok(expected));
}

#[test]
fn postpone_gives_voucher_only_to_participant_who_cannot_join() {
    let simulation = simulate(postpone_to(date(2027, 1, 14))).unwrap();
    assert_eq!(simulation.all_join.voucher_liability, 1_200_000);
    assert_eq!(simulation.all_join.vendor_forfeited, 200_000);
}

#[test]
fn vendor_costs_all_forfeited() {
    let costs = [
        VendorCost {
            amount: 100_000,
            refundable: false,
        },
        VendorCost {
            amount: 150_000,
            refundable: false,
        },
    ];
    let result = simulate_scenario(
        TripOptionKind::Cancel,
        &participants(),
        &costs,
        &policy(80, 120),
        Scenario::AllRefund,
    )
    .unwrap();
    assert_eq!(
        (result.vendor_recovered, result.vendor_forfeited),
        (0, 250_000)
    );
}

#[test]
fn no_participants_only_vendor_costs_remain() {
    let simulation = simulate_cash(
        TripOptionKind::Cancel,
        &[],
        &vendor_costs(),
        &policy(80, 120),
    )
    .unwrap();
    assert_eq!(simulation.all_join, scenario(0, 0, (300_000, 200_000), 0));
}

#[test]
fn held_plus_refund_equals_total_paid() {
    let kinds = [
        TripOptionKind::Cancel,
        TripOptionKind::SwapVessel,
        postpone_to(date(2027, 1, 14)),
    ];
    for kind in kinds {
        let s = simulate(kind).unwrap();
        for result in [s.all_join, s.all_refund, s.mixed] {
            assert_eq!(result.held + result.outflow, 3_500_000);
        }
    }
}

#[test]
fn negative_vendor_cost_is_rejected() {
    let costs = [VendorCost {
        amount: -1,
        refundable: true,
    }];
    let result = simulate_cash(
        TripOptionKind::Cancel,
        &participants(),
        &costs,
        &policy(80, 120),
    );
    assert_eq!(result, Err(CashError::NegativeAmount));
}

#[test]
fn negative_route_cost_is_rejected() {
    let reroute = TripOptionKind::Reroute { extra_cost: -1 };
    assert_eq!(simulate(reroute), Err(CashError::NegativeAmount));
}
