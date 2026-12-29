//! What the recorder of the panel keeps, and what is heard of it.

use alloc::vec::Vec;

use super::super::{AudioLamp, AudioSource, MutedBy, Playing};
use super::*;
use crate::aircraft::AudioPanelKind;
use crate::demo::STEP_S;
use crate::sensed::failures::Failure;
use crate::sensed::{Broadcasts, Sensed, Word};

use AudioKey::{Marker, Play, Radio};

/// Somebody who says `figure` is received on the first radio.
fn call(sensed: &mut Sensed, figure: u8) {
    sensed.com_receiving = [true, false];
    sensed.broadcasts = [
        Broadcasts {
            active: [Word::Digit(figure), Word::Pause].to_vec(),
            ..Broadcasts::default()
        },
        Broadcasts::default(),
    ];
}

fn silence(sensed: &mut Sensed) {
    sensed.com_receiving = [false; 2];
    sensed.broadcasts = Default::default();
}

fn first(sensed: &mut Sensed) {
    call(sensed, 1);
}

fn second(sensed: &mut Sensed) {
    call(sensed, 2);
}

/// The same words again.
fn on_the_other_radio(sensed: &mut Sensed) {
    first(sensed);
    sensed.com_receiving.reverse();
    sensed.broadcasts.reverse();
}

/// Somebody whose words are not known.
fn stranger(sensed: &mut Sensed) {
    silence(sensed);
    sensed.com_receiving = [true, false];
}

fn stranger_on_the_other(sensed: &mut Sensed) {
    silence(sensed);
    sensed.com_receiving = [false, true];
}

fn hears(flier: &mut Flier, what: fn(&mut Sensed), seconds: f64) {
    flier.fault = what;
    flier.fly(seconds);
}

/// An aircraft whose panel is of this `kind`, on whose first radio nobody has called yet.
fn with(kind: AudioPanelKind) -> Flier {
    let mut flier = level();
    flier.suite.aircraft.fitted.audio_panel = kind;
    hears(&mut flier, silence, 0.1);
    flier
}

/// One that has received the first message for two seconds and then the second for one.
fn called_twice(kind: AudioPanelKind) -> Flier {
    let mut flier = with(kind);
    for (what, seconds) in [(first as fn(&mut Sensed), 2.0), (second, 1.0)] {
        hears(&mut flier, what, seconds);
        hears(&mut flier, silence, 0.5);
    }
    flier
}

fn playing(flier: &Flier) -> Option<&Playing> {
    flier.suite.radios.audio.recorder.playing.as_ref()
}

/// The figure that is heard once more.
fn figure(flier: &Flier) -> Option<u8> {
    match playing(flier)?.words.first() {
        Some(Word::Digit(figure)) => Some(*figure),
        _ => None,
    }
}

fn beeps(flier: &Flier) -> u32 {
    flier.suite.radios.audio.recorder.beeps
}

/// Seconds from now to the end of what is played.
fn left_s(flier: &Flier) -> f64 {
    playing(flier).unwrap().until_s - flier.suite.sensed.uptime_s
}

/// 190-01134-12, "Clearance Recorder and Player", and 190-02472-00, "PLAY BUTTON", which adds the
/// beeps.
#[test]
fn it_plays_the_last_reception_and_with_each_further_press_the_one_before() {
    for kind in [AudioPanelKind::OwnKeys, AudioPanelKind::Remote] {
        let mut flier = called_twice(kind);
        for (press_after_s, heard, lasts_s) in [(0.0, Some(2), 1.0), (0.4, Some(1), 2.0)] {
            flier.fly(press_after_s);
            press(&mut flier, Play);
            assert_eq!(figure(&flier), heard, "{kind:?}");
            assert!((left_s(&flier) - lasts_s).abs() < 2.0 * STEP_S);
        }
        assert_eq!(beeps(&flier), 0);
        press(&mut flier, Play);
        assert_eq!((figure(&flier), beeps(&flier)), (None, 1), "nothing older");
        press(&mut flier, Play);
        assert_eq!(figure(&flier), Some(2), "it begins with the last again");
        flier.fly(1.1);
        assert_eq!(figure(&flier), None, "it has come to its end");
        ask(&mut flier, RadioCommand::PlayBack).unwrap();
        assert_eq!((figure(&flier), beeps(&flier)), (Some(2), 1));
    }
}

