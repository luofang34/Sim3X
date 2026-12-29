//! The lamps of the audio panel.

use alloc::vec::Vec;

use super::super::{AUDIO_LAMPS, AudioKey, AudioLamp, AudioSource, Seat};
use super::*;
use crate::aircraft::AudioPanelKind;
use crate::sensed::failures::Failure;
use crate::suite::Suite;

use AudioLamp::{Intercom, Marker, MarkerAudio, Microphone, Radio, Speaker};

const COM_1: AudioLamp = Radio(TunerId::Com(0));
const COM_2: AudioLamp = Radio(TunerId::Com(1));
const NAV_1: AudioLamp = Radio(TunerId::Nav(0));
const NAV_2: AudioLamp = Radio(TunerId::Nav(1));
const PILOT: AudioLamp = Intercom(Seat::Pilot);
const COPILOT: AudioLamp = Intercom(Seat::Copilot);
const PASSENGERS: AudioLamp = Intercom(Seat::Passengers);

/// Those of a panel on which nothing has been selected yet.
const FIRST: [AudioLamp; 4] = [Microphone(0), COM_1, PILOT, COPILOT];

/// The lamps that are lit, in the order of the panel.
fn lit(flier: &Flier) -> Vec<AudioLamp> {
    flier.suite.audio_lamps().lit().collect()
}

/// Whether `lamp` is lit at each tenth of the next `seconds`.
fn seen(flier: &mut Flier, lamp: AudioLamp, seconds: u32) -> Vec<bool> {
    let look = |_| {
        flier.fly(0.1);
        lit(flier).contains(&lamp)
    };
    (0..seconds * 10).map(look).collect()
}

/// In an aircraft whose avionics come on now.
fn switched_on() -> Flier {
    let mut flier = level();
    flier.suite = Suite::new(flier.suite.aircraft.clone());
    flier.uptime_s = 0.0;
    flier
}

/// Asks for each command in turn, after which these lamps are lit.
fn step_by_step(flier: &mut Flier, steps: &[(RadioCommand, &[AudioLamp])]) {
    for (command, expected) in steps {
        assert_eq!(ask(flier, command.clone()), Ok(()), "{command:?}");
        flier.fly(0.1);
        assert_eq!(lit(flier), *expected, "after {command:?}");
    }
}

/// Presses each key in turn, after which these lamps are lit.
fn key_by_key(flier: &mut Flier, steps: &[(AudioKey, &[AudioLamp])]) {
    for (key, expected) in steps {
        press(flier, *key);
        flier.fly(0.1);
        assert_eq!(lit(flier), *expected, "after {key:?}");
    }
}

/// 190-01134-12, "Features and Operation".
#[test]
fn a_lamp_is_lit_while_what_its_key_selects_is_selected() {
    use RadioCommand::{Audio, Hear, Microphone as Talk};
    const M_1: AudioLamp = Microphone(0);
    const M_2: AudioLamp = Microphone(1);
    let [com_1, com_2] = [0, 1].map(TunerId::Com);
    let [nav_1, nav_2] = [0, 1].map(TunerId::Nav);
    let mut flier = level();
    flier.fly(0.1);
    assert_eq!(lit(&flier), FIRST);
    let all = [M_1, COM_1, NAV_1, NAV_2, Speaker, PILOT, COPILOT];
    let split = [
        M_1, M_2, COM_1, COM_2, NAV_1, NAV_2, Speaker, PILOT, COPILOT,
    ];
    let steps: [(RadioCommand, &[AudioLamp]); 9] = [
        (Hear(com_2, true), &[M_1, COM_1, COM_2, PILOT, COPILOT]),
        (Talk(1), &[M_2, COM_1, COM_2, PILOT, COPILOT]),
        (Hear(com_1, false), &[M_2, COM_2, PILOT, COPILOT]),
        (Talk(0), &[M_1, COM_1, PILOT, COPILOT]),
        (Hear(nav_2, true), &[M_1, COM_1, NAV_2, PILOT, COPILOT]),
        (
            Hear(nav_1, true),
            &[M_1, COM_1, NAV_1, NAV_2, PILOT, COPILOT],
        ),
        (Audio(AudioSwitch::Speaker), &all),
        // The panel does not know the end of it.
        (RadioCommand::PlayBack, &all),
        (Audio(AudioSwitch::Split), &split),
    ];
    step_by_step(&mut flier, &steps);
}

