//! What is asked of the radios and the transponder, and what becomes of the answer.

use alloc::string::String;

use sim3x_lines::{
    Code, ComChannel, ComRequest, FlightId, NavChannel, NavRequest, Radio, TransponderMode as Mode,
    TransponderRequest, Volume,
};

use super::*;
use crate::command::AudioSwitch;
use crate::demo::LOCALIZER_KHZ;
use crate::refusal::Refusal;
use crate::suite::afcs::{AfcsKey, Lateral};
use crate::suite::radios::{Band, Isolation, LinkCommand, TransponderMode, UserFrequencyCommand};

const COM1: TunerId = TunerId::Com(0);
const COM2: TunerId = TunerId::Com(1);
const NAV1: TunerId = TunerId::Nav(0);
const NAV2: TunerId = TunerId::Nav(1);

/// Every command that a unit beside the display has to do, and what it is asked for it.
fn requests() -> Vec<(RadioCommand, RadioRequest)> {
    let com = ComChannel::new(124_705).unwrap();
    let nav = NavChannel::new(LOCALIZER_KHZ).unwrap();
    let volume = |share| Volume::new(share).unwrap();
    let first = |request| RadioRequest::Com(Radio::First, request);
    let second = |request| RadioRequest::Com(Radio::Second, request);
    let nav1 = |request| RadioRequest::Nav(Radio::First, request);
    let nav2 = |request| RadioRequest::Nav(Radio::Second, request);
    let mode = |mode| RadioRequest::Transponder(TransponderRequest::Mode(mode));
    let transponder = RadioRequest::Transponder;
    let code = Code::new(DIALLED).unwrap();
    let id = FlightId::new("TEST12").unwrap();
    vec![
        (RadioCommand::Swap(COM1), first(ComRequest::Swap)),
        (RadioCommand::Swap(NAV2), nav2(NavRequest::Swap)),
        (
            RadioCommand::Standby(COM2, 124_705),
            second(ComRequest::Standby(com)),
        ),
        (
            RadioCommand::Standby(NAV1, LOCALIZER_KHZ),
            nav1(NavRequest::Standby(nav)),
        ),
        (
            RadioCommand::Active(COM1, 124_705),
            first(ComRequest::Active(com)),
        ),
        (
            RadioCommand::Active(NAV2, LOCALIZER_KHZ),
            nav2(NavRequest::Active(nav)),
        ),
        (
            RadioCommand::Monitor(COM2, true),
            second(ComRequest::Monitor(true)),
        ),
        (
            RadioCommand::Squelch(COM1, true),
            first(ComRequest::Squelch(true)),
        ),
        (
            RadioCommand::Volume(COM2, 0.2),
            second(ComRequest::Volume(volume(0.2))),
        ),
        // Beyond the end of the control it is the end.
        (
            RadioCommand::Volume(NAV1, 3.0),
            nav1(NavRequest::Volume(volume(1.0))),
        ),
        (
            RadioCommand::Code(DIALLED),
            transponder(TransponderRequest::Code(code)),
        ),
        (
            RadioCommand::VisualCode,
            transponder(TransponderRequest::VisualCode),
        ),
        (RadioCommand::Ident, transponder(TransponderRequest::Ident)),
        (
            RadioCommand::FlightId("TEST12".to_owned()),
            transponder(TransponderRequest::FlightId(id)),
        ),
        (
            RadioCommand::Broadcast(false),
            transponder(TransponderRequest::Broadcast(false)),
        ),
        (
            RadioCommand::Transponder(TransponderMode::On),
            mode(Mode::On),
        ),
        (
            RadioCommand::Transponder(TransponderMode::Altitude),
            mode(Mode::Altitude),
        ),
        (
            RadioCommand::Transponder(TransponderMode::Standby),
            mode(Mode::Standby),
        ),
    ]
}

fn ask(suite: &mut Suite, command: RadioCommand, units: &mut StandIn) -> Result<(), Refusal> {
    suite.command_with(Command::Radio(command), &EmptyNavDb, units)
}

#[test]
fn a_unit_is_asked_once_for_what_it_has_to_do() {
    let mut units = StandIn::default();
    let mut suite = Flier::touring().suite;
    let mut alone = suite.clone();
    for (command, request) in requests() {
        let before = suite.radios.clone();
        assert_eq!(ask(&mut suite, command.clone(), &mut units), Ok(()));
        assert_eq!(units.requests, [request], "{command:?}");
        assert_ne!(suite.radios, before, "{command:?} was done");
        // The suite's own units do the same.
        let done = alone.command(Command::Radio(command.clone()), &EmptyNavDb);
        assert_eq!(done, Ok(()));
        assert_eq!(alone, suite, "{command:?}");
        units.requests.clear();
    }
}

#[test]
fn what_the_display_does_itself_is_asked_of_nobody() {
    let mut units = StandIn::refusing(Refused::UnitFailed);
    let mut suite = Flier::touring().suite;
    for command in [
        RadioCommand::Hear(COM2, true),
        RadioCommand::Microphone(1),
        RadioCommand::Audio(AudioSwitch::Speaker),
        RadioCommand::PlayBack,
        RadioCommand::Intercom(0, 0.3),
        RadioCommand::Isolate(Isolation::Pilot),
        RadioCommand::User(UserFrequencyCommand::Add(Band::Com)),
        RadioCommand::Link(LinkCommand::Switch(true)),
    ] {
        assert_eq!(ask(&mut suite, command.clone(), &mut units), Ok(()));
        assert_eq!(units.requests, [], "{command:?}");
    }
}

