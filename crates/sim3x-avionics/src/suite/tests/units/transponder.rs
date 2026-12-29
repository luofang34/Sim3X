//! The transponder.

use super::*;
use crate::sensed::ReceiverState;
use crate::sensed::units::TransponderFault;
use crate::suite::radios::{Broadcast, Operation, Reply, TransponderMode};

/// Everything the display can ask of it.
fn commands() -> [RadioCommand; 6] {
    [
        RadioCommand::Code(0o1234),
        RadioCommand::VisualCode,
        RadioCommand::Transponder(TransponderMode::Altitude),
        RadioCommand::Ident,
        RadioCommand::FlightId("N1".to_owned()),
        RadioCommand::Broadcast(true),
    ]
}

/// On the way, with nothing of the transponder as it comes.
fn set_up() -> Flier {
    let mut flier = Flier::touring();
    for command in [
        RadioCommand::Code(0o4321),
        RadioCommand::VisualCode,
        RadioCommand::Code(0o2345),
        RadioCommand::Transponder(TransponderMode::On),
        RadioCommand::FlightId("AEB1977".to_owned()),
        RadioCommand::Broadcast(false),
    ] {
        assert_eq!(ask(&mut flier, command), Ok(()));
    }
    flier
}

fn reply(flier: &Flier) -> Option<Reply> {
    flier.suite.radios.transponder.reply(&flier.suite.sensed)
}

fn broadcast(flier: &Flier) -> Option<Broadcast> {
    let transponder = &flier.suite.radios.transponder;
    transponder.broadcast(&flier.suite.sensed)
}

#[test]
fn one_that_is_not_heard_stays_as_it_was_set_and_takes_no_command() {
    for failure in ["transponder-link", "transponder-power", "adahrs"] {
        let mut flier = set_up();
        let before = flier.suite.radios.transponder.clone();
        switch(&mut flier, failure, true);
        for command in commands() {
            let refused = ask(&mut flier, command.clone());
            assert_eq!(refused, Err(Refusal::UnitSilent), "{failure} {command:?}");
        }
        flier.fly(30.0);
        assert_eq!(flier.suite.radios.transponder, before, "{failure}");
        switch(&mut flier, failure, false);
        assert_eq!(flier.suite.radios.transponder, before, "{failure}");
        for command in commands() {
            assert_eq!(ask(&mut flier, command.clone()), Ok(()), "{command:?}");
        }
    }
}

/// Whatever it is asked: one whose sending part has failed answers nothing.
#[test]
fn one_that_reports_a_fault_takes_commands() {
    for (failure, answers) in [("transponder", false), ("transponder-configuration", true)] {
        let mut flier = set_up();
        switch(&mut flier, failure, true);
        for command in commands() {
            assert_eq!(ask(&mut flier, command.clone()), Ok(()), "{command:?}");
        }
        flier.fly(STEP_S);
        assert_eq!(reply(&flier).is_some(), answers, "{failure}");
        assert_eq!(broadcast(&flier).is_some(), answers, "{failure}");
        switch(&mut flier, failure, false);
        let answer = reply(&flier).unwrap();
        assert_eq!((answer.code, answer.ident), (0o1200, true), "{failure}");
        assert!(answer.altitude_ft.is_some(), "{failure}");
        assert_eq!(broadcast(&flier).unwrap().flight_id, "N1", "{failure}");
    }
}

/// The altitude comes over the line that is broken.
#[test]
fn one_whose_line_is_broken_answers_on_without_an_altitude() {
    let mut flier = Flier::touring();
    let heights = |flier: &Flier| {
        let sent = broadcast(flier).unwrap();
        [reply(flier).unwrap().altitude_ft, sent.altitude_ft].map(|height| height.is_some())
    };
    assert_eq!(heights(&flier), [true; 2]);
    switch(&mut flier, "transponder-link", true);
    assert_eq!(heights(&flier), [false; 2]);
    assert!(flier.suite.sensed.air.is_some());
    switch(&mut flier, "transponder-link", false);
    assert_eq!(heights(&flier), [true; 2]);
}

/// The display cannot tell why nothing is heard, and the radar can.
#[test]
fn one_that_cannot_send_answers_nothing_whatever_else_has_failed() {
    let silent = Some(TransponderFault::Silent);
    for dead in ["transponder", "transponder-power"] {
        for other in ["transponder-link", "adahrs", "transponder-configuration"] {
            for [first, second] in [[dead, other], [other, dead]] {
                let mut flier = Flier::touring();
                switch(&mut flier, first, true);
                switch(&mut flier, second, true);
                let sent = (reply(&flier), broadcast(&flier));
                assert_eq!(sent, (None, None), "{first}, {second}");
                if [dead, other] != ["transponder", "transponder-configuration"] {
                    let told = flier.suite.sensed.units.transponder;
                    assert_eq!(told, silent, "{first}, {second}");
                }
                switch(&mut flier, dead, false);
                let sent = (reply(&flier), broadcast(&flier));
                assert!(sent.0.is_some() && sent.1.is_some(), "{other}");
            }
        }
    }
}

