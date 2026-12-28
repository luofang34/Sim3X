//! What the simulator's own equipment is told.

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::c172s;
use sim3x_avionics::sensed::failures::{Failure, Failures};
use sim3x_avionics::sensed::units::ComFault;
use sim3x_avionics::sensed::{RadioAudio, Speech};
use sim3x_avionics::suite::radios::TransponderMode;

use super::Aircraft;
use crate::Settings;

/// A panel, and an aircraft whose equipment is set the same.
fn in_step() -> (Suite, Aircraft) {
    let mut suite = Suite::new(c172s("N642SP"));
    suite.radios.transponder.code = 0o4_271;
    let mut aircraft = Aircraft::flying();
    let radios = &suite.radios;
    for (name, radio) in [
        ("COM", &radios.com[0]),
        ("COM", &radios.com[1]),
        ("NAV", &radios.nav[0]),
        ("NAV", &radios.nav[1]),
    ]
    .into_iter()
    .zip([1, 2, 1, 2])
    .map(|((kind, radio), n)| ((kind, n), radio))
    {
        let (kind, n) = name;
        aircraft.set(
            &format!("{kind} ACTIVE FREQUENCY:{n}"),
            f64::from(radio.active_khz),
        );
        aircraft.set(
            &format!("{kind} STANDBY FREQUENCY:{n}"),
            f64::from(radio.standby_khz),
        );
    }
    for (name, is) in [
        ("COM TRANSMIT:1", 1.0),
        ("COM TRANSMIT:2", 0.0),
        ("COM RECEIVE:1", 1.0),
        ("COM RECEIVE:2", 0.0),
    ] {
        aircraft.set(name, is);
    }
    aircraft.set("TRANSPONDER CODE:1", 4_271.0);
    aircraft.set("TRANSPONDER STATE:1", 4.0);
    aircraft.set("KOHLSMAN SETTING HG:1", suite.selections.baro_inhg);
    (suite, aircraft)
}

/// What the simulator is told: the name of each order, and the last number in it.
fn told(suite: &Suite, aircraft: &Aircraft) -> Vec<(String, u32)> {
    let orders = Settings::of(suite).orders(&aircraft.record());
    let value = |packet: Vec<u8>| u32::from_le_bytes(packet[24..28].try_into().unwrap());
    let told = orders.iter();
    told.map(|order| (order.about().to_owned(), value(order.packet(0))))
        .collect()
}

#[test]
fn equipment_that_is_set_as_the_panel_is_left_alone() {
    let (suite, aircraft) = in_step();
    assert_eq!(told(&suite, &aircraft), []);
}

#[test]
fn a_radio_that_differs_is_tuned_in_hertz() {
    let (mut suite, aircraft) = in_step();
    suite.radios.com[0].active_khz = 124_355;
    suite.radios.nav[1].standby_khz = 113_400;
    let expected = [
        ("COM_RADIO_SET_HZ".to_owned(), 124_355_000),
        ("NAV2_STBY_SET_HZ".to_owned(), 113_400_000),
    ];
    assert_eq!(told(&suite, &aircraft), expected);
}

#[test]
fn the_pilot_talks_and_listens_as_on_the_panel() {
    let (mut suite, mut aircraft) = in_step();
    let order = |name: &str, value| (name.to_owned(), value);
    suite.radios.audio.mic = 1;
    suite.radios.audio.com_heard = [false, true];
    let expected = [
        order("PILOT_TRANSMITTER_SET", 1),
        order("COM1_RECEIVE_SELECT", 0),
        order("COM2_RECEIVE_SELECT", 1),
    ];
    assert_eq!(told(&suite, &aircraft), expected);
    // In a split the first radio is the pilot's.
    suite.radios.audio.split = true;
    assert_eq!(told(&suite, &aircraft), []);
    // An aircraft with one radio.
    suite.radios.audio.split = false;
    suite.radios.audio.com_heard = [true; 2];
    aircraft.numbers.remove("COM TRANSMIT:2");
    aircraft.numbers.remove("COM RECEIVE:2");
    assert_eq!(told(&suite, &aircraft), []);
}

#[test]
fn a_radio_is_made_as_loud_as_on_the_panel_in_steps() {
    let (mut suite, mut aircraft) = in_step();
    let steps = |suite: &Suite, aircraft: &Aircraft| -> Vec<(String, usize)> {
        let mut steps: Vec<(String, usize)> = Vec::new();
        for (name, _) in told(suite, aircraft) {
            match steps.last_mut().filter(|(last, _)| *last == name) {
                Some((_, times)) => *times = times.wrapping_add(1),
                None => steps.push((name, 1)),
            }
        }
        steps
    };
    let times = |name: &str, times| (name.to_owned(), times);
    suite.radios.audio.com_heard = [true; 2];
    aircraft.set("COM RECEIVE:2", 1.0);
    suite.radios.com[0].volume = 0.75;
    suite.radios.com[1].volume = 0.2;
    assert_eq!(steps(&suite, &aircraft), [], "it tells of no volume");
    aircraft.set("COM VOLUME:1", 50.0);
    aircraft.set("COM VOLUME:2", 100.0);
    let expected = [times("COM1_VOLUME_INC", 13), times("COM2_VOLUME_DEC", 40)];
    assert_eq!(steps(&suite, &aircraft), expected);
    // Thirteen steps of two percent from fifty: no step comes nearer to 75.
    aircraft.set("COM VOLUME:1", 76.0);
    aircraft.set("COM VOLUME:2", 20.0);
    assert_eq!(steps(&suite, &aircraft), []);
    // One that is not in the headset is left alone.
    suite.radios.audio.com_heard = [true, false];
    aircraft.set("COM RECEIVE:2", 0.0);
    aircraft.set("COM VOLUME:2", 100.0);
    assert_eq!(steps(&suite, &aircraft), []);
}