/// What is heard is at the place where it was, however long ago that is.
#[test]
fn it_is_heard_as_many_seconds_later_as_it_began() {
    let mut flier = with(AudioPanelKind::OwnKeys);
    let began_s = flier.suite.sensed.uptime_s;
    hears(&mut flier, first, 2.0);
    hears(&mut flier, silence, 7.0);
    press(&mut flier, Play);
    let late_s = flier.suite.sensed.uptime_s - began_s;
    assert!((playing(&flier).unwrap().late_s - late_s).abs() < 1.5 * STEP_S);
}

/// The two guides give the time that is held: 2.5 minutes and about 60 seconds. The oldest is
/// recorded over.
#[test]
fn it_holds_as_much_as_its_panel_does_and_records_over_the_oldest() {
    for (kind, holds_s) in [
        (AudioPanelKind::OwnKeys, 150.0),
        (AudioPanelKind::Remote, 60.0),
    ] {
        let mut flier = with(kind);
        hears(&mut flier, first, holds_s + 30.0);
        press(&mut flier, Play);
        assert!((left_s(&flier) - holds_s).abs() < 2.0 * STEP_S, "{kind:?}");
        hears(&mut flier, silence, 1.0);
        hears(&mut flier, second, holds_s - 20.0);
        hears(&mut flier, silence, holds_s);
        for (heard, lasts_s) in [(2, holds_s - 20.0), (1, 20.0)] {
            press(&mut flier, Play);
            assert_eq!(figure(&flier), Some(heard), "{kind:?}");
            assert!((left_s(&flier) - lasts_s).abs() < 3.0 * STEP_S, "{kind:?}");
        }
        hears(&mut flier, second, 20.1);
        hears(&mut flier, silence, holds_s);
        let heard = (0..3).map(|_| {
            press(&mut flier, Play);
            figure(&flier)
        });
        assert_eq!(heard.collect::<Vec<_>>(), [Some(2), Some(2), None]);
    }
}

/// 190-01134-12, "Clearance Recorder and Player": the oldest is recorded over when the time is full,
/// and not for the number of those that called since.
#[test]
fn many_short_calls_leave_the_first_on_it_while_there_is_time() {
    let mut flier = with(AudioPanelKind::OwnKeys);
    for nth in 0..=20 {
        hears(&mut flier, if nth == 0 { first } else { second }, 2.0);
        hears(&mut flier, silence, 1.0);
    }
    for _ in 0..20 {
        press(&mut flier, Play);
        assert_eq!(figure(&flier), Some(2));
    }
    press(&mut flier, Play);
    assert_eq!((figure(&flier), beeps(&flier)), (Some(1), 0));
}

/// Both guides: of the radio that is selected to talk on.
#[test]
fn only_the_radio_that_is_talked_on_is_recorded() {
    let mut flier = with(AudioPanelKind::OwnKeys);
    press(&mut flier, Radio(TunerId::Com(1)));
    hears(&mut flier, on_the_other_radio, 1.0);
    press(&mut flier, Play);
    assert_eq!((figure(&flier), beeps(&flier)), (None, 1));
    press(&mut flier, AudioKey::Microphone(1));
    flier.fly(1.0);
    hears(&mut flier, silence, 0.1);
    press(&mut flier, Play);
    assert_eq!(figure(&flier), Some(1));
}

/// 190-01134-12, "Clearance Recorder and Player". The other panel's guide says nothing of it.
#[test]
fn a_call_ends_what_a_panel_with_keys_of_its_own_plays() {
    for (kind, goes_on) in [
        (AudioPanelKind::OwnKeys, false),
        (AudioPanelKind::Remote, true),
    ] {
        for who in [first, stranger, stranger_on_the_other] {
            let mut flier = called_twice(kind);
            ask(&mut flier, RadioCommand::Hear(TunerId::Com(1), true)).unwrap();
            press(&mut flier, Play);
            hears(&mut flier, silence, 0.3);
            assert_eq!(figure(&flier), Some(2));
            hears(&mut flier, who, 0.1);
            assert_eq!(figure(&flier).is_some(), goes_on, "{kind:?}");
        }
    }
    // One on a radio that nobody listens to is none.
    let mut flier = called_twice(AudioPanelKind::OwnKeys);
    press(&mut flier, Play);
    hears(&mut flier, stranger_on_the_other, 0.1);
    assert_eq!(figure(&flier), Some(2));
}