/// Another transponder that stands in for it is silent when it is, and only then.
#[test]
fn it_answers_as_one_in_standby_while_it_cannot_send() {
    for (failure, silent) in [
        ("transponder", true),
        ("transponder-power", true),
        ("transponder-link", false),
        ("transponder-configuration", false),
        ("adahrs", false),
    ] {
        let mut flier = Flier::touring();
        let answers = |flier: &Flier| {
            let suite = &flier.suite;
            suite.radios.transponder.answers_as(&suite.sensed)
        };
        assert_eq!(answers(&flier), Operation::Altitude);
        switch(&mut flier, failure, true);
        assert_eq!(answers(&flier) == Operation::Standby, silent, "{failure}");
        // It is set as before, and shows it.
        let set = flier.suite.radios.transponder.operation(false);
        assert_eq!(set, Operation::Altitude, "{failure}");
        switch(&mut flier, failure, false);
        assert_eq!(answers(&flier), Operation::Altitude, "{failure}");
    }
}

/// Behind a broken line it is to run on. Today's, and to be changed: the pulse of one without
/// power is over, and does not go on when the power is back.
#[test]
fn the_identification_runs_on_while_nothing_is_heard() {
    for failure in ["transponder-link", "transponder-power"] {
        for (silent_s, left_s) in [(10.0, 8.0 - 2.0 * STEP_S), (30.0, 0.0)] {
            let mut flier = Flier::touring();
            assert_eq!(ask(&mut flier, RadioCommand::Ident), Ok(()));
            switch(&mut flier, failure, true);
            flier.fly(silent_s);
            switch(&mut flier, failure, false);
            let ident_s = flier.suite.radios.transponder.ident_s;
            assert!((ident_s - left_s).abs() < 1e-6, "{failure}: {ident_s}");
            assert_eq!(reply(&flier).unwrap().ident, left_s > 0.0, "{failure}");
        }
    }
}

/// Its receivers work on while it cannot send, and have a line of their own to the display.
#[test]
fn the_traffic_goes_with_its_power_only_and_the_other_units_work_on() {
    for (failure, received) in [
        ("transponder-power", false),
        ("transponder-link", true),
        ("transponder", true),
        ("transponder-configuration", true),
    ] {
        let mut flier = Flier::touring();
        let before = flier.suite.clone();
        assert!(!before.hazards.traffic.is_empty());
        switch(&mut flier, failure, true);
        let suite = &flier.suite;
        let link = &suite.sensed.data_link;
        assert_eq!(link.state == ReceiverState::Operating, received);
        assert_eq!(link.uplink, received, "{failure}");
        assert_eq!(suite.sensed.traffic.is_some(), received, "{failure}");
        assert_eq!(!suite.hazards.traffic.is_empty(), received, "{failure}");
        // The weather that has come stays.
        assert!(suite.sensed.weather.is_some());
        assert_eq!(suite.radios.com, before.radios.com);
        assert_eq!(suite.radios.nav, before.radios.nav);
        assert_eq!(suite.fms.plan, before.fms.plan);
        assert_eq!(suite.fms.steering, Steering::External);
        assert!(suite.fms.guidance.is_some());
        switch(&mut flier, failure, false);
        assert!(flier.suite.sensed.data_link.uplink, "{failure}");
        assert!(!flier.suite.hazards.traffic.is_empty(), "{failure}");
    }
}

/// Today's, and to be changed: nothing of the sign is to be heard while the air data and
/// attitude unit is dead, which speaks for the transponder.
#[test]
fn the_sign_of_a_reply_ends_with_a_fault_of_its_own_only() {
    for (failure, shown) in [
        ("transponder-link", false),
        ("transponder-power", false),
        ("transponder", false),
        ("transponder-configuration", false),
        ("adahrs", true),
    ] {
        let mut flier = Flier::touring();
        flier.fault = |sensed| sensed.units.replying = true;
        flier.fly(STEP_S);
        let replied = |flier: &Flier| flier.suite.radios.transponder.replied();
        assert!(replied(&flier));
        switch(&mut flier, failure, true);
        // It is lit for half a second after the last answer.
        assert!(replied(&flier), "{failure}");
        flier.fly(0.6);
        assert_eq!(replied(&flier), shown, "{failure}");
        switch(&mut flier, failure, false);
        assert!(replied(&flier), "{failure}");
    }
}

/// However soon the next command comes, and after the next step as well.
#[test]
fn a_command_finds_what_the_one_before_it_set() {
    for between_s in [0.0, STEP_S] {
        let mut flier = Flier::touring();
        for (command, code) in [
            (RadioCommand::Code(0o4321), 0o4321),
            (RadioCommand::VisualCode, 0o1200),
            (RadioCommand::VisualCode, 0o4321),
            (RadioCommand::Code(0o7000), 0o7000),
            (RadioCommand::VisualCode, 0o1200),
            (RadioCommand::VisualCode, 0o7000),
        ] {
            assert_eq!(ask(&mut flier, command), Ok(()));
            assert_eq!(reply(&flier).unwrap().code, code);
            flier.fly(between_s);
            assert_eq!(reply(&flier).unwrap().code, code, "after {between_s}");
        }
    }
}

#[test]
fn the_identification_counts_from_the_command() {
    let mut flier = Flier::touring();
    let is = |flier: &Flier, expected_s: f64| {
        let ident_s = flier.suite.radios.transponder.ident_s;
        assert!((ident_s - expected_s).abs() < 1e-6, "{ident_s}");
    };
    assert_eq!(ask(&mut flier, RadioCommand::Ident), Ok(()));
    is(&flier, 18.0);
    assert!(reply(&flier).unwrap().ident);
    flier.fly(STEP_S);
    is(&flier, 18.0 - STEP_S);
    flier.fly(5.0);
    // Once more, it begins anew.
    assert_eq!(ask(&mut flier, RadioCommand::Ident), Ok(()));
    is(&flier, 18.0);
}
