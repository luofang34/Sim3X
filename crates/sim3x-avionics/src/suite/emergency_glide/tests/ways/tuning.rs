//! The radio that a glide makes ready, when somebody else than the suite speaks for it.

use alloc::vec::Vec;

use sim3x_lines::{ComChannel, ComRequest, Radio, RadioRequest, Refused};

use super::*;
use crate::demo::{STEP_S, steps_in};
use crate::navdata::{Airport, NavDb};
use crate::suite::tests::beside::StandIn;

/// The first radio is asked to have `khz` ready.
fn ready(khz: u32) -> RadioRequest {
    let channel = ComChannel::new(khz).unwrap();
    RadioRequest::Com(Radio::First, ComRequest::Standby(channel))
}

/// The frequency on which the airport `ident` is called.
fn called(flier: &Flier, ident: &str) -> u32 {
    let airport = flier.world.airport(ident);
    airport.as_ref().and_then(Airport::called).unwrap().khz
}

fn with(flier: &mut Flier, command: Command, units: &mut StandIn) -> Result<(), Refusal> {
    flier.suite.command_with(command, &flier.world, units)
}

#[test]
fn it_asks_for_the_frequency_of_the_airport() {
    let mut flier = silent(5.0, 6_000.0, 90.0);
    let khz = called(&flier, "KTST");
    assert_ne!(khz, GUARD_KHZ);
    let mut units = StandIn::default();
    let begin = Command::EmergencyGlide(Activate);
    assert_eq!(with(&mut flier, begin, &mut units), Ok(()));
    assert_eq!(destination(&flier), Some("KTST"));
    assert_eq!(units.requests, [ready(khz)]);
    assert_eq!(flier.suite.radios.com[0].standby_khz, khz);
}

/// The glide goes on without the radio: tuning it is only a help.
#[test]
fn a_refusal_brings_the_guard_frequency_and_does_not_end_it() {
    let mut flier = silent(5.0, 6_000.0, 90.0);
    let khz = called(&flier, "KTST");
    let was = flier.suite.radios.clone();
    let mut units = StandIn::refusing(Refused::UnitFailed);
    let begin = Command::EmergencyGlide(Switch);
    assert_eq!(with(&mut flier, begin, &mut units), Ok(()));
    assert_eq!(units.requests, [ready(khz), ready(GUARD_KHZ)]);
    assert_eq!(destination(&flier), Some("KTST"));
    assert!(flier.suite.afcs.is_engaged());
    assert_eq!(flier.suite.radios, was);
}

#[test]
fn an_airport_that_the_crew_names_or_takes_is_asked_for_too() {
    let mut flier = silent(30.0, 3_300.0, 360.0);
    ask(&mut flier, Activate).unwrap();
    assert_eq!(destination(&flier), None);
    airport(&mut flier, "KDUN", 0.0, 2.5);
    flier.fly(LOOKS_S);
    for command in [
        at_navigator(direct(&flier, "KDUN", None)),
        Command::EmergencyGlide(FlyOffered),
    ] {
        let mut suite = flier.suite.clone();
        let mut units = StandIn::default();
        let done = suite.command_with(command.clone(), &flier.world, &mut units);
        assert_eq!(done, Ok(()), "{command:?}");
        let to = suite.emergency_glide.active.unwrap().to.unwrap();
        assert_eq!(to.airport.ident, "KDUN", "{command:?}");
        assert_eq!(units.requests.len(), 1, "{command:?}");
    }
}

/// Nobody gives a command here: the step itself finds that the airport is lost.
#[test]
fn a_step_that_loses_the_airport_asks_for_the_guard_frequency() {
    let mut flier = silent(30.0, 6_000.0, 360.0);
    airport(&mut flier, "KABL", 0.0, 7.0);
    flier.fly(LOOKS_S);
    ask(&mut flier, Activate).unwrap();
    flier.thrust = -1.8;
    let mut asked = Vec::new();
    for _ in 0..steps_in(40.0) {
        let mut suite = flier.suite.clone();
        flier.fly(STEP_S);
        let mut units = StandIn::default();
        let sensed = flier.suite.sensed.clone();
        suite.step_with(sensed, STEP_S, &flier.world, &mut units);
        let to = suite.emergency_glide.active.unwrap().to;
        assert_eq!(to.is_some(), destination(&flier).is_some());
        asked.extend(units.requests);
        if to.is_none() {
            break;
        }
        assert_eq!(asked, [], "it still goes there");
    }
    assert_eq!(asked, [ready(GUARD_KHZ)]);
}
