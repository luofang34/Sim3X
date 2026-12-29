//! Who hears whom at a panel that has a key for each place on the intercom.

use super::super::{AudioKey, AudioMix, AudioSource, Isolation, Seat};
use super::*;
use crate::aircraft::AudioPanelKind;
use crate::command::RadioCommand::{Audio, Hear, Intercom, Isolate};

use AudioSource::{Alerts, Com, Marker, Nav, Voice};
use Seat::{Copilot, Passengers, Pilot};

const SEATS: [Seat; 3] = [Pilot, Copilot, Passengers];

/// With a panel that has keys of its own, and both kinds of stations selected besides a radio.
fn with_keys() -> Flier {
    let mut flier = level();
    flier.suite.aircraft.fitted.audio_panel = AudioPanelKind::OwnKeys;
    for command in [Hear(TunerId::Nav(0), true), Audio(AudioSwitch::Marker)] {
        ask(&mut flier, command).unwrap();
    }
    flier
}

/// Presses the keys of the places that are not yet as in `on`.
fn take_places(flier: &mut Flier, on: [bool; 3]) {
    for (seat, on) in SEATS.into_iter().zip(on) {
        if flier.suite.radios.audio.is_on_intercom(seat) != on {
            press(flier, AudioKey::Intercom(seat));
        }
    }
}

/// The voices in each headset.
fn voices(mix: &AudioMix) -> [Vec<Seat>; 3] {
    mix.headsets.each_ref().map(|headset| {
        let speaking = |seat: &Seat| headset.level(Voice(*seat)) > 0.0;
        SEATS.into_iter().filter(speaking).collect()
    })
}

/// One of the modes of 190-01134-12, "Intercom Modes".
struct Mode {
    /// Whose keys are lit, of the pilot, the copilot and the passengers.
    on: [bool; 3],
    /// Whom each of them hears.
    voices: [&'static [Seat]; 3],
    /// Who hears the audio of the aircraft.
    radios: [bool; 3],
}

/// All of them.
const MODES: [Mode; 8] = [
    Mode {
        on: [true, true, true],
        voices: [&[Copilot, Passengers], &[Pilot, Passengers], &SEATS],
        radios: [true, true, true],
    },
    Mode {
        on: [false, true, true],
        voices: [&[], &[Passengers], &[Copilot, Passengers]],
        radios: [true, true, true],
    },
    Mode {
        on: [true, true, false],
        voices: [&[Copilot], &[Pilot], &[Passengers]],
        radios: [true, true, false],
    },
    Mode {
        on: [true, false, true],
        voices: [&[Passengers], &[], &[Pilot, Passengers]],
        radios: [true, false, true],
    },
    Mode {
        on: [false, false, false],
        voices: [&[], &[], &[Passengers]],
        radios: [true, false, false],
    },
    Mode {
        on: [false, false, true],
        voices: [&[], &[], &[Passengers]],
        radios: [true, false, true],
    },
    Mode {
        on: [false, true, false],
        voices: [&[], &[], &[Passengers]],
        radios: [true, true, false],
    },
    Mode {
        on: [true, false, false],
        voices: [&[], &[], &[Passengers]],
        radios: [true, false, false],
    },
];

/// What each headset has of `source`, more than nothing.
fn hear(mix: &AudioMix, source: AudioSource) -> [bool; 3] {
    let headsets = mix.headsets.each_ref();
    headsets.map(|headset| headset.level(source) > 0.0)
}

#[test]
fn the_keys_say_who_hears_whom_and_who_hears_the_aircraft() {
    let mut flier = with_keys();
    for mode in MODES {
        let on = mode.on;
        take_places(&mut flier, on);
        let mix = flier.suite.audio_mix();
        assert_eq!(voices(&mix), mode.voices, "{on:?}");
        for source in [Com(0), Nav(0), Marker] {
            assert_eq!(hear(&mix, source), mode.radios, "{source:?}, {on:?}");
        }
        let talks_on = mix.headsets.each_ref().map(|headset| headset.talks_on);
        let copilot = mode.radios[1].then_some(0);
        assert_eq!(talks_on, [Some(0), copilot, None], "{on:?}");
    }
}

/// The same modes in a split, which gives a copilot who is by themselves a radio of their own. Of
/// the passengers in a split only the guide of a sister unit speaks (190-02177-03, section 4.5,
/// "Intercom"): whoever is on it hears the radios that are selected, which then are both.
#[test]
fn in_a_split_the_copilot_has_the_second_radio_in_every_mode() {
    let mut flier = with_keys();
    ask(&mut flier, Audio(AudioSwitch::Split)).unwrap();
    for mode in MODES {
        let (on, [_, crew, behind]) = (mode.on, mode.radios);
        take_places(&mut flier, on);
        let mix = flier.suite.audio_mix();
        assert_eq!(voices(&mix), mode.voices, "{on:?}");
        assert_eq!(hear(&mix, Com(0)), [true, false, behind], "{on:?}");
        assert_eq!(hear(&mix, Com(1)), [false, true, behind], "{on:?}");
        for station in [Nav(0), Marker] {
            assert_eq!(hear(&mix, station), [true, crew, behind], "{on:?}");
        }
        let talks_on = mix.headsets.each_ref().map(|headset| headset.talks_on);
        assert_eq!(talks_on, [Some(0), Some(1), None], "{on:?}");
    }
}

/// The same section: the alerts are for the pilots alone. Of a copilot who is by themselves it says
/// nothing; they are taken to keep them.
#[test]
fn the_pilots_and_nobody_else_hear_the_alerts() {
    let mut flier = with_keys();
    for split in [false, true] {
        for Mode { on, .. } in MODES {
            take_places(&mut flier, on);
            let heard = hear(&flier.suite.audio_mix(), Alerts);
            assert_eq!(heard, [true, true, false], "{on:?}, split: {split}");
        }
        ask(&mut flier, Audio(AudioSwitch::Split)).unwrap();
    }
}

#[test]
fn each_place_has_a_volume_of_its_own() {
    let mut flier = with_keys();
    take_places(&mut flier, [true; 3]);
    for (seat, volume) in [0.2, 0.3, 0.4].into_iter().enumerate() {
        ask(&mut flier, Intercom(seat as u8, volume)).unwrap();
        let mix = flier.suite.audio_mix();
        let other = Voice(SEATS[(seat + 1) % 3]);
        assert_eq!(mix.headsets[seat].level(other), volume);
    }
}

/// A panel is worked by its own keys or at the display, and what the other way would select has
/// no part in it.
#[test]
fn each_kind_of_panel_goes_by_its_own_selection() {
    let changes = |kind, work: fn(&mut Flier)| {
        let mut flier = level();
        flier.suite.aircraft.fitted.audio_panel = kind;
        let before = flier.suite.audio_mix();
        work(&mut flier);
        flier.suite.audio_mix() != before
    };
    let by_key = |flier: &mut Flier| press(flier, AudioKey::Intercom(Copilot));
    let at_display = |flier: &mut Flier| ask(flier, Isolate(Isolation::Pilot)).unwrap();
    assert!(changes(AudioPanelKind::OwnKeys, by_key));
    assert!(!changes(AudioPanelKind::OwnKeys, at_display));
    assert!(changes(AudioPanelKind::Remote, at_display));
    assert!(!changes(AudioPanelKind::Remote, by_key));
}
