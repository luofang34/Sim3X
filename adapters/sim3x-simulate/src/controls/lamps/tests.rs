use std::fmt::Debug;

use sim3x_avionics::command::AudioSwitch;

use super::super::audio::{self, AudioKey};
use super::super::{LINES, mode};
use super::*;

/// The key beside `lamp`, if there is one.
fn key_beside<L: Copy + PartialEq + Debug>(lines: &[Line<L>], lamp: L) -> Option<Part> {
    let of_lamp = lines.iter().filter(|(of, ..)| *of == lamp);
    let names: Vec<Name> = of_lamp.map(|(_, name, _)| *name).collect();
    let [name] = names[..] else {
        panic!("{lamp:?}: {names:?}");
    };
    match name {
        Name::Key(part) => Some(part),
        Name::Own(_) => None,
    }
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
    let has_lamp = |part: &Part| {
        let mut names = AUDIO_PANEL_LAMPS.iter().map(|line| line.1);
        names.any(|name| name == Name::Key(*part))
    };
    let without: Vec<Part> = keys.filter(|part| !has_lamp(part)).collect();
    assert_eq!(without, [Part::Marker]);
}
