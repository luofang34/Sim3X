//! What the crew says to the passengers.

use super::super::{AudioLamp, AudioMix, AudioSource, Heard, Seat};
use super::*;
use crate::aircraft::AudioPanelKind;
use crate::command::RadioCommand::Audio;
use crate::sensed::Sensed;
use crate::sensed::failures::Failure;

use AudioSource::{Alerts, Com, Voice};
use Seat::{Copilot, Passengers, Pilot};

const NOBODY: fn(&mut Sensed) = |_| {};
const PILOT_TALKS: fn(&mut Sensed) = |sensed| sensed.units.talk_keys = [true, false];
const COPILOT_TALKS: fn(&mut Sensed) = |sensed| sensed.units.talk_keys = [false, true];

/// Holds the key of the speaker in for the two seconds of 190-01134-12, "Passenger Address Mode".
fn turn_address(flier: &mut Flier) {
    hold(flier, AudioKey::Speaker, 2.2);
}

fn with_keys() -> Flier {
    let mut flier = level();
    flier.suite.aircraft.fitted.audio_panel = AudioPanelKind::OwnKeys;
    flier
}

fn addressing() -> Flier {
    let mut flier = with_keys();
    turn_address(&mut flier);
    assert!(!flier.suite.radios.audio.speaker);
    flier
}

fn mix_while(flier: &mut Flier, talks: fn(&mut Sensed)) -> AudioMix {
    flier.fault = talks;
    flier.fly(0.1);
    flier.suite.audio_mix()
}

/// The radios that the talk keys of the pilot and the copilot lead to.
fn talk_on(mix: &AudioMix) -> [Option<u8>; 2] {
    let [pilot, copilot, _] = &mix.headsets;
    [pilot.talks_on, copilot.talks_on]
}

/// Whether the passengers have each of the pilots in their headsets, and over the speaker.
fn told(mix: &AudioMix) -> [[bool; 2]; 2] {
    let [_, _, behind] = &mix.headsets;
    [
        [Pilot, Copilot].map(|seat| behind.level(Voice(seat)) > 0.0),
        [Pilot, Copilot].map(|seat| mix.speaker_level(Voice(seat)) > 0.0),
    ]
}

/// The same section. The passengers are off the intercom, and the speaker is not selected.
#[test]
fn the_talk_keys_lead_to_the_passengers_and_to_no_radio() {
    let mut flier = addressing();
    for (talks, who) in [
        (NOBODY, [false; 2]),
        (PILOT_TALKS, [true, false]),
        (COPILOT_TALKS, [false, true]),
    ] {
        let mix = mix_while(&mut flier, talks);
        assert_eq!(talk_on(&mix), [None; 2], "{who:?}");
        assert_eq!(told(&mix), [who; 2]);
        let [pilot, copilot, _] = &mix.headsets;
        for headset in [pilot, copilot] {
            assert!(headset.level(Com(0)) > 0.0, "they still hear the radio");
        }
    }
    turn_address(&mut flier);
    let mix = mix_while(&mut flier, PILOT_TALKS);
    assert_eq!(talk_on(&mix), [Some(0); 2]);
    assert_eq!(told(&mix), [[false; 2]; 2]);
}

/// The same guide, "Split-PA Mode": the pilot goes on with the radio.
#[test]
fn in_a_split_the_copilot_alone_speaks_to_the_passengers() {
    let mut flier = addressing();
    ask(&mut flier, Audio(AudioSwitch::Split)).unwrap();
    for (talks, who) in [(PILOT_TALKS, [false; 2]), (COPILOT_TALKS, [false, true])] {
        let mix = mix_while(&mut flier, talks);
        assert_eq!(talk_on(&mix), [Some(0), None]);
        assert_eq!(told(&mix), [who; 2]);
    }
}