/// Who asks for the recording while somebody is received hears it: no call comes in then.
#[test]
fn it_plays_what_is_still_being_received() {
    let mut flier = with(AudioPanelKind::OwnKeys);
    hears(&mut flier, first, 2.0);
    press(&mut flier, Play);
    flier.fly(1.0);
    assert_eq!(figure(&flier), Some(1));
    flier.fly(1.1);
    assert_eq!(figure(&flier), None);
}

/// 190-01134-12, "Controls" and "Clearance Recorder and Player": the key that silences the markers
/// ends it too, and has done with it then.
#[test]
fn the_key_of_the_markers_ends_what_is_played() {
    let mut flier = called_twice(AudioPanelKind::OwnKeys);
    press(&mut flier, Play);
    press(&mut flier, Marker);
    assert_eq!(playing(&flier), None);
    assert!(!flier.suite.radios.audio.marker_heard);
    press(&mut flier, Marker);
    assert!(flier.suite.radios.audio.marker_heard);
    press(&mut flier, Play);
    assert_eq!(figure(&flier), Some(2), "the last again");
}

/// The same section.
#[test]
fn nothing_is_left_of_it_once_the_panel_was_without_power() {
    let mut flier = called_twice(AudioPanelKind::OwnKeys);
    press(&mut flier, Play);
    flier.failures.fail(Failure::AudioPanelPower);
    flier.fly(0.1);
    assert_eq!(playing(&flier), None);
    flier.failures.repair(Failure::AudioPanelPower);
    flier.fly(0.1);
    press(&mut flier, Play);
    assert_eq!((figure(&flier), beeps(&flier)), (None, 1));
    let mut flier = called_twice(AudioPanelKind::OwnKeys);
    press(&mut flier, Play);
    let restarted = flier.suite.restarted();
    assert_eq!(restarted.radios.audio.recorder.playing, None);
}

/// A host that takes the flight back has the avionics as they were.
#[test]
fn it_plays_on_in_avionics_that_are_taken_back() {
    let mut flier = called_twice(AudioPanelKind::OwnKeys);
    press(&mut flier, Play);
    flier.fly(0.3);
    let then = flier.suite.clone();
    let left = left_s(&flier);
    hears(&mut flier, first, 1.0);
    assert_eq!(figure(&flier), None);
    flier.suite = then;
    assert_eq!((figure(&flier), left_s(&flier)), (Some(2), left));
    press(&mut flier, Play);
    assert_eq!(figure(&flier), Some(1), "what came later is not on it");
}

/// It is heard in the place of its radio, as loud as that, and the lamp above its key tells that it
/// plays: "Controls" has a lamp lit while its key is selected.
#[test]
fn what_is_played_takes_the_place_of_its_radio() {
    let mut flier = called_twice(AudioPanelKind::OwnKeys);
    let lit = |flier: &Flier| {
        let lamps = flier.suite.audio_lamps();
        lamps.brightness(AudioLamp::Recording) > 0.0
    };
    assert!(!lit(&flier));
    press(&mut flier, Play);
    flier.fly(0.1);
    assert!(lit(&flier));
    let volume = flier.suite.radios.com[0].volume;
    let mix = flier.suite.audio_mix();
    // The passengers' key is dark, so they hear no radio and nothing of one.
    let [pilot, copilot, passengers] = &mix.headsets;
    assert_eq!(passengers.level(AudioSource::Recording), 0.0);
    for headset in [pilot, copilot] {
        let heard = |source| headset.hears.iter().find(|heard| heard.source == source);
        assert_eq!(headset.level(AudioSource::Recording), volume);
        let radio = heard(AudioSource::Com(0)).unwrap();
        assert_eq!(radio.muted, Some(MutedBy::Recording));
    }
    flier.fly(1.0);
    assert!(!lit(&flier));
    let mix = flier.suite.audio_mix();
    assert_eq!(mix.headsets[0].level(AudioSource::Recording), 0.0);
    assert_eq!(mix.headsets[0].level(AudioSource::Com(0)), volume);
}
