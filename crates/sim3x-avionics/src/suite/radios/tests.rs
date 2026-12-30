//! The radios as a crew works them, in the flying avionics.

mod address;
mod intercom;
mod keys;
mod knob;
mod lamps;
mod mix;
mod recorder;
mod speaker;
mod transponder;
mod wireless;

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

use super::{AudioKey, Band, UserFrequencyCommand, written};
use crate::command::{AudioSwitch, Command, RadioCommand, TunerId};
use crate::demo::Flier;
use crate::refusal::Refusal;
use crate::sensed::NavGuidance;
use crate::sensed::units::{ComFault, NavFault};

fn level() -> Flier {
    Flier::at(270.0, 20.0, 90.0)
}

fn ask(flier: &mut Flier, command: RadioCommand) -> Result<(), Refusal> {
    flier.ask(Command::Radio(command))
}

fn move_key(flier: &mut Flier, key: AudioKey, is_in: bool) {
    assert_eq!(ask(flier, RadioCommand::Key(key, is_in)), Ok(()), "{key:?}");
}

/// Presses `key` of a panel that has its own, and lets it go.
fn press(flier: &mut Flier, key: AudioKey) {
    hold(flier, key, 0.0);
}

/// Holds `key` in for `seconds`.
fn hold(flier: &mut Flier, key: AudioKey, seconds: f64) {
    move_key(flier, key, true);
    flier.fly(seconds);
    move_key(flier, key, false);
}

#[test]
fn a_radio_that_is_not_fitted_takes_no_command() {
    let second = TunerId::Com(1);
    let commands = [
        RadioCommand::Swap(second),
        RadioCommand::Standby(second, 124_700),
        RadioCommand::Active(second, 124_700),
        RadioCommand::Monitor(second, true),
        RadioCommand::Volume(second, 0.2),
        RadioCommand::Squelch(second, true),
        RadioCommand::Hear(second, true),
        RadioCommand::Microphone(1),
        RadioCommand::Audio(AudioSwitch::Split),
        RadioCommand::Standby(TunerId::Nav(1), 113_400),
    ];
    let mut flier = level();
    (
        flier.suite.aircraft.com_radios,
        flier.suite.aircraft.nav_receivers,
    ) = (1, 1);
    let before = flier.suite.radios.clone();
    for command in &commands {
        let refused = ask(&mut flier, command.clone());
        assert_eq!(refused, Err(Refusal::NoSuchRadio), "{command:?}");
    }
    assert_eq!(flier.suite.radios, before);
    let first = RadioCommand::Standby(TunerId::Com(0), 124_700);
    assert_eq!(ask(&mut flier, first), Ok(()));
    let mut whole = level();
    for command in commands {
        assert_eq!(ask(&mut whole, command.clone()), Ok(()), "{command:?}");
    }
}

#[test]
fn a_radio_that_is_not_fitted_neither_fails_nor_is_logged() {
    let mut flier = level();
    let failing = |flier: &Flier| {
        let aircraft = &flier.suite.aircraft;
        let offered = flier
            .failures
            .switches(aircraft)
            .map(|(listed, _)| listed.name);
        let mut offered: Vec<&str> = offered.collect();
        let second = ["com2", "nav2", "radio2"];
        offered.retain(|name| second.iter().any(|of| name.starts_with(of)));
        offered
    };
    let logged = |flier: &Flier| {
        let cells = flier.suite.log_row().cells.into_iter();
        let radios = cells.filter(|cell| ["COM2", "NAV2"].contains(&&*cell.name));
        radios.count()
    };
    assert_eq!((failing(&flier).len(), logged(&flier)), (9, 2));
    flier.suite.aircraft.com_radios = 1;
    let left = [
        "nav2",
        "nav2-glideslope",
        "nav2-power",
        "radio2-link",
        "radio2-course",
    ];
    assert_eq!(
        failing(&flier),
        left,
        "what holds the second receiver is there"
    );
    assert_eq!(logged(&flier), 1);
    flier.suite.aircraft.nav_receivers = 1;
    assert!(failing(&flier).is_empty());
    assert_eq!(logged(&flier), 0);
}

