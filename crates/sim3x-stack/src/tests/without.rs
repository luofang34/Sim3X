//! An aircraft that has only some of the units, or none.

use super::*;

/// The commands an aircraft with units and one without do alike.
fn commands() -> [RadioCommand; 6] {
    [
        RadioCommand::Active(COM2, 124_700),
        RadioCommand::Swap(NAV2),
        RadioCommand::Volume(COM2, 0.25),
        RadioCommand::Code(0o4271),
        RadioCommand::Ident,
        RadioCommand::VisualCode,
    ]
}

#[test]
fn without_units_the_display_does_all_by_itself() {
    let mut bench = Bench::fitted(&Fitting::default());
    let mut alone = bench.suite.clone();
    assert_eq!(bench.stack, Stack::default());
    for command in commands() {
        let asked = Command::Radio(command.clone());
        assert_eq!(bench.ask(command), alone.command(asked, &World::default()));
        let sensed = bench.readings.clone();
        bench.wait(STEP_S);
        alone.step(sensed, STEP_S, &World::default());
        assert_eq!(bench.suite, alone);
    }
    let heard = bench.listening();
    let [active, standby, nav, _] = bench.shown();
    assert_eq!([heard.com_khz, heard.com_standby_khz], [active, standby]);
    assert_eq!((heard.nav_khz, heard.nav_standby_khz), (nav, None));
}

#[test]
fn one_unit_is_there_without_the_other() {
    let radio = Fitting {
        transponder: None,
        ..n642sp()
    };
    let transponder = Fitting {
        second_radio: None,
        ..n642sp()
    };
    for fitting in [radio, transponder] {
        let mut bench = Bench::fitted(&fitting);
        for command in commands() {
            assert_eq!(bench.ask(command), Ok(()));
        }
        bench.step();
        assert_eq!(bench.shown()[0], 124_700);
        assert_eq!(bench.suite.radios.transponder.code, 0o1200);
        // Only what is fitted has a supply to lose.
        bench.told.feeds = Feeds::all(DEAD);
        bench.wait(1.0);
        let units = &bench.suite.sensed.units;
        assert_eq!(units.com[1].is_some(), fitting.second_radio.is_some());
        assert_eq!(units.transponder.is_some(), fitting.transponder.is_some());
    }
}

/// The memory of a unit goes with the unit, and waits for the aircraft that has it.
#[test]
fn an_aircraft_without_a_unit_leaves_its_memory_alone() {
    let mut fitted = Bench::fitted(&n642sp());
    fitted.ask(RadioCommand::Code(0o4271)).unwrap();
    let kept = fitted.stack.kept();
    let without = Bench::fitted(&Fitting::default()).stack.kept();
    assert_eq!(without, Kept::default());
    assert_eq!(without.or(kept.clone()), kept);
    let transponder = Fitting {
        second_radio: None,
        ..n642sp()
    };
    let other = Bench::fitted(&transponder).stack.kept();
    let together = other.clone().or(kept.clone());
    assert_eq!(together.transponder, other.transponder);
    assert_ne!(other.transponder, kept.transponder);
    assert_eq!(together.second_radio, kept.second_radio);
}
