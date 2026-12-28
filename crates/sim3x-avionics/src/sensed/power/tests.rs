use super::*;

const DT_S: f64 = 0.04;

/// What `power` makes of `volts` over so many `frames`: the last word.
fn after(power: &mut Power, volts: f64, frames: u32) -> Supply {
    let mut supply = Supply::Works;
    for _ in 0..frames {
        supply = power.follow(Some(volts), DT_S);
    }
    supply
}

#[test]
fn a_starter_does_not_take_the_power_away() {
    let mut power = Power::default();
    for volts in [24.4, 14.0, 10.0, 12.2, 28.0] {
        assert_eq!(after(&mut power, volts, 100), Supply::Works, "{volts}");
    }
}

#[test]
fn a_gap_is_lived_through_and_a_failure_is_not() {
    let mut power = Power::On;
    assert_eq!(after(&mut power, 0.0, 1), Supply::Dips, "at once");
    assert_eq!(after(&mut power, 0.0, 11), Supply::Dips);
    assert_eq!(after(&mut power, 28.0, 1), Supply::Works);
    // Each gap is counted by itself.
    assert_eq!(after(&mut power, 0.0, 12), Supply::Dips);
    assert_eq!(after(&mut power, 0.0, 2), Supply::Fails);
    assert!(!power.is_on());
    assert_eq!(after(&mut power, 0.0, 1_000), Supply::Fails);
    assert_eq!(after(&mut power, 24.0, 1), Supply::Returns);
    assert_eq!(after(&mut power, 24.0, 1), Supply::Works);
}

#[test]
fn a_flight_may_begin_without_power() {
    let mut power = Power::default();
    assert!(power.is_on());
    assert_eq!(power.follow(Some(0.0), 0.0), Supply::Fails);
    assert_eq!(power.follow(Some(24.0), DT_S), Supply::Returns);
}

#[test]
fn an_aircraft_that_tells_of_no_voltage_has_power() {
    let mut power = Power::default();
    assert_eq!(power.follow(None, 0.0), Supply::Works);
    assert_eq!(power.follow(None, DT_S), Supply::Works);
}