#[test]
fn a_communication_radio_tunes_wide_and_narrow_channels_to_the_end_of_the_band() {
    let mut flier = level();
    let com = TunerId::Com(0);
    for khz in [118_000, 118_005, 118_010, 127_100, 135_975, 136_990] {
        assert_eq!(ask(&mut flier, RadioCommand::Standby(com, khz)), Ok(()));
        assert_eq!(flier.suite.radios.com[0].standby_khz, khz);
    }
    for khz in [117_975, 118_020, 118_045, 127_095, 136_995, 137_000] {
        let refused = ask(&mut flier, RadioCommand::Standby(com, khz));
        assert_eq!(refused, Err(Refusal::FrequencyOutOfRange), "{khz}");
        assert_eq!(flier.suite.radios.com[0].standby_khz, 136_990);
    }
}

#[test]
fn a_knob_goes_by_the_wide_channels_and_wraps() {
    let turned = |khz, clicks| Band::Com.turned_channel(khz, clicks);
    assert_eq!(turned(118_000, 1), 118_025);
    assert_eq!(turned(118_000, -1), 118_975);
    assert_eq!(turned(118_975, 1), 118_000);
    // From a narrow channel the first click goes to its neighbour on either side.
    assert_eq!(turned(118_005, 1), 118_025);
    assert_eq!(turned(118_005, -1), 118_000);
    assert_eq!(turned(118_010, -2), 118_975);
    assert_eq!(Band::Com.turned_mhz(136_975, 1), 118_975);
    assert_eq!(Band::Com.turned_mhz(118_500, -1), 136_500);
    assert_eq!(Band::Nav.turned_channel(110_950, 1), 110_000);
    assert_eq!(Band::Nav.turned_mhz(108_000, -1), 117_000);
    for khz in (118_000..137_000).filter(|khz| Band::Com.tunes(*khz)) {
        for clicks in -45..45 {
            assert!(Band::Com.tunes(turned(khz, clicks)), "{khz} by {clicks}");
        }
    }
}

#[test]
fn a_volume_is_a_number_within_its_range() {
    let mut flier = level();
    let com = TunerId::Com(1);
    for (asked, taken) in [(0.4, 0.4), (3.0, 1.0), (-1.0, 0.0)] {
        assert_eq!(ask(&mut flier, RadioCommand::Volume(com, asked)), Ok(()));
        assert_eq!(flier.suite.radios.com[1].volume, taken);
        assert_eq!(ask(&mut flier, RadioCommand::Intercom(2, asked)), Ok(()));
        assert_eq!(flier.suite.radios.audio.intercom_volume[2], taken);
    }
    let before = flier.suite.radios.clone();
    for refused in [
        RadioCommand::Volume(com, f32::NAN),
        RadioCommand::Intercom(0, f32::INFINITY),
    ] {
        let answer = ask(&mut flier, refused);
        assert_eq!(answer, Err(Refusal::ValueOutOfRange));
    }
    assert_eq!(flier.suite.radios, before);
}

#[test]
fn a_navigation_receiver_has_neither_squelch_nor_monitor() {
    let mut flier = level();
    let before = flier.suite.radios.clone();
    for refused in [
        RadioCommand::Squelch(TunerId::Nav(0), true),
        RadioCommand::Monitor(TunerId::Nav(1), true),
    ] {
        assert_eq!(ask(&mut flier, refused), Err(Refusal::NoSuchRadio));
    }
    assert_eq!(flier.suite.radios, before);
}

