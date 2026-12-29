use std::fmt::Debug;

use cockpit_link::Control;
use sim3x_avionics::command::AudioSwitch;

use super::super::audio::{self, AudioKey};
use super::super::{LINES, mode};
use super::*;

/// The key beside `lamp`, if there is one.
fn key_beside<L: Copy + PartialEq + Debug>(fitted: &[FittedLamp<L>], lamp: L) -> Option<Key> {
    let of_lamp = fitted.iter().filter(|it| it.lamp() == lamp);
    let keys: Vec<Option<Key>> = of_lamp.map(FittedLamp::key).collect();
    let [key] = keys[..] else {
        panic!("{lamp:?}: {keys:?}");
    };
    key
}

/// A lamp shows what the key beside it selects.
#[test]
fn each_lamp_has_the_name_of_the_key_that_selects_what_it_shows() {
    for beside in MODE_LAMPS {
        let part = key_beside(&MODE_CONTROLLER_LAMPS, beside).unwrap();
        let is_it = |line: &&super::super::Line| line.1 == Control::Key(part);
        let line = LINES.iter().find(is_it).unwrap();
        // The key of the yaw damper is there without anything to work.
        let expected = mode(beside).filter(|_| beside != AfcsKey::YawDamper);
        assert_eq!(line.4, expected, "{beside:?}");
    }
}

#[test]
fn each_lamp_of_the_audio_panel_shows_what_the_key_beside_it_selects() {
    for lamp in AUDIO_LAMPS {
        let selects = match lamp {
            AudioLamp::Microphone(n) => Some(AudioKey::Talk(n)),
            AudioLamp::Radio(id) => Some(AudioKey::Hear(id)),
            AudioLamp::Speaker => Some(AudioKey::Switch(AudioSwitch::Speaker)),
            AudioLamp::Intercom(seat) => Some(AudioKey::Switch(AudioSwitch::OnIntercom(seat))),
            AudioLamp::Recording => Some(AudioKey::Play),
            AudioLamp::Telephone => Some(AudioKey::Switch(AudioSwitch::Telephone)),
            AudioLamp::Music(0) => Some(AudioKey::Switch(AudioSwitch::Music1)),
            AudioLamp::Music(_) => Some(AudioKey::Switch(AudioSwitch::Music2)),
            AudioLamp::Auxiliary | AudioLamp::Squelch => None,
            AudioLamp::Marker(_) => {
                assert_eq!(key_beside(&AUDIO_PANEL_LAMPS, lamp), None);
                continue;
            }
        };
        let part = key_beside(&AUDIO_PANEL_LAMPS, lamp).unwrap();
        let line = audio::LINES
            .iter()
            .find(|line| line.0 == Control::Key(part));
        assert_eq!(line.unwrap().3, selects, "{lamp:?}");
    }
    // The key of the markers alone has none.
    let keys = audio::LINES.iter().filter_map(|line| match line.0 {
        Control::Key(part) => Some(part),
        _ => None,
    });
    let has_lamp = |part: &Key| {
        let mut keys = AUDIO_PANEL_LAMPS.iter().map(FittedLamp::key);
        keys.any(|key| key == Some(*part))
    };
    let without: Vec<Key> = keys.filter(|part| !has_lamp(part)).collect();
    assert_eq!(without, [Key::Marker]);
}