/// The same guide, "Entertainment Inputs": these keys are for what is plugged in.
#[test]
fn a_lamp_is_lit_while_the_telephone_or_the_music_is_selected() {
    use AudioLamp::{Music, Telephone};
    let [tel, music_1, music_2] = [AudioKey::Telephone, AudioKey::Music(0), AudioKey::Music(1)];
    let lit = |of: &[AudioLamp]| {
        let mut lamps = FIRST.to_vec();
        lamps.extend(of);
        lamps
    };
    let steps = [
        (tel, lit(&[Telephone])),
        (music_2, lit(&[Telephone, Music(1)])),
        (music_1, lit(&[Telephone, Music(0), Music(1)])),
        (tel, lit(&[Music(0), Music(1)])),
        (music_1, lit(&[Music(1)])),
        (music_2, lit(&[])),
    ];
    let mut flier = level();
    for (key, lamps) in &steps {
        key_by_key(&mut flier, &[(*key, lamps)]);
    }
}

/// The same guide, "Intercom System": each place on it is taken or not by its own key.
#[test]
fn a_lamp_of_the_intercom_is_lit_while_somebody_is_on_it() {
    let [talks, hears] = [Microphone(0), COM_1];
    let turn = AudioKey::Intercom;
    let steps: [(AudioKey, &[AudioLamp]); 5] = [
        (turn(Seat::Pilot), &[talks, hears, COPILOT]),
        (turn(Seat::Passengers), &[talks, hears, COPILOT, PASSENGERS]),
        (turn(Seat::Copilot), &[talks, hears, PASSENGERS]),
        (turn(Seat::Passengers), &[talks, hears]),
        (turn(Seat::Pilot), &[talks, hears, PILOT]),
    ];
    key_by_key(&mut level(), &steps);
}

/// "Copilot Configured as Crew or Passenger": the key has no use while they are a passenger.
#[test]
fn the_lamp_of_a_copilot_is_dark_while_they_are_a_passenger() {
    let mut flier = level();
    let mut shows = |expected: &[AudioLamp]| {
        hold(&mut flier, AudioKey::Intercom(Seat::Copilot), 2.2);
        assert_eq!(lit(&flier), expected);
    };
    shows(&[Microphone(0), COM_1, PILOT]);
    shows(&FIRST);
}

/// 190-01134-12, "Transmit Indications".
#[test]
fn the_lamp_of_the_microphone_flashes_while_its_radio_transmits() {
    let mut flier = level();
    ask(&mut flier, RadioCommand::Hear(TunerId::Com(1), true)).unwrap();
    assert!(!seen(&mut flier, Microphone(0), 2).contains(&false));
    flier.fault = |sensed| sensed.com_transmitting = [true, false];
    let talking = seen(&mut flier, Microphone(0), 5);
    let turns = talking.windows(2).filter(|two| two[0] != two[1]).count();
    assert!((8..=10).contains(&turns), "{turns}: {talking:?}");
    // Only the key of the microphone tells of it.
    assert!(!seen(&mut flier, COM_1, 2).contains(&false));
    assert!(!seen(&mut flier, Microphone(1), 2).contains(&true));
    flier.fault = |_| ();
    assert!(!seen(&mut flier, Microphone(0), 2).contains(&false));
}

/// It tells of the key and not of the radio, which no longer sends. So says the guide of a sister
/// unit (190-02177-03, section 4.7, "Stuck Microphone"); that of the panel is silent. In a split it
/// is the lamp of the radio that the key leads to.
#[test]
fn the_lamp_of_the_microphone_flashes_for_as_long_as_a_talk_key_is_stuck() {
    let faults = [
        ComFault::PilotKeyStuck,
        ComFault::CopilotKeyStuck,
        ComFault::BothKeysStuck,
    ];
    let mut flier = level();
    ask(&mut flier, RadioCommand::Audio(AudioSwitch::Split)).unwrap();
    for fault in faults {
        flier.failures.fail(Failure::Com(2, fault));
        let lamps = [0, 1].map(|n| seen(&mut flier, Microphone(n), 5));
        assert!(!lamps[0].contains(&false), "{fault:?}");
        let turns = lamps[1].windows(2).filter(|two| two[0] != two[1]).count();
        assert!((8..=10).contains(&turns), "{fault:?}: {turns}");
        flier.failures.repair(Failure::Com(2, fault));
        assert!(!seen(&mut flier, Microphone(1), 2).contains(&false));
    }
    // A radio that does not work for another reason says nothing of a key.
    flier.failures.fail(Failure::Com(2, ComFault::Transmitter));
    assert!(!seen(&mut flier, Microphone(1), 2).contains(&false));
}

