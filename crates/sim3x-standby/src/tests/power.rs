//! The bus, the battery and the key.

use super::*;
use crate::{BatteryShown, Horizon};

/// Sec. 1: it goes on for four hours when the power of the aircraft is lost.
#[test]
fn it_goes_on_without_the_bus_until_its_battery_is_empty() {
    let mut bench = Bench::on(true);
    bench.wait(1.0);
    let before = bench.view();
    bench.inputs.is_fed = false;
    bench.wait(STEP_S);
    let after = bench.view();
    assert_eq!(after.horizon, before.horizon);
    assert_eq!(after.air, before.air);

    let step_s = 60.0;
    let mut lasted_s = 0.0;
    while bench.is_lit() {
        bench.unit.step(&bench.inputs, step_s);
        lasted_s += step_s;
        assert!(lasted_s <= limits().lasts_s, "{lasted_s} s");
    }
    assert!(lasted_s > limits().lasts_s - 2.0 * step_s, "{lasted_s} s");
}

/// Sec. 1.3.
#[test]
fn it_comes_on_with_the_bus() {
    let mut bench = Bench::on(false);
    bench.wait(10.0);
    assert!(!bench.is_lit());
    bench.inputs.is_fed = true;
    bench.wait(STEP_S);
    assert!(bench.is_lit());
}

/// Sec. 1.1, table 1-1.
#[test]
fn its_key_puts_it_on_at_a_press_and_out_when_it_is_held() {
    let mut bench = Bench::on(false);
    bench.wait(1.0);
    bench.hold(STEP_S);
    assert!(bench.is_lit(), "it is on by its battery");
    bench.hold(limits().off_after_s - 1.0);
    assert!(bench.is_lit(), "it was not held for long enough");
    bench.hold(limits().off_after_s + 1.0);
    assert!(!bench.is_lit());
    bench.wait(5.0);
    assert!(!bench.is_lit());
}

/// The press that puts it on is not the one that puts it out again.
#[test]
fn a_key_that_is_held_on_puts_it_on_once() {
    let mut bench = Bench::on(false);
    bench.wait(1.0);
    bench.inputs.power_is_down = true;
    bench.wait(3.0 * limits().off_after_s);
    assert!(bench.is_lit());

    bench.inputs.power_is_down = false;
    bench.wait(1.0);
    bench.inputs.power_is_down = true;
    bench.wait(3.0 * limits().off_after_s);
    assert!(!bench.is_lit(), "it does not come on by the same press");
}

#[test]
fn put_out_by_its_key_it_stays_out_while_the_bus_lives_and_comes_on_with_it_again() {
    let mut bench = Bench::on(true);
    bench.wait(1.0);
    bench.hold(limits().off_after_s + 1.0);
    bench.wait(30.0);
    assert!(!bench.is_lit());
    bench.inputs.is_fed = false;
    bench.wait(30.0);
    assert!(!bench.is_lit());
    bench.inputs.is_fed = true;
    bench.wait(STEP_S);
    assert!(bench.is_lit());
}

/// Sec. 2.1.7: the charge first, and the time that is left after a minute.
#[test]
fn it_shows_its_battery_while_it_lives_on_it() {
    let mut bench = Bench::on(true);
    bench.wait(1.0);
    assert_eq!(bench.view().battery, None);
    bench.inputs.is_fed = false;
    bench.wait(30.0);
    let battery = bench.view().battery.unwrap();
    assert!(battery.charge > 0.99 && battery.left_s.is_none() && !battery.is_charging);
    bench.wait(31.0);
    let left_s = bench.view().battery.unwrap().left_s.unwrap();
    assert!((left_s - (limits().lasts_s - 61.0)).abs() < 1.0, "{left_s}");
}

/// Sec. 2.1.7.
#[test]
fn its_key_shows_the_battery_on_the_bus() {
    let mut bench = Bench::on(true);
    bench.wait(1.0);
    assert_eq!(bench.view().battery, None);
    bench.inputs.power_is_down = true;
    bench.wait(0.5);
    assert!(bench.view().battery.is_some());
    bench.inputs.power_is_down = false;
    bench.wait(0.5);
    assert_eq!(bench.view().battery, None);
}

#[test]
fn set_up_to_show_its_battery_always_it_says_when_that_is_charged() {
    let setup = Setup {
        battery_shown: BatteryShown::Always,
        ..Setup::default()
    };
    let half = Memory {
        charge: 0.5,
        ..Memory::default()
    };
    let mut bench = Bench::on(true);
    bench.unit = StandbyDisplay::new(setup, half);
    bench.wait(60.0);
    let battery = bench.view().battery.unwrap();
    assert!(battery.is_charging && battery.charge > 0.5);
    bench.unit.step(&bench.inputs, limits().charges_in_s);
    let battery = bench.view().battery.unwrap();
    assert!(!battery.is_charging && battery.charge >= 1.0);
    assert!(bench.unit.memory().charge >= 1.0);
}

#[test]
fn one_that_is_broken_is_dark_and_begins_anew_when_it_is_mended() {
    let mut bench = Bench::on(true);
    bench.wait(1.0);
    assert_eq!(
        bench.view().horizon,
        Horizon::Steady(bench.inputs.attitude.unwrap())
    );
    bench.inputs.is_broken = true;
    bench.wait(1.0);
    assert!(!bench.is_lit());
    bench.inputs.is_broken = false;
    bench.wait(1.0);
    assert_eq!(bench.view().horizon, Horizon::Levelling);
}

/// Whoever goes back in time has the unit as it was, and it goes on as it did.
#[test]
fn a_copy_goes_on_as_the_original_does() {
    let mut bench = Bench::coming_on();
    bench.wait(12.0);
    bench.inputs.is_fed = false;
    bench.wait(3.0);
    let mut copy = bench;
    for bench in [&mut bench, &mut copy] {
        bench.unit.turn(4);
        bench.wait(40.0);
    }
    assert_eq!(bench, copy);
}
