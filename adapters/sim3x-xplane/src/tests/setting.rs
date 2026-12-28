//! What goes back to the radios, the transponder and the altimeter.

use sim3x_avionics::Suite;
use sim3x_avionics::sensed::failures::{Failure, Failures};
use sim3x_avionics::sensed::units::ComFault;
use sim3x_avionics::sensed::{RadioAudio, Speech};
use sim3x_avionics::suite::radios::{Isolation, TransponderMode};

use super::{Datarefs, text};
use crate::Settings;

fn suite() -> Suite {
    Suite::new(sim3x_avionics::aircraft::c172s("N642SP"))
}

/// The datarefs as the panel sets them, and the commands it gives.
fn set(suite: &Suite) -> (Datarefs, Vec<String>) {
    let mut datarefs = Datarefs::default();
    let mut commands = Vec::new();
    for datagram in Settings::of(suite).datagrams() {
        if datagram.starts_with(b"CMND\0") {
            commands.push(text(&datagram[5..]));
        } else {
            datarefs.take(&datagram);
        }
    }
    (datarefs, commands)
}

#[test]
fn the_radios_the_code_and_the_altimeter_are_set_as_on_the_panel() {
    let mut suite = suite();
    suite.radios.com[0].active_khz = 118_005;
    suite.radios.nav[1].standby_khz = 113_450;
    suite.selections.baro_inhg = 30.12;
    suite.radios.transponder.code = 0o4_271;
    let (datarefs, commands) = set(&suite);
    let radio = |name: &str| datarefs.get(&format!("sim/cockpit2/radios/actuators/{name}"));
    assert_eq!(radio("com1_frequency_hz_833"), 118_005.0);
    let standby = suite.radios.com[1].standby_khz as f32;
    assert_eq!(radio("com2_standby_frequency_hz_833"), standby);
    assert_eq!(radio("nav2_standby_frequency_hz"), 11_345.0);
    assert_eq!(radio("transponder_code"), 4_271.0);
    let altimeter = "sim/cockpit2/gauges/actuators/barometer_setting_in_hg_pilot";
    assert_eq!(datarefs.get(altimeter), 30.12);
    assert!(commands.is_empty());
}

#[test]
fn the_transponder_answers_as_the_panel_says() {
    let mut suite = suite();
    let mode = |suite: &Suite| {
        let (datarefs, commands) = set(suite);
        let mode = datarefs.get("sim/cockpit2/radios/actuators/transponder_mode");
        (mode, commands.len())
    };
    assert_eq!(mode(&suite), (3.0, 0), "with altitude");
    suite.sensed.on_ground = true;
    assert_eq!(mode(&suite), (5.0, 0), "on the ground");
    suite.radios.transponder.mode = TransponderMode::Standby;
    assert_eq!(mode(&suite), (1.0, 0));
    suite.radios.transponder.mode = TransponderMode::On;
    suite.radios.transponder.ident_s = 18.0;
    assert_eq!(mode(&suite), (2.0, 1));
    suite.radios.transponder.ident_s = 16.9;
    assert_eq!(mode(&suite), (2.0, 0), "X-Plane times the pulse");
}

/// The radio that is talked on, and whether each is listened to and how loud, as X-Plane has
/// it for the pilot when it began with everything selected.
fn audio(suite: &Suite) -> (f32, [[f32; 2]; 2]) {
    audio_of(suite, "com_selection", "")
}

/// The same for the pilot whose datarefs end in `whose`; `talk` is that of the radio talked on.
fn audio_of(suite: &Suite, talk: &str, whose: &str) -> (f32, [[f32; 2]; 2]) {
    let path = |name: &str| format!("sim/cockpit2/radios/actuators/audio_{name}{whose}");
    let mut datarefs = Datarefs::default();
    for name in ["selection_com_auto", "selection_com1", "selection_com2"] {
        datarefs.set(&path(name), 1.0);
    }
    for datagram in Settings::of(suite).datagrams() {
        if datagram.starts_with(b"DREF\0") {
            datarefs.take(&datagram);
        }
    }
    let is = |name: &str| datarefs.get(&path(name));
    assert_eq!(is("selection_com_auto"), 0.0, "the panel chooses");
    let com = [
        [is("selection_com1"), is("volume_com1")],
        [is("selection_com2"), is("volume_com2")],
    ];
    (is(talk), com)
}

