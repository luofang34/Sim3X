//! The order in which sounds are heard.

use std::vec;
use std::vec::Vec;

use sim3x_avionics::suite::alerts::{Away, Sound, WhereTo};

use super::left;
use crate::{Bank, Held, LetGo, Levels, Mixer, Order};

/// Low, so that a test makes its voices quickly.
const RATE_HZ: u32 = 8_000;

fn mixer() -> Mixer {
    Mixer::new(Bank::full(RATE_HZ))
}

/// What is heard, one after another, in `seconds`.
fn heard(mixer: &mut Mixer, seconds: f64) -> Vec<Sound> {
    let mut sounds: Vec<Option<Sound>> = vec![mixer.heard()];
    for _ in 0..(seconds * f64::from(RATE_HZ)) as usize {
        left(mixer);
        if sounds.last() != Some(&mixer.heard()) {
            sounds.push(mixer.heard());
        }
    }
    sounds.into_iter().flatten().collect()
}

#[test]
fn sounds_are_heard_one_after_another_in_the_order_they_came() {
    let mut mixer = mixer();
    let queued = [Sound::Altitude, Sound::VerticalTrack, Sound::Minimums];
    for sound in queued {
        mixer.obey(Order::Play(sound));
    }
    assert_eq!(heard(&mut mixer, 8.0), queued);
}

#[test]
fn the_same_sound_twice_is_heard_twice() {
    let mut mixer = mixer();
    mixer.obey(Order::Play(Sound::Traffic));
    mixer.obey(Order::Play(Sound::Traffic));
    assert_eq!(heard(&mut mixer, 4.0), [Sound::Traffic, Sound::Traffic]);
}

#[test]
fn the_most_urgent_of_those_that_wait_comes_first() {
    let mut mixer = mixer();
    mixer.obey(Order::Play(Sound::Altitude));
    assert_eq!(heard(&mut mixer, 0.1), [Sound::Altitude]);
    for sound in [Sound::Chime, Sound::Minimums, Sound::CautionTerrain] {
        mixer.obey(Order::Play(sound));
    }
    let after = [
        Sound::Altitude,
        Sound::CautionTerrain,
        Sound::Minimums,
        Sound::Chime,
    ];
    assert_eq!(heard(&mut mixer, 10.0), after);
}

/// The caution of the ground ahead, the call of a height, the caution of a sink: so the public
/// order of terrain alerts has them.
#[test]
fn the_caution_of_a_sink_waits_for_the_call_of_a_height() {
    let mut mixer = mixer();
    mixer.obey(Order::Play(Sound::Altitude));
    assert_eq!(heard(&mut mixer, 0.1), [Sound::Altitude]);
    let queued = [
        Sound::FiveHundred,
        Sound::CautionSinkRate,
        Sound::CautionTerrain,
    ];
    for sound in queued {
        mixer.obey(Order::Play(sound));
    }
    let after = [
        Sound::Altitude,
        Sound::CautionTerrain,
        Sound::FiveHundred,
        Sound::CautionSinkRate,
    ];
    assert_eq!(heard(&mut mixer, 12.0), after);
}

#[test]
fn a_glide_is_named_before_the_airport_it_goes_to() {
    let mut mixer = mixer();
    let where_to = WhereTo {
        hour: 2,
        away: Away::HalfMiles(14),
    };
    let queued = [
        Sound::GlideActive,
        Sound::AirportAt(where_to),
        Sound::EngagingAutopilot,
    ];
    for sound in queued {
        mixer.obey(Order::Play(sound));
    }
    assert_eq!(heard(&mut mixer, 10.0), queued);
}

#[test]
fn a_terrain_warning_cuts_short_what_is_less_urgent() {
    let mut mixer = mixer();
    mixer.obey(Order::Play(Sound::CautionTerrainAhead));
    heard(&mut mixer, 0.3);
    mixer.obey(Order::Play(Sound::TerrainPullUp));
    let within = (0.05 * f64::from(RATE_HZ)) as usize;
    let began = (0..within).position(|_| {
        left(&mut mixer);
        mixer.heard() == Some(Sound::TerrainPullUp)
    });
    assert!(began.is_some(), "the caution was finished first");
    // What was cut short is not begun again.
    assert_eq!(heard(&mut mixer, 6.0), [Sound::TerrainPullUp]);
}

#[test]
fn a_terrain_warning_does_not_cut_another_one() {
    let mut mixer = mixer();
    mixer.obey(Order::Play(Sound::TerrainPullUp));
    heard(&mut mixer, 0.3);
    mixer.obey(Order::Play(Sound::ObstaclePullUp));
    let both = [Sound::TerrainPullUp, Sound::ObstaclePullUp];
    assert_eq!(heard(&mut mixer, 8.0), both);
}

#[test]
fn it_says_when_no_more_sounds_can_wait() {
    let mut mixer = mixer();
    let mut taken = 0;
    while mixer.has_room() {
        mixer.obey(Order::Play(Sound::Chime));
        taken += 1;
    }
    // As many as the avionics keep fit at least twice.
    assert!(taken >= 32, "{taken}");
    let heard = heard(&mut mixer, 40.0);
    assert_eq!(heard.len(), taken);
}

#[test]
fn held_tones_sink_under_a_voice_and_come_back() {
    let mut mixer = mixer();
    let loudest = |mixer: &mut Mixer, seconds: f64| {
        let mut most = 0.0_f32;
        for index in 0..(seconds * f64::from(RATE_HZ)) as usize {
            if index % 100 == 0 {
                mixer.obey(Order::Hold(Held {
                    disconnect: Some(LetGo::ByItself),
                    ..Held::default()
                }));
            }
            most = most.max(left(mixer).abs());
        }
        most
    };
    // A sound the bank has nothing of leaves only the tone to be measured.
    let mut silent = Mixer::new(Bank::empty(RATE_HZ));
    let alone = loudest(&mut silent, 1.0);
    assert!(alone > 0.4, "{alone}");
    mixer.obey(Order::Level(Levels {
        alerts: 1.0,
        messages: 0.0,
    }));
    for _ in 0..4 {
        mixer.obey(Order::Play(Sound::Chime));
    }
    loudest(&mut mixer, 0.2);
    let under = loudest(&mut mixer, 0.4);
    assert!(under < 0.5 * alone, "{under} of {alone}");
    loudest(&mut mixer, 4.0);
    assert!(loudest(&mut mixer, 1.0) > 0.9 * alone);
}

#[test]
fn volumes_scale_the_alerts_and_the_messages() {
    let loudest = |sound, levels| {
        let mut mixer = mixer();
        mixer.obey(Order::Level(levels));
        mixer.obey(Order::Play(sound));
        (0..RATE_HZ).fold(0.0_f32, |most, _| most.max(left(&mut mixer).abs()))
    };
    let whole = Levels::default();
    let no_messages = Levels {
        messages: 0.0,
        ..whole
    };
    assert!(loudest(Sound::Chime, whole) > 0.3);
    assert_eq!(loudest(Sound::Chime, no_messages), 0.0);
    let half = Levels {
        alerts: 0.5,
        ..no_messages
    };
    let (loud, softer) = (
        loudest(Sound::Traffic, whole),
        loudest(Sound::Traffic, half),
    );
    assert!((softer / loud - 0.5).abs() < 0.01, "{softer} of {loud}");
}

#[test]
fn every_sound_is_heard_to_its_end() {
    for sound in crate::bank::ALL {
        let mut mixer = mixer();
        mixer.obey(Order::Play(sound));
        assert_eq!(heard(&mut mixer, 6.0), [sound]);
    }
}