/// Beside a display that knows nothing of it.
#[test]
fn a_radio_is_as_loud_as_it_tells_itself_and_silent_without_power() {
    let (mut suite, mut aircraft) = in_step();
    suite.radios.audio.com_heard = [true; 2];
    suite.radios.com[1].volume = 0.2;
    aircraft.set("COM RECEIVE:2", 1.0);
    aircraft.set("COM VOLUME:2", 20.0);
    assert_eq!(told(&suite, &aircraft), []);
    let speech = Speech {
        volume: 0.22,
        receives: false,
        monitors: false,
        has_noise: false,
    };
    suite.sensed.audio[1] = Some(RadioAudio {
        speech: Some(speech),
        morse: None,
    });
    let [(louder, _)] = &told(&suite, &aircraft)[..] else {
        panic!("one step");
    };
    assert_eq!(louder, "COM2_VOLUME_INC");
    suite.sensed.audio[1] = Some(RadioAudio::default());
    let off = ("COM2_RECEIVE_SELECT".to_owned(), 0);
    assert_eq!(told(&suite, &aircraft), [off]);
}

/// The simulator lets a radio be heard while it is selected, whatever the panel shows of it.
#[test]
fn a_radio_that_has_lost_its_power_is_silent_and_one_with_a_broken_line_is_not() {
    let off = ("COM2_RECEIVE_SELECT".to_owned(), 0);
    for (failure, expected) in [
        (Failure::Com(2, ComFault::Silent), vec![off]),
        (Failure::RadioLine(2), vec![]),
        (Failure::Com(2, ComFault::Transmitter), vec![]),
    ] {
        let (mut suite, mut aircraft) = in_step();
        suite.radios.audio.com_heard = [true; 2];
        suite.radios.com[1].volume = 0.2;
        aircraft.set("COM RECEIVE:2", 1.0);
        aircraft.set("COM VOLUME:2", 20.0);
        assert_eq!(told(&suite, &aircraft), []);
        let mut failures = Failures::default();
        failures.fail(failure);
        failures.apply(&mut suite.sensed);
        assert_eq!(told(&suite, &aircraft), expected, "{failure:?}");
    }
}

#[test]
fn the_code_goes_out_with_a_digit_in_every_four_bits() {
    let (suite, mut aircraft) = in_step();
    aircraft.set("TRANSPONDER CODE:1", 1_200.0);
    assert_eq!(told(&suite, &aircraft), [("XPNDR_SET".to_owned(), 0x4271)]);
}

#[test]
fn the_altimeter_is_set_in_sixteenths_of_a_hectopascal() {
    let (mut suite, aircraft) = in_step();
    suite.selections.baro_inhg = 30.12;
    // 30.12 inches are 1019.98 hectopascals.
    let expected = [("KOHLSMAN_SET".to_owned(), 16_320)];
    assert_eq!(told(&suite, &aircraft), expected);
}

#[test]
fn the_transponder_answers_as_the_panel_says() {
    let (mut suite, mut aircraft) = in_step();
    let mode = |suite: &Suite| Settings::of(suite).mode;
    assert_eq!(mode(&suite), 4.0, "with altitude");
    suite.sensed.on_ground = true;
    assert_eq!(mode(&suite), 5.0, "on the ground");
    suite.radios.transponder.mode = TransponderMode::Standby;
    assert_eq!(mode(&suite), 1.0);
    suite.radios.transponder.mode = TransponderMode::On;
    assert_eq!(mode(&suite), 3.0);
    aircraft.set("TRANSPONDER STATE:1", 3.0);

    suite.radios.transponder.ident_s = 18.0;
    let names = |suite: &Suite, aircraft: &Aircraft| -> Vec<String> {
        let told = told(suite, aircraft).into_iter();
        told.map(|(name, _)| name).collect()
    };
    assert_eq!(names(&suite, &aircraft), ["XPNDR_IDENT_ON"]);
    aircraft.set("TRANSPONDER IDENT:1", 1.0);
    assert!(names(&suite, &aircraft).is_empty(), "it is told once");
    aircraft.set("TRANSPONDER IDENT:1", 0.0);
    suite.radios.transponder.ident_s = 16.9;
    assert!(names(&suite, &aircraft).is_empty(), "it times the pulse");
}

#[test]
fn a_transponder_that_cannot_send_silences_that_of_the_simulator() {
    let (mut suite, mut aircraft) = in_step();
    suite.radios.transponder.ident_s = 18.0;
    suite.sensed.units.transponder_mute = true;
    let names = |suite: &Suite, aircraft: &Aircraft| -> Vec<String> {
        let told = told(suite, aircraft).into_iter();
        told.map(|(name, _)| name).collect()
    };
    for on_ground in [false, true] {
        suite.sensed.on_ground = on_ground;
        assert_eq!(Settings::of(&suite).mode, 1.0, "standby");
    }
    suite.sensed.on_ground = false;
    assert_eq!(names(&suite, &aircraft), ["TRANSPONDER STATE:1"]);
    aircraft.set("TRANSPONDER STATE:1", 1.0);
    assert!(names(&suite, &aircraft).is_empty(), "no pulse either");
    suite.sensed.units.transponder_mute = false;
    let again = ["TRANSPONDER STATE:1", "XPNDR_IDENT_ON"];
    assert_eq!(names(&suite, &aircraft), again);
}
