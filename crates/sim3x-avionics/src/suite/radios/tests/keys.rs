//! The keys of the panel, pressed for a moment and held.

use super::super::{AudioPanel, HeldKeys, Seat};
use super::*;
use crate::sensed::failures::Failure;

use AudioKey::{Intercom, Marker, Music, Play, Radio, Speaker, Telephone};

/// What is set on the panel, whatever is held in.
fn set(flier: &Flier) -> AudioPanel {
    AudioPanel {
        held: HeldKeys::default(),
        ..flier.suite.radios.audio.clone()
    }
}

/// What a key does to the panel.
type Does = fn(&mut AudioPanel);

/// Each key with what a short press does and what holding it does.
const TWO_USES: [(AudioKey, Does, Does); 9] = [
    (
        Radio(TunerId::Com(0)),
        // It is the radio that is talked on.
        |_| {},
        |panel| panel.monitor_mute ^= true,
    ),
    (
        Radio(TunerId::Com(1)),
        |panel| panel.com_heard = [true; 2],
        |panel| panel.monitor_mute ^= true,
    ),
    (
        Speaker,
        |panel| panel.speaker = true,
        |panel| panel.passenger_address ^= true,
    ),
    (
        Intercom(Seat::Pilot),
        |panel| panel.on_intercom = [false, true, false],
        |panel| {
            panel.radio_3d ^= true;
            panel.intercom_3d ^= true;
        },
    ),
    (
        Intercom(Seat::Copilot),
        // Held three times before, it leaves a passenger there, for whom the key has no use.
        |_| {},
        |panel| panel.copilot_is_passenger ^= true,
    ),
    (
        Intercom(Seat::Passengers),
        |panel| panel.on_intercom = [true; 3],
        |panel| panel.radio_mutes_intercom ^= true,
    ),
    (
        Telephone,
        |panel| panel.telephone_heard = true,
        |panel| panel.telephone_gives_way ^= true,
    ),
    (
        Music(0),
        |panel| panel.music_heard = [true, false],
        |panel| panel.music_gives_way[0] ^= true,
    ),
    (
        Music(1),
        |panel| panel.music_heard = [false, true],
        |panel| panel.music_gives_way[1] ^= true,
    ),
];

/// 190-01134-12, "Features and Operation": a key that is held does its second thing, once, and not
/// the first.
#[test]
fn a_key_does_one_thing_when_it_is_pressed_and_another_when_it_is_held() {
    for (key, pressed, held) in TWO_USES {
        let mut flier = level();
        flier.fly(0.1);
        let mut expected = set(&flier);
        for _ in ["on", "off", "on again"] {
            move_key(&mut flier, key, true);
            flier.fly(1.8);
            assert_eq!(set(&flier), expected, "{key:?}, held for less");
            flier.fly(0.4);
            held(&mut expected);
            assert_eq!(set(&flier), expected, "{key:?}, held");
            flier.fly(5.0);
            move_key(&mut flier, key, false);
            flier.fly(0.1);
            assert_eq!(set(&flier), expected, "{key:?}, let go");
        }
        move_key(&mut flier, key, true);
        flier.fly(0.5);
        assert_eq!(set(&flier), expected, "{key:?}, still in");
        // The radio that is talked on is always heard.
        let refused = key == Radio(TunerId::Com(0));
        let answer = ask(&mut flier, RadioCommand::Key(key, false));
        assert_eq!(answer.is_err(), refused, "{key:?}");
        pressed(&mut expected);
        assert_eq!(set(&flier), expected, "{key:?}, pressed for a moment");
    }
}

#[test]
fn a_key_with_one_use_acts_at_once_and_no_more_for_being_held() {
    let uses: [(AudioKey, Does); 5] = [
        (AudioKey::Microphone(1), |panel| {
            (panel.mic, panel.com_heard) = (1, [false, true]);
        }),
        (Radio(TunerId::Nav(0)), |panel| {
            panel.nav_heard = [true, false];
        }),
        (Marker, |panel| panel.marker_heard = true),
        (Play, |panel| panel.recorder.beeps = 1),
        (AudioKey::Squelch, |panel| panel.manual_squelch = true),
    ];
    for (key, does) in uses {
        let mut flier = level();
        let mut expected = set(&flier);
        does(&mut expected);
        move_key(&mut flier, key, true);
        assert_eq!(set(&flier), expected, "{key:?}, pressed");
        flier.fly(5.0);
        move_key(&mut flier, key, false);
        assert_eq!(set(&flier), expected, "{key:?}, let go");
    }
}

/// In a split nothing can be selected by the keys of the radios (190-01134-12, "Split-COM Mode"),
/// which leaves what they do while they are held.
#[test]
fn a_radio_can_still_be_set_to_give_way_in_a_split() {
    let mut flier = level();
    ask(&mut flier, RadioCommand::Audio(AudioSwitch::Split)).unwrap();
    let before = set(&flier);
    hold(&mut flier, Radio(TunerId::Com(1)), 2.2);
    let expected = AudioPanel {
        monitor_mute: !before.monitor_mute,
        ..before
    };
    assert_eq!(set(&flier), expected);
}

/// The panel sees no key while it has no power, and takes one that is still in for none.
#[test]
fn a_key_that_is_held_is_forgotten_with_the_power() {
    let mut flier = level();
    flier.fly(0.1);
    let before = set(&flier);
    move_key(&mut flier, Telephone, true);
    flier.fly(1.5);
    flier.failures.fail(Failure::AudioPanelPower);
    flier.fly(1.0);
    flier.failures.repair(Failure::AudioPanelPower);
    flier.fly(3.0);
    move_key(&mut flier, Telephone, false);
    assert_eq!(set(&flier), before);
    move_key(&mut flier, Telephone, true);
    flier.suite = flier.suite.restarted();
    flier.fly(3.0);
    move_key(&mut flier, Telephone, false);
    assert_eq!(set(&flier), before);
}