#[test]
fn the_crew_keeps_frequencies_under_names_of_its_own() {
    let mut flier = level();
    let mut user = |command| ask(&mut flier, RadioCommand::User(command));
    assert_eq!(user(UserFrequencyCommand::Add(Band::Com)), Ok(()));
    let name = "Company operations".to_owned();
    assert_eq!(user(UserFrequencyCommand::Name(0, name)), Ok(()));
    assert_eq!(user(UserFrequencyCommand::Tune(0, 130_550)), Ok(()));
    assert_eq!(
        user(UserFrequencyCommand::Tune(0, 110_300)),
        Err(Refusal::FrequencyOutOfRange)
    );
    assert_eq!(
        user(UserFrequencyCommand::Tune(1, 130_550)),
        Err(Refusal::NoSuchItem)
    );
    let kept = flier.suite.radios.user.clone();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].name, "Company oper");
    assert_eq!(kept[0].khz, Some(130_550));

    let mut user = |command| ask(&mut flier, RadioCommand::User(command));
    assert_eq!(user(UserFrequencyCommand::Delete(0)), Ok(()));
    assert_eq!(
        user(UserFrequencyCommand::Delete(0)),
        Err(Refusal::NoSuchItem)
    );
    for _ in 0..super::USER_FREQUENCIES {
        assert_eq!(user(UserFrequencyCommand::Add(Band::Nav)), Ok(()));
    }
    assert_eq!(
        user(UserFrequencyCommand::Add(Band::Nav)),
        Err(Refusal::FrequenciesFull)
    );
}

#[test]
fn full_radio_memories_still_cross_the_wire() {
    let mut flier = level();
    let name: String = "W".repeat(40);
    for index in 0..super::USER_FREQUENCIES {
        for command in [
            UserFrequencyCommand::Add(Band::Com),
            UserFrequencyCommand::Name(index, name.clone()),
            UserFrequencyCommand::Tune(index, 136_975),
        ] {
            assert_eq!(ask(&mut flier, RadioCommand::User(command)), Ok(()));
        }
    }
    let copy = postcard::to_allocvec(&flier.suite).unwrap();
    assert!(copy.len() < 16 * 1024, "{} bytes", copy.len());
}

#[test]
fn a_stuck_key_or_a_dead_transmitter_sends_nothing() {
    let sends = |fault: fn(&mut crate::sensed::Sensed)| {
        let mut flier = level();
        flier.fault = fault;
        flier.fly(0.2);
        flier.suite.sensed.com_transmitting
    };
    assert_eq!(sends(|s| s.com_transmitting = [true; 2]), [true; 2]);
    for (fault, message) in [
        (ComFault::BothKeysStuck, "BOTH PTT STUCK"),
        (ComFault::Transmitter, "TX HARDWARE FAULT"),
    ] {
        assert_eq!(fault.message(), message);
    }
    let stuck = sends(|s| {
        s.com_transmitting = [true; 2];
        s.units.com[0] = Some(ComFault::BothKeysStuck);
    });
    assert_eq!(stuck, [false, true]);
    let dead = sends(|s| {
        s.com_transmitting = [true; 2];
        s.units.com[1] = Some(ComFault::Transmitter);
    });
    assert_eq!(dead, [true, false]);
    // The other pilot's key still works.
    let one = sends(|s| {
        s.com_transmitting = [true; 2];
        s.units.com[0] = Some(ComFault::PilotKeyStuck);
    });
    assert_eq!(one, [true; 2]);
}

#[test]
fn a_failed_receiver_guides_nobody() {
    use crate::demo::LOCALIZER_KHZ;
    let mut flier = level();
    let tune = RadioCommand::Active(TunerId::Nav(0), LOCALIZER_KHZ);
    assert_eq!(ask(&mut flier, tune), Ok(()));
    let glide = |flier: &Flier| {
        let signal = flier.suite.sensed.nav[0].as_ref()?;
        match signal.guidance {
            NavGuidance::Localizer { up_deg, .. } => Some(up_deg.is_some()),
            NavGuidance::Vor { .. } => None,
        }
    };
    flier.fly(0.5);
    assert_eq!(glide(&flier), Some(true));
    flier.fault = |s| s.units.nav[0] = Some(NavFault::GlideslopeNeedsService);
    flier.fly(0.5);
    assert_eq!(glide(&flier), Some(true));
    flier.fault = |s| s.units.nav[0] = Some(NavFault::GlideslopeFailed);
    flier.fly(0.5);
    assert_eq!(glide(&flier), Some(false));
    flier.fault = |s| s.units.nav[0] = Some(NavFault::Failed);
    flier.fly(0.5);
    assert_eq!(glide(&flier), None);
}

