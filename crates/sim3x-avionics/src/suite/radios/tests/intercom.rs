//! Who hears whom at a panel that has a key for each place on the intercom.

use super::super::{AudioMix, AudioSource, Isolation, Seat};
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
            ask(flier, Audio(AudioSwitch::OnIntercom(seat))).unwrap();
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

/// 190-02177-03, section 4.5, "Intercom" and table 4-2.
#[test]
fn those_whose_keys_are_lit_hear_each_other() {
    // Who is on it, and whom the pilot, the copilot and the passengers hear.
    let rows: [([bool; 3], [&[Seat]; 3]); 8] = [
        ([false, false, false], [&[], &[], &[Passengers]]),
        ([true, false, false], [&[], &[], &[Passengers]]),
        ([false, true, false], [&[], &[], &[Passengers]]),
        ([false, false, true], [&[], &[], &[Passengers]]),
        ([true, true, false], [&[Copilot], &[Pilot], &[Passengers]]),
        (
            [false, true, true],
            [&[], &[Passengers], &[Copilot, Passengers]],
        ),
        (
            [true, false, true],
            [&[Passengers], &[], &[Pilot, Passengers]],
        ),
        (
            [true, true, true],
            [&[Copilot, Passengers], &[Pilot, Passengers], &SEATS],
        ),
    ];
    let mut flier = with_keys();
    for (on, expected) in rows {
        take_places(&mut flier, on);
        let mix = flier.suite.audio_mix();
        assert_eq!(voices(&mix), expected, "{on:?}");
        for (seat, headset) in SEATS.iter().zip(&mix.headsets) {
            let has_radios = *seat != Passengers || on[2];
            for source in [Com(0), Nav(0), Marker, Alerts] {
                let heard = headset.level(source) > 0.0;
                assert_eq!(heard, has_radios, "{seat:?}, {source:?}, {on:?}");
            }
        }
        let talks_on = mix.headsets.each_ref().map(|headset| headset.talks_on);
        assert_eq!(talks_on, [Some(0), Some(0), None], "{on:?}");
    }
}

/// The same section: whoever is on it hears the radios that are selected, which in a split are both.
#[test]
fn in_a_split_the_passengers_hear_both_radios_by_their_key() {
    let mut flier = with_keys();
    ask(&mut flier, Audio(AudioSwitch::Split)).unwrap();
    let radios = |flier: &Flier| {
        let levels = |seat: usize| {
            let mix = flier.suite.audio_mix();
            [Com(0), Com(1)].map(|radio| mix.headsets[seat].level(radio) > 0.0)
        };
        [levels(0), levels(1), levels(2)]
    };
    assert_eq!(radios(&flier), [[true, false], [false, true], [false; 2]]);
    take_places(&mut flier, [true; 3]);
    assert_eq!(radios(&flier), [[true, false], [false, true], [true; 2]]);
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
    let changes = |kind, command| {
        let mut flier = level();
        flier.suite.aircraft.fitted.audio_panel = kind;
        let before = flier.suite.audio_mix();
        ask(&mut flier, command).unwrap();
        flier.suite.audio_mix() != before
    };
    let by_key = Audio(AudioSwitch::OnIntercom(Copilot));
    let at_display = Isolate(Isolation::Pilot);
    assert!(changes(AudioPanelKind::OwnKeys, by_key.clone()));
    assert!(!changes(AudioPanelKind::OwnKeys, at_display.clone()));
    assert!(changes(AudioPanelKind::Remote, at_display));
    assert!(!changes(AudioPanelKind::Remote, by_key));
}