/// 190-01134-12, "Marker Beacon Receiver": the lamps tell of a beacon whether it is heard or not.
#[test]
fn the_lamp_of_a_marker_is_lit_for_as_long_as_the_beacon_is_received() {
    let faults: [fn(&mut crate::sensed::Sensed); 3] = [
        |sensed| sensed.marker = Some(0),
        |sensed| sensed.marker = Some(1),
        |sensed| sensed.marker = Some(2),
    ];
    let mut flier = level();
    for is_heard in [false, true] {
        assert_eq!(flier.suite.radios.audio.marker_heard, is_heard);
        let mut selected = FIRST.to_vec();
        selected.extend(is_heard.then_some(MarkerAudio));
        for (beacon, over) in (0..).zip(faults) {
            flier.fault = over;
            for _ in 0..20 {
                flier.fly(0.1);
                let mut expected = selected.clone();
                expected.push(Marker(beacon));
                assert_eq!(lit(&flier), expected);
            }
        }
        flier.fault = |_| ();
        flier.fly(0.1);
        assert_eq!(lit(&flier), selected);
        ask(&mut flier, RadioCommand::Audio(AudioSwitch::Marker)).unwrap();
    }
}

/// The same section: the lamp above the key is lit while the markers are selected, also while the
/// one that is received is silenced.
#[test]
fn the_lamp_above_the_key_of_the_markers_is_lit_until_they_are_deselected() {
    let mut flier = level();
    let mut shows = |expected: &[AudioLamp]| {
        press(&mut flier, AudioKey::Marker);
        for _ in 0..10 {
            flier.fly(0.1);
            let lamps = lit(&flier);
            assert_eq!(lamps.get(FIRST.len()..), Some(expected));
        }
    };
    shows(&[MarkerAudio]);
    shows(&[]);
    shows(&[MarkerAudio]);
    flier.fault = |sensed| sensed.marker = Some(1);
    flier.fly(0.1);
    let mut shows = |expected: &[AudioLamp], is_heard| {
        press(&mut flier, AudioKey::Marker);
        flier.fly(0.1);
        assert_eq!(lit(&flier).get(FIRST.len()..), Some(expected));
        let mix = flier.suite.audio_mix();
        let level = mix.headsets[0].level(AudioSource::Marker);
        assert_eq!(level > 0.0, is_heard);
    };
    shows(&[MarkerAudio, Marker(1)], false);
    shows(&[Marker(1)], false);
    shows(&[MarkerAudio, Marker(1)], true);
}

/// 190-01134-12, "Power-Up".
#[test]
fn every_lamp_is_lit_for_two_seconds_after_the_power_came_on() {
    let mut flier = switched_on();
    let off_and_on = |flier: &mut Flier| {
        flier.failures.fail(Failure::AudioPanelPower);
        flier.fly(1.0);
        assert_eq!(lit(flier), [], "it has no power");
        flier.failures.repair(Failure::AudioPanelPower);
    };
    for _ in 0..2 {
        for _ in 0..19 {
            flier.fly(0.1);
            assert_eq!(lit(&flier), AUDIO_LAMPS);
        }
        flier.fly(0.3);
        assert_eq!(lit(&flier), FIRST);
        flier.fly(5.0);
        assert_eq!(lit(&flier), FIRST);
        off_and_on(&mut flier);
    }
}

#[test]
fn a_panel_that_has_failed_or_is_not_there_has_no_light() {
    for failure in [Failure::AudioPanel, Failure::AudioPanelPower] {
        let mut flier = level();
        flier.fault = |sensed| sensed.marker = Some(1);
        flier.fly(0.1);
        assert_eq!(lit(&flier).len(), FIRST.len() + 1);
        flier.failures.fail(failure);
        flier.fly(0.1);
        assert_eq!(lit(&flier), [], "{failure:?}");
    }
    for (kind, expected) in [
        (AudioPanelKind::None, &[][..]),
        (AudioPanelKind::OwnKeys, &FIRST),
        (AudioPanelKind::Remote, &FIRST),
    ] {
        let mut flier = level();
        flier.suite.aircraft.fitted.audio_panel = kind;
        flier.fly(0.1);
        assert_eq!(lit(&flier), expected, "{kind:?}");
    }
}

/// The units side by side on the panel are as bright as each other.
#[test]
fn they_are_dimmed_by_the_light_in_the_cockpit_like_those_of_the_mode_controller() {
    use crate::suite::afcs::AfcsKey;
    let mut flier = level();
    flier.send(Command::Afcs(AfcsKey::Director));
    for lux in [Some(0.0), Some(30.0), Some(100_000.0), None] {
        flier.suite.sensed.cockpit_lux = lux;
        let here = flier.suite.audio_lamps().brightness(COM_1);
        let there = flier.suite.mode_lamps().brightness(AfcsKey::Director);
        assert!(here > 0.0 && (here - there).abs() < f32::EPSILON, "{lux:?}");
    }
}