/// The autopilot follows the receiver here, so a new station would show in it.
#[test]
fn what_a_unit_refuses_changes_nothing() {
    let mut flier = Flier::at(270.0, 9.0, 90.0);
    flier.send(Command::Radio(RadioCommand::Active(NAV2, LOCALIZER_KHZ)));
    flier.send(Command::Nav(NavCommand::Source(NavSource::Vloc(1))));
    flier.fly(1.0);
    for key in [AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Navigation] {
        flier.send(Command::Afcs(key));
    }
    assert!(flier.fly_until(200.0, |f| f.suite.afcs.lateral()
        == Some(Lateral::Localizer)));
    let (before, world) = (flier.suite, flier.world);
    for (refused, refusal) in [
        (Refused::NoSuchRadio, Refusal::NoSuchRadio),
        (Refused::UnitSilent, Refusal::UnitSilent),
        (Refused::UnitFailed, Refusal::UnitFailed),
        (Refused::FrequencyOutOfRange, Refusal::FrequencyOutOfRange),
        (Refused::CodeOutOfRange, Refusal::CodeOutOfRange),
        (Refused::ValueOutOfRange, Refusal::ValueOutOfRange),
        (Refused::KeyInhibited, Refusal::KeyInhibited),
    ] {
        for (command, request) in requests() {
            let mut suite = before.clone();
            let mut units = StandIn::refusing(refused);
            let asked = Command::Radio(command.clone());
            let answer = suite.command_with(asked, &world, &mut units);
            assert_eq!(answer, Err(refusal), "{command:?}");
            assert_eq!(units.requests, [request], "it is not asked again");
            // Only the message that says why is new.
            suite.alerts = before.alerts.clone();
            assert_eq!(suite, before, "{command:?} {refused:?}");
        }
    }
    let mut suite = before.clone();
    let swap = RadioCommand::Swap(NAV2);
    assert_eq!(ask(&mut suite, swap, &mut StandIn::default()), Ok(()));
    assert_ne!(suite.afcs, before.afcs, "a station that is tuned does");
}

#[test]
fn what_cannot_be_asked_is_refused_before_anybody_is_asked() {
    let mut units = StandIn::default();
    let mut suite = Flier::touring().suite;
    suite.sensed.units.com[1] = Some(ComFault::Silent);
    let before = suite.clone();
    let long = RadioCommand::FlightId("TOOLONG12".to_owned());
    for (command, refusal) in [
        (RadioCommand::Swap(COM2), Refusal::UnitSilent),
        // Whether the frequency exists does not matter to a radio that is not there.
        (RadioCommand::Active(COM2, 1), Refusal::UnitSilent),
        (RadioCommand::Swap(TunerId::Nav(7)), Refusal::NoSuchRadio),
        (RadioCommand::Squelch(NAV1, true), Refusal::NoSuchRadio),
        (RadioCommand::Monitor(NAV1, true), Refusal::NoSuchRadio),
        (
            RadioCommand::Standby(COM1, 118_020),
            Refusal::FrequencyOutOfRange,
        ),
        (
            RadioCommand::Active(NAV1, 124_700),
            Refusal::FrequencyOutOfRange,
        ),
        (
            RadioCommand::Volume(NAV1, f32::NAN),
            Refusal::ValueOutOfRange,
        ),
        (RadioCommand::Code(0o10000), Refusal::CodeOutOfRange),
        (long, Refusal::ValueOutOfRange),
    ] {
        let answer = ask(&mut suite, command.clone(), &mut units);
        assert_eq!(answer, Err(refusal), "{command:?}");
        assert_eq!(units.requests, [], "{command:?}");
        assert_eq!(suite.radios, before.radios, "{command:?}");
    }
}

/// The list of the frequencies used lately is the display's own.
#[test]
fn the_display_keeps_the_frequency_that_came_into_use() {
    let mut suite = Flier::touring().suite;
    let mut units = StandIn::default();
    for command in [
        RadioCommand::Standby(COM1, 124_700),
        RadioCommand::Swap(COM1),
        RadioCommand::Active(COM1, 125_500),
        RadioCommand::Standby(COM1, 119_100),
        RadioCommand::Volume(COM1, 0.1),
        RadioCommand::Swap(COM2),
    ] {
        assert_eq!(ask(&mut suite, command, &mut units), Ok(()));
    }
    let recent = suite.radios.com.clone().map(|tuner| tuner.recent_khz);
    let second = suite.radios.com[1].active_khz;
    assert_eq!(recent, [vec![125_500, 124_700], vec![second]]);

    let khz = [108_000, 109_000].map(|khz| NavChannel::new(khz).unwrap());
    for request in [
        NavRequest::Active(khz[0]),
        NavRequest::Active(khz[1]),
        NavRequest::Swap,
    ] {
        let mut heard = suite.radios.view();
        let request = RadioRequest::Nav(Radio::First, request);
        assert_eq!(BuiltIn.tune(&mut heard, request), Ok(()));
    }
    let tuner = &suite.radios.nav[0];
    assert_eq!((tuner.active_khz, tuner.standby_khz), (108_000, 109_000));
    assert!(tuner.recent_khz.is_empty(), "a unit does not write it");
}

/// The channels are written down twice: for the knobs and pages, and for the units.
#[test]
fn the_units_have_the_channels_of_the_display() {
    for khz in 100_000..140_000 {
        assert_eq!(Band::Com.tunes(khz), ComChannel::new(khz).is_ok(), "{khz}");
        assert_eq!(Band::Nav.tunes(khz), NavChannel::new(khz).is_ok(), "{khz}");
    }
}

#[test]
fn a_flight_identification_can_be_taken_away() {
    let mut suite = Flier::touring().suite;
    assert!(!suite.radios.transponder.flight_id.is_empty());
    let none = RadioCommand::FlightId(String::new());
    assert_eq!(ask(&mut suite, none, &mut StandIn::default()), Ok(()));
    assert_eq!(suite.radios.transponder.flight_id, "");
}
