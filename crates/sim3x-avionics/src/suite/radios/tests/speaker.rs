//! The cabin speaker while somebody talks.

use super::super::AudioSource::{Alerts, Com, Marker, Nav};
use super::super::Heard;
use super::*;
use crate::aircraft::AudioPanelKind;
use crate::command::RadioCommand::{Audio, Hear};
use crate::sensed::Sensed;

/// 190-02177-03, section 4.5, "Speaker": it would come back over the microphone. The guide of a
/// panel that is worked at the display does not say so of that.
#[test]
fn the_speaker_gives_the_alerts_alone_while_a_talk_key_is_held() {
    let quiet: fn(&mut Sensed) = |_| {};
    let talks: [fn(&mut Sensed); 3] = [
        |s| s.com_transmitting = [true, false],
        |s| s.com_transmitting = [false, true],
        // It is held for so long that the radio no longer goes by it.
        |s| s.units.com = [Some(ComFault::PilotKeyStuck), None],
    ];
    let all = [Com(0), Nav(0), Marker, Alerts];
    for (kind, while_talking) in [
        (AudioPanelKind::OwnKeys, [0.0, 0.0, 0.0, 0.8]),
        (AudioPanelKind::Remote, [0.7, 0.7, 0.7, 0.8]),
    ] {
        let mut flier = level();
        flier.suite.aircraft.fitted.audio_panel = kind;
        for command in [
            Audio(AudioSwitch::Speaker),
            Audio(AudioSwitch::Marker),
            Hear(TunerId::Nav(0), true),
        ] {
            ask(&mut flier, command).unwrap();
        }
        let mut hears = |fault| {
            flier.fault = fault;
            flier.fly(0.1);
            let mix = flier.suite.audio_mix();
            let headset = all.map(|source| mix.headsets[0].level(source));
            assert_eq!(headset, [0.7, 0.7, 0.7, 0.8], "{kind:?}");
            all.map(|source| mix.speaker_level(source))
        };
        for talk in talks {
            assert_eq!(hears(quiet), [0.7, 0.7, 0.7, 0.8], "{kind:?}");
            assert_eq!(hears(talk), while_talking, "{kind:?}");
        }
    }
}

/// Everybody hears it from where it hangs.
#[test]
fn the_speaker_puts_no_radio_to_a_side() {
    let mut flier = level();
    for command in [
        Audio(AudioSwitch::Speaker),
        Audio(AudioSwitch::Radio3d),
        Hear(TunerId::Com(1), true),
    ] {
        ask(&mut flier, command).unwrap();
    }
    let mix = flier.suite.audio_mix();
    let sides = |hears: &[Heard]| {
        hears
            .iter()
            .filter(|heard| heard.from_deg.is_some())
            .count()
    };
    assert_eq!(sides(&mix.headsets[0].hears), 2);
    assert_eq!(sides(&mix.speaker), 0);
}