#[test]
fn x_plane_has_the_radios_in_the_pilots_headset() {
    let mut suite = suite();
    suite.radios.com[0].volume = 0.25;
    suite.radios.com[1].volume = 0.75;
    assert_eq!(audio(&suite), (6.0, [[1.0, 0.25], [0.0, 0.0]]));
    suite.radios.audio.mic = 1;
    suite.radios.audio.com_heard = [true; 2];
    assert_eq!(audio(&suite), (7.0, [[1.0, 0.25], [1.0, 0.75]]));
    // The first radio is then the pilot's alone, and the second the copilot's.
    suite.radios.audio.split = true;
    assert_eq!(audio(&suite), (6.0, [[1.0, 0.25], [0.0, 0.0]]));
}

#[test]
fn a_copilot_who_is_kept_apart_hears_no_radio() {
    let mut suite = suite();
    suite.radios.com[0].volume = 0.25;
    suite.radios.com[1].volume = 0.75;
    let copilots = |suite: &Suite| audio_of(suite, "com_selection_man", "_copilot");
    assert_eq!(copilots(&suite), (6.0, [[1.0, 0.25], [0.0, 0.0]]));
    suite.radios.audio.isolation = Isolation::Pilot;
    assert_eq!(copilots(&suite).1, [[0.0; 2]; 2]);
    assert_eq!(audio(&suite), (6.0, [[1.0, 0.25], [0.0, 0.0]]));
    // The crew together, apart from the passengers.
    suite.radios.audio.isolation = Isolation::Crew;
    assert_eq!(copilots(&suite), (6.0, [[1.0, 0.25], [0.0, 0.0]]));
    suite.radios.audio.split = true;
    assert_eq!(copilots(&suite), (7.0, [[0.0, 0.0], [1.0, 0.75]]));
}

#[test]
fn a_radio_that_gives_way_to_the_other_is_silent_meanwhile() {
    let mut suite = suite();
    suite.radios.com[1].volume = 0.75;
    suite.radios.audio.com_heard = [true; 2];
    suite.radios.audio.monitor_mute = true;
    let second = |suite: &Suite| audio(suite).1[1];
    assert_eq!(second(&suite), [1.0, 0.75]);
    suite.sensed.com_receiving = [true, false];
    assert_eq!(second(&suite), [1.0, 0.0]);
}

/// Beside a display that knows nothing of it.
#[test]
fn a_radio_is_as_loud_as_it_tells_itself_and_silent_without_power() {
    let mut suite = suite();
    suite.radios.com[1].volume = 0.75;
    suite.radios.audio.com_heard = [true; 2];
    let second = |suite: &Suite| audio(suite).1[1];
    let speech = Speech {
        volume: 0.25,
        receives: false,
        monitors: false,
        has_noise: false,
    };
    for (speech, expected) in [(Some(speech), [1.0, 0.25]), (None, [0.0, 0.0])] {
        suite.sensed.audio[1] = Some(RadioAudio {
            speech,
            morse: None,
        });
        assert_eq!(second(&suite), expected);
    }
}

/// X-Plane lets a radio be heard by its volume, whatever the panel shows of it.
#[test]
fn a_radio_that_has_lost_its_power_is_silent_and_one_with_a_broken_line_is_not() {
    for (failure, expected) in [
        (Failure::Com(2, ComFault::Silent), [0.0, 0.0]),
        (Failure::RadioLine(2), [1.0, 0.75]),
        (Failure::Com(2, ComFault::Transmitter), [1.0, 0.75]),
    ] {
        let mut suite = suite();
        suite.radios.com[1].volume = 0.75;
        suite.radios.audio.com_heard = [true; 2];
        let before = audio(&suite);
        let mut failures = Failures::default();
        failures.fail(failure);
        failures.apply(&mut suite.sensed);
        let (talk, [first, second]) = audio(&suite);
        assert_eq!(second, expected, "{failure:?}");
        assert_eq!((talk, first), (before.0, before.1[0]));
    }
}

#[test]
fn a_transponder_that_cannot_send_silences_that_of_x_plane() {
    let mut suite = suite();
    suite.radios.transponder.ident_s = 18.0;
    let mode = |suite: &Suite| {
        let (datarefs, commands) = set(suite);
        let mode = datarefs.get("sim/cockpit2/radios/actuators/transponder_mode");
        (mode, commands.len())
    };
    assert_eq!(mode(&suite), (3.0, 1));
    suite.sensed.units.transponder_mute = true;
    for on_ground in [false, true] {
        suite.sensed.on_ground = on_ground;
        assert_eq!(mode(&suite), (1.0, 0), "standby, and no pulse");
    }
    suite.sensed.on_ground = false;
    suite.sensed.units.transponder_mute = false;
    assert_eq!(mode(&suite), (3.0, 1));
}