#[test]
fn high_sensitivity_picks_a_faint_marker_up() {
    use crate::command::AudioSwitch;
    let mut flier = level();
    flier.fault = |s| s.units.faint_marker = Some(0);
    flier.fly(0.2);
    assert_eq!(flier.suite.sensed.marker, None);
    let high = RadioCommand::Audio(AudioSwitch::MarkerHigh);
    assert_eq!(ask(&mut flier, high), Ok(()));
    flier.fly(0.2);
    assert_eq!(flier.suite.sensed.marker, Some(0));
}

/// Presses the key of the markers at a panel of its own: whether they are selected then, and
/// whether one is heard.
fn press_marker(flier: &mut Flier) -> [bool; 2] {
    press(flier, AudioKey::Marker);
    flier.fly(0.2);
    hears_marker(flier)
}

fn hears_marker(flier: &Flier) -> [bool; 2] {
    let [pilot, ..] = flier.suite.audio_mix().headsets;
    let level = pilot.level(super::AudioSource::Marker);
    [flier.suite.radios.audio.marker_heard, level > 0.0]
}

/// 190-01134-12, "Marker Beacon Receiver": on, muted and deselected.
#[test]
fn the_key_of_the_markers_silences_the_one_that_is_received_and_the_next_is_heard() {
    let mut flier = level();
    assert_eq!(press_marker(&mut flier), [true; 2]);
    assert_eq!(press_marker(&mut flier), [false; 2], "none is received");
    press_marker(&mut flier);
    flier.fault = |s| s.marker = Some(0);
    flier.fly(5.0);
    assert_eq!(hears_marker(&flier), [true; 2]);
    assert_eq!(press_marker(&mut flier), [true, false], "silenced");
    flier.fly(20.0);
    assert_eq!(hears_marker(&flier), [true, false], "for all of it");
    flier.fault = |_| {};
    flier.fly(1.0);
    flier.fault = |s| s.marker = Some(1);
    flier.fly(0.2);
    assert_eq!(hears_marker(&flier), [true; 2], "the next one");
    press_marker(&mut flier);
    assert_eq!(press_marker(&mut flier), [false; 2], "pressed once more");
    assert_eq!(press_marker(&mut flier), [true; 2]);
    press_marker(&mut flier);
    flier.fault = |s| s.marker = Some(2);
    flier.fly(0.2);
    assert_eq!(hears_marker(&flier), [true; 2], "another without a gap");
}

/// 190-02472-00 has the display's button select them and not silence one.
#[test]
fn the_button_of_the_display_selects_the_markers_and_does_not_silence_one() {
    let mut flier = level();
    flier.fault = |s| s.marker = Some(0);
    let button = RadioCommand::Audio(AudioSwitch::Marker);
    for expected in [[true; 2], [false; 2]] {
        assert_eq!(ask(&mut flier, button.clone()), Ok(()));
        flier.fly(0.2);
        assert_eq!(hears_marker(&flier), expected);
    }
    // Silenced at the panel, then deselected and selected again at the display.
    press_marker(&mut flier);
    press_marker(&mut flier);
    for _ in 0..2 {
        assert_eq!(ask(&mut flier, button.clone()), Ok(()));
    }
    flier.fly(0.2);
    assert_eq!(hears_marker(&flier), [true; 2]);
}

#[test]
fn a_frequency_is_written_as_its_band_writes_it() {
    let all: Vec<String> = [118_005, 110_300]
        .into_iter()
        .filter_map(|khz| Some(written(khz, Band::of(khz)?)))
        .collect();
    assert_eq!(all, ["118.005", "110.30"]);
    assert_eq!(Band::of(118_020), None);
}
