//! The audio panel beside the display: its keys in the cockpit select what the display shows.

use sim_core::ControlWork;
use sim3x_avionics::aircraft::AudioPanelKind;
use sim3x_avionics::sensed::failures::Failure;
use sim3x_avionics::suite::radios::{AudioPanel, AudioSource, Cursor, Seat};

use super::*;

const PRESS: ControlWork = ControlWork::ToDetent(1);
/// The switch of the bus that the avionics live on.
const SWITCH: &str = "elec.avionics";

fn press(bench: &mut Bench, key: &str) {
    for work in [PRESS, ControlWork::Release] {
        assert!(bench.work(&format!("audio_panel.{key}"), work), "{key}");
        fly(bench, 0.1);
    }
}

fn audio(bench: &Bench) -> &AudioPanel {
    &suite(bench).radios.audio
}

/// A key, and what it does to the panel.
type Step = (&'static str, fn(&mut AudioPanel));

/// Its state after each key in turn, from what a new panel has.
#[test]
fn its_keys_select_what_the_display_has_selected() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 0.2);
    let mut expected = AudioPanel::first_of(AudioPanelKind::OwnKeys);
    assert_eq!(*audio(&bench), expected);
    let steps: [Step; 21] = [
        ("hear_com2", |panel| panel.com_heard = [true; 2]),
        ("mic_com2", |panel| panel.mic = 1),
        ("hear_com1", |panel| panel.com_heard = [false, true]),
        // The radio that is talked on is always heard.
        ("hear_com2", |_| {}),
        ("mic_com1", |panel| {
            (panel.mic, panel.com_heard) = (0, [true, false]);
        }),
        ("hear_nav1", |panel| panel.nav_heard = [true, false]),
        ("hear_nav2", |panel| panel.nav_heard = [true; 2]),
        ("hear_nav1", |panel| panel.nav_heard = [false, true]),
        ("marker", |panel| panel.marker_heard = true),
        ("marker", |panel| panel.marker_heard = false),
        ("speaker", |panel| panel.speaker = true),
        ("speaker", |panel| panel.speaker = false),
        ("play", |panel| panel.recorder.beeps = 1),
        ("telephone", |panel| panel.telephone_heard = true),
        ("music1", |panel| panel.music_heard = [true, false]),
        ("music2", |panel| panel.music_heard = [true; 2]),
        ("telephone", |panel| panel.telephone_heard = false),
        ("intercom_passengers", |panel| panel.on_intercom = [true; 3]),
        ("intercom_pilot", |panel| {
            panel.on_intercom = [false, true, true];
        }),
        ("intercom_copilot", |panel| {
            panel.on_intercom = [false, false, true];
        }),
        ("intercom_pilot", |panel| {
            panel.on_intercom = [true, false, true];
        }),
    ];
    for (key, comes_to) in steps {
        press(&mut bench, key);
        comes_to(&mut expected);
        assert_eq!(*audio(&bench), expected, "{key}");
    }
}

/// 190-01134-12, "Split-COM Mode": both keys of the microphones begin it, and either
/// of them alone ends it.
#[test]
fn both_keys_of_the_microphones_at_once_split_the_radios() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 0.2);
    let set = |bench: &Bench| (audio(bench).split, audio(bench).mic);
    let hold = |bench: &mut Bench, keys: &[&str], seconds: f64| {
        for key in keys {
            assert!(bench.work(&format!("audio_panel.{key}"), PRESS), "{key}");
            fly(bench, seconds);
        }
        fly(bench, 0.1);
        for key in keys {
            let let_go = bench.work(&format!("audio_panel.{key}"), ControlWork::Release);
            assert!(let_go, "{key}");
        }
        fly(bench, 0.1);
    };
    let mics = ["mic_com1", "mic_com2"];
    for [first, second] in [mics, [mics[1], mics[0]]] {
        // One after the other, and both between two steps.
        for seconds in [0.1, 0.0] {
            hold(&mut bench, &[first, second], seconds);
            assert!(set(&bench).0, "{first}, then {second}");
            assert_eq!(audio(&bench).com_selected(), [true; 2]);
            press(&mut bench, "hear_nav1");
            assert!(set(&bench).0, "another key leaves it");
            press(&mut bench, "mic_com2");
            assert_eq!(set(&bench), (false, 1));
            press(&mut bench, "mic_com1");
            assert_eq!(set(&bench), (false, 0));
        }
    }
    // One that is held in while the other is pressed again and again leaves it.
    assert!(bench.work("audio_panel.mic_com1", PRESS));
    fly(&mut bench, 0.1);
    for _ in 0..3 {
        press(&mut bench, "mic_com2");
        assert!(set(&bench).0);
    }
    assert!(bench.work("audio_panel.mic_com1", ControlWork::Release));
    fly(&mut bench, 0.1);
    press(&mut bench, "mic_com1");
    // Beside another key each of them does what it always does.
    hold(&mut bench, &["hear_com2", "mic_com2"], 0.1);
    assert_eq!(set(&bench), (false, 1));
}