/// Whoever has no radio to talk on is not of the crew here either.
#[test]
fn a_copilot_who_is_a_passenger_is_spoken_to_and_does_not_speak() {
    let mut flier = addressing();
    hold(&mut flier, AudioKey::Intercom(Copilot), 2.2);
    let mix = mix_while(&mut flier, PILOT_TALKS);
    assert!(mix.headsets[1].level(Voice(Pilot)) > 0.0);
    // The other passengers have them on the intercom, as one of themselves.
    assert_eq!(told(&mix), [[true, true], [true, false]]);
    let mix = mix_while(&mut flier, COPILOT_TALKS);
    assert_eq!(told(&mix), [[false, true], [false; 2]]);
    // The split gives them a radio, and with it what the key of the speaker makes of that. Nobody
    // hears themselves.
    ask(&mut flier, Audio(AudioSwitch::Split)).unwrap();
    let mix = mix_while(&mut flier, COPILOT_TALKS);
    assert_eq!(told(&mix), [[false, true]; 2]);
    assert!(mix.headsets[1].level(Voice(Copilot)) == 0.0);
}

/// They hear it once, as loud and from where they have the intercom.
#[test]
fn passengers_on_the_intercom_hear_it_as_the_intercom() {
    let mut flier = with_keys();
    press(&mut flier, AudioKey::Intercom(Passengers));
    hold(&mut flier, AudioKey::Intercom(Pilot), 2.2);
    let voices = |mix: &AudioMix| -> Vec<Heard> {
        let of_pilot = |heard: &&Heard| heard.source == Voice(Pilot);
        mix.headsets[2]
            .hears
            .iter()
            .filter(of_pilot)
            .copied()
            .collect()
    };
    let on_intercom = voices(&mix_while(&mut flier, NOBODY));
    assert_eq!(on_intercom.len(), 1);
    turn_address(&mut flier);
    assert_eq!(voices(&mix_while(&mut flier, PILOT_TALKS)), on_intercom);
    press(&mut flier, AudioKey::Intercom(Passengers));
    assert_eq!(voices(&mix_while(&mut flier, NOBODY)), []);
    assert_eq!(voices(&mix_while(&mut flier, PILOT_TALKS)), on_intercom);
}

/// "Speaker": what is selected falls silent there while a talk key is held, and the alerts do not.
#[test]
fn over_the_speaker_whoever_speaks_is_heard_alone() {
    let mut flier = addressing();
    press(&mut flier, AudioKey::Speaker);
    let levels = |mix: &AudioMix| [Com(0), Voice(Pilot), Alerts].map(|it| mix.speaker_level(it));
    let quiet = levels(&mix_while(&mut flier, NOBODY));
    assert_eq!(quiet, [0.7, 0.0, 0.8]);
    let spoken = levels(&mix_while(&mut flier, PILOT_TALKS));
    assert_eq!(spoken, [0.0, 1.0, 0.8]);
}

/// The lamp of the speaker tells of it, whether that is selected or not.
#[test]
fn the_lamp_of_the_speaker_flashes_faster_than_that_of_a_microphone() {
    let mut flier = addressing();
    for _ in ["not selected", "selected"] {
        let look = |_| {
            flier.fly(0.1);
            let lamps = flier.suite.audio_lamps();
            lamps.lit().any(|lamp| lamp == AudioLamp::Speaker)
        };
        let seen: Vec<bool> = (0..50).map(look).collect();
        let turns = seen.windows(2).filter(|two| two[0] != two[1]).count();
        assert!((22..=26).contains(&turns), "{turns}: {seen:?}");
        press(&mut flier, AudioKey::Speaker);
    }
}

/// Nobody finds the radios cut off as the power comes back.
#[test]
fn it_ends_with_the_power_of_the_panel() {
    let mut flier = addressing();
    flier.failures.fail(Failure::AudioPanelPower);
    flier.fly(1.0);
    flier.failures.repair(Failure::AudioPanelPower);
    let mix = mix_while(&mut flier, PILOT_TALKS);
    assert_eq!(talk_on(&mix), [Some(0); 2]);
    turn_address(&mut flier);
    assert!(flier.suite.radios.audio.passenger_address);
    assert!(!flier.suite.restarted().radios.audio.passenger_address);
}
