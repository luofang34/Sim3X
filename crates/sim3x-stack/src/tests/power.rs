//! What becomes of the units and of the display's field of them without power.

use sim3x_avionics::sensed::units::{ComFault, NavFault, TransponderFault};

use super::*;

/// Longer than the unit takes to start.
const STARTED_S: f64 = 5.5;

#[test]
fn a_unit_without_power_is_one_the_display_does_not_hear() {
    let mut bench = Bench::new();
    let before = bench.shown();
    bench.told.feeds.second_radio = DEAD;
    bench.step();
    assert_eq!(bench.suite.sensed.units.com[1], None, "it stores a little");
    bench.wait(1.0);
    let units = &bench.suite.sensed.units;
    assert_eq!(units.com, [None, Some(ComFault::Silent)]);
    assert_eq!(units.nav, [None, Some(NavFault::Silent)]);
    assert_eq!(units.transponder, None, "it has a supply of its own");
    assert_eq!(bench.stack.second_radio().unwrap().view(), None);
    for command in [RadioCommand::Swap(COM2), RadioCommand::Swap(NAV2)] {
        assert_eq!(bench.ask(command), Err(Refusal::UnitSilent));
    }
    assert_eq!(bench.shown(), before, "as it was heard last");
}

#[test]
fn a_unit_starts_when_its_power_is_back_with_what_it_kept() {
    let mut bench = Bench::new();
    assert_eq!(bench.ask(RadioCommand::Active(COM2, 124_700)), Ok(()));
    let before = bench.shown();
    bench.told.feeds = Feeds::all(DEAD);
    bench.wait(1.0);
    bench.told.feeds = Feeds::all(LIVE);
    bench.wait(1.0);
    let radio = bench.stack.second_radio().unwrap();
    assert!(radio.start_picture().is_some() && !radio.is_working());
    let units = &bench.suite.sensed.units;
    assert_eq!(units.com[1], Some(ComFault::Silent), "not yet");
    assert_eq!(units.transponder, None, "it is on with its supply");
    bench.wait(STARTED_S);
    assert_eq!(bench.suite.sensed.units.com[1], None);
    assert_eq!(bench.shown(), before);
}

/// The display cannot cross out what it does not know of, so nothing stands there until the radio
/// has started and spoken.
#[test]
fn a_second_radio_is_unknown_to_the_display_until_it_speaks() {
    let mut bench = Bench::new();
    bench.go_dark(1.0);
    bench.wait(1.0);
    let units = |bench: &Bench| {
        let units = &bench.suite.sensed.units;
        (units.com, units.nav)
    };
    assert_eq!(units(&bench).0, [None, Some(ComFault::Unheard)]);
    assert_eq!(units(&bench).1[1], Some(NavFault::Unheard));
    assert_eq!(bench.suite.sensed.nav[1], None);
    assert!(bench.suite.sensed.faults.is_empty(), "nor is it told of");
    let command = RadioCommand::Swap(COM2);
    assert_eq!(bench.ask(command), Err(Refusal::UnitSilent));
    bench.wait(STARTED_S);
    assert_eq!(units(&bench), ([None; 2], [None; 2]));
    // Once the display knows of it, its silence is told.
    bench.told.feeds.second_radio = DEAD;
    bench.wait(1.0);
    assert_eq!(units(&bench).0[1], Some(ComFault::Silent));
    // And one that fails before the display comes on is unknown to it again.
    bench.go_dark(1.0);
    bench.told.feeds.second_radio = DEAD;
    bench.wait(STARTED_S + 1.0);
    assert_eq!(units(&bench).0[1], Some(ComFault::Unheard));
    assert_eq!(units(&bench).0[0], None);
}

/// A radio behind a line that is broken has spoken to nobody.
#[test]
fn a_second_radio_whose_line_is_broken_stays_unknown() {
    let mut bench = Bench::new();
    bench.go_dark(1.0);
    bench.failures.fail(Failure::RadioLine(2));
    bench.wait(STARTED_S + 1.0);
    assert!(bench.stack.second_radio().unwrap().is_working());
    let sensed = &bench.suite.sensed;
    assert_eq!(sensed.units.com[1], Some(ComFault::Unheard));
    assert!(sensed.faults.is_empty(), "{:?}", sensed.faults);
    bench.failures.repair_all();
    bench.step();
    assert_eq!(bench.suite.sensed.units.com[1], None);
}

#[test]
fn a_transponder_without_power_takes_what_it_receives_away_too() {
    for by_failure in [false, true] {
        let mut bench = Bench::new();
        if by_failure {
            bench.failures.fail(Failure::TransponderPower);
        } else {
            bench.told.feeds.transponder = DEAD;
        }
        bench.wait(1.0);
        let sensed = &bench.suite.sensed;
        assert_eq!(sensed.units.transponder, Some(TransponderFault::Silent));
        assert!(sensed.units.transponder_mute);
        assert!(!sensed.data_link.uplink);
        assert_eq!(bench.stack.transponder().unwrap().screen(), None);
        assert_eq!(sensed.units.com[1], None);
        let code = RadioCommand::Code(0o4271);
        assert_eq!(bench.ask(code), Err(Refusal::UnitSilent));
    }
}

/// Which half of the one unit an instructor takes the power from makes no difference to it.
#[test]
fn a_failed_supply_darkens_the_whole_second_radio() {
    for failure in [
        Failure::Com(2, ComFault::Silent),
        Failure::Nav(2, NavFault::Silent),
    ] {
        let mut bench = Bench::new();
        bench.failures.fail(failure);
        bench.wait(1.0);
        assert!(!bench.stack.second_radio().unwrap().is_working());
        let units = &bench.suite.sensed.units;
        assert_eq!(units.com[1], Some(ComFault::Silent), "{failure:?}");
        assert_eq!(units.nav[1], Some(NavFault::Silent), "{failure:?}");
        bench.failures.repair_all();
        bench.wait(STARTED_S);
        assert_eq!(bench.suite.sensed.units.com[1], None);
    }
}

#[test]
fn what_a_stack_kept_a_new_one_begins_with() {
    let mut bench = Bench::new();
    bench.work(Action::Outer(2));
    bench.step();
    let kept = bench.stack.kept();
    let other = Suite::new(c172s("N99999")).radios;
    let again = Stack::new(&n642sp(), &kept, &other).unwrap();
    assert_eq!(again.kept(), kept);
    let id = again.transponder().unwrap().memory().flight_id;
    assert_eq!(id.as_str(), "N12345");
}