#[test]
fn the_key_of_the_auxiliary_receiver_moves_and_does_nothing() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 0.2);
    let set = |bench: &Bench| {
        let radios = &suite(bench).radios;
        (radios.audio.clone(), radios.com.clone(), radios.nav.clone())
    };
    let before = set(&bench);
    press(&mut bench, "hear_auxiliary");
    assert_eq!(set(&bench), before);
}

/// What was received and played is taken back with the flight: here that there was nothing to play.
#[test]
fn the_recorder_goes_back_with_the_flight() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 2.0);
    press(&mut bench, "play");
    fly(&mut bench, 1.0);
    assert_eq!(audio(&bench).recorder.beeps, 1);
    bench.rewind(2.0).unwrap();
    assert_eq!(audio(&bench).recorder.beeps, 0);
}

/// 190-01134-12, "Intercom Volume and Squelch" and "Blue-Select Mode", by the two rings and the push
/// of the knob in the cockpit.
#[test]
fn the_knob_sets_volumes_and_who_hears_the_telephone() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 0.2);
    let turn = |bench: &mut Bench, ring: &str, clicks: i32| {
        let ring = format!("audio_panel.{ring}");
        assert!(bench.work(&ring, ControlWork::Turn(clicks)), "{ring}");
        fly(bench, 0.1);
    };
    turn(&mut bench, "audio_large", 4);
    turn(&mut bench, "audio_small", -4);
    let speaker = audio(&bench).volumes.speaker;
    assert!((speaker - 0.8).abs() < 1e-6, "{speaker}");
    press(&mut bench, "audio_push");
    assert_eq!(audio(&bench).cursor, Cursor::Off);
    press(&mut bench, "audio_push");
    press(&mut bench, "intercom_pilot");
    let audio = audio(&bench);
    assert_eq!(audio.distribution.telephone, [false, true, true]);
    assert_eq!(audio.on_intercom, [true, true, false]);
}

/// The panel lives on the same bus as the display.
#[test]
fn without_power_its_keys_do_nothing() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 0.2);
    press(&mut bench, "hear_nav1");
    assert!(bench.work(SWITCH, ControlWork::ToDetent(0)));
    fly(&mut bench, 1.0);
    let before = audio(&bench).clone();
    for key in ["mic_com2", "hear_com2", "hear_nav1", "marker", "speaker"] {
        press(&mut bench, key);
    }
    assert_eq!(*audio(&bench), before);
    assert!(bench.work(SWITCH, ControlWork::ToDetent(1)));
    fly(&mut bench, 1.0);
    assert_eq!(*audio(&bench), before, "it kept what it was set to");
    press(&mut bench, "mic_com2");
    assert_eq!(audio(&bench).mic, 1);
}

/// A panel that has failed leaves the first radio to the pilot, whatever is pressed.
#[test]
fn the_keys_of_a_failed_panel_do_nothing() {
    let mut bench = n642sp(Options::default());
    let failures = &mut deck_mut(&mut bench).installation.failures;
    failures.fail(Failure::AudioPanelPower);
    fly(&mut bench, 0.2);
    press(&mut bench, "mic_com2");
    assert_eq!(
        *audio(&bench),
        AudioPanel::first_of(AudioPanelKind::OwnKeys)
    );
}

/// A key that is held while the flight goes back is not pressed anew by that.
#[test]
fn the_panel_goes_back_with_the_flight() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 1.0);
    assert!(bench.work("audio_panel.hear_nav1", PRESS));
    fly(&mut bench, 3.0);
    bench.rewind(1.0).unwrap();
    let begun = audio(&bench).clone();
    assert_eq!(begun.nav_heard, [true, false]);
    let flown = |bench: &mut Bench| {
        press(bench, "hear_nav2");
        press(bench, "mic_com2");
        fly(bench, 1.0);
        audio(bench).clone()
    };
    let first = flown(&mut bench);
    assert!(first.nav_heard == [true; 2] && first.mic == 1);
    bench.rewind(1.4).unwrap();
    assert_eq!(*audio(&bench), begun);
    assert_eq!(flown(&mut bench), first);
}

/// 190-01134-12, "Passenger Address Mode": two seconds of the speaker's key. The hold goes back with
/// the flight too.
#[test]
fn the_key_of_the_speaker_held_in_has_the_pilot_speak_to_the_passengers() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 1.0);
    let addresses = |bench: &Bench| audio(bench).passenger_address;
    assert!(bench.work("audio_panel.speaker", PRESS));
    fly(&mut bench, 1.7);
    bench.rewind(1.0).unwrap();
    fly(&mut bench, 1.0);
    assert!(!addresses(&bench), "not held for long enough");
    fly(&mut bench, 0.5);
    assert!(addresses(&bench));
    assert!(bench.work("audio_panel.speaker", ControlWork::Release));
    fly(&mut bench, 0.1);
    assert!(addresses(&bench) && !audio(&bench).speaker);
    bench.avionics_mut().unwrap().hold_talk_key(true);
    fly(&mut bench, 0.1);
    let suite = suite(&bench);
    assert_eq!(suite.sensed.com_transmitting, [false; 2]);
    let spoken = suite
        .audio_mix()
        .speaker_level(AudioSource::Voice(Seat::Pilot));
    assert!(spoken > 0.0);
}
