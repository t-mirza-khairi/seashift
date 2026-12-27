use chrono::{TimeDelta, TimeZone, Utc};
use seashift::clock::{Clock, FakeClock};

#[test]
fn fake_clock_moves_only_when_advanced() {
    let start = Utc.with_ymd_and_hms(2027, 1, 10, 0, 0, 0).unwrap();
    let clock = FakeClock::new(start);
    let shared = clock.clone();
    assert_eq!(clock.now(), start);

    clock.advance(TimeDelta::hours(12));

    assert_eq!(shared.now(), start + TimeDelta::hours(12));
}

