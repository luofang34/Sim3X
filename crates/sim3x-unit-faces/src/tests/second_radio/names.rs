//! The names of the stations under the frequencies.

use sim3x_lines::Miles;
use sim3x_second_radio::{KnownStation, LABEL, Labels, Named, Text};

use super::*;

fn nav(khz: u32) -> NavChannel {
    NavChannel::new(khz).unwrap()
}

/// `bench` knows a station on each of its four channels, of which those are for navigation.
fn knows(bench: Bench, [active, standby]: [u32; 2]) -> Bench {
    let label = |text| Text::<LABEL>::new(text).unwrap();
    let com = |khz, text| {
        let channel = ComChannel::new(khz).unwrap();
        let label = label(text);
        Some(Named { channel, label })
    };
    let nav = |khz, text| {
        let (channel, label) = (nav(khz), label(text));
        Some(Named { channel, label })
    };
    bench.told(|inputs| {
        inputs.has_position = true;
        inputs.labels = Labels {
            com: [com(121_500, "KWWM TWR"), com(132_800, "KWWMM GND+")],
            nav: [nav(active, "MMW VOR"), nav(standby, "KWWWM LOC+")],
        };
    })
}

fn named() -> Bench {
    knows(Bench::new(), [112_900, 109_100])
}

/// Everything that can stand beside the frequencies at once.
fn crowded() -> Bench {
    let bench = knows(super::needle::monitored(), [117_400, 113_100]);
    bench.told(|inputs| {
        inputs.com_heard = [ComChannel::new(121_500).ok(), None];
        inputs.known = Some(KnownStation {
            channel: nav(117_400),
            distance: Miles::new(123.4).unwrap(),
        });
    })
}

pub(super) fn shots() -> Vec<(&'static str, Bench)> {
    let mut settled = crowded();
    settled.wait(20.0);
    let sends = named().told(|inputs| inputs.talk[0] = true);
    vec![
        ("second_radio_names", named()),
        ("second_radio_names_crowded", crowded()),
        ("second_radio_names_settled", settled),
        ("second_radio_names_nav", named().pressed(Key::DoubleKnob)),
        ("second_radio_names_menu", named().pressed(Key::Menu)),
        ("second_radio_names_sends", sends.pressed(Key::Monitor)),
        (
            "second_radio_names_volume",
            named().act(&[Action::Small(4)]),
        ),
    ]
}

/// Each stands beneath its frequency, ends where that ends and is smaller.
#[test]
fn the_name_of_a_station_stands_beneath_its_frequency() {
    let ink = named().ink();
    let layout = Layout::of(false);
    for (frequency, name, window) in [
        ("121.500", "KWWM TWR", layout.com_active),
        ("132.800", "KWWMM GND+", layout.com_standby),
        ("112.90", "MMW VOR", layout.nav_active.unwrap()),
        ("109.10", "KWWWM LOC+", layout.nav_lower.unwrap()),
    ] {
        let window = rect(window);
        let window = sim_glass::Rect::new(window.x, window.y + PLACE.y, window.w, window.h);
        let (frequency, name) = (ink.word(frequency).over, ink.word(name));
        assert!(lies_in(name.over, window), "{name:?}");
        assert!(name.over.y >= frequency.bottom(), "{name:?}");
        assert!((name.over.right() - frequency.right()).abs() < 0.1);
        assert!(name.over.h < frequency.h);
        assert_eq!(name.colour, Theme::WHITE);
    }
}

/// On the filled window of a frequency that is being turned it can still be read.
#[test]
fn on_a_filled_window_the_name_is_black() {
    let again = named().act(&[Action::Inner(1), Action::Inner(-1)]);
    let word = again.ink().word("KWWMM GND+").clone();
    assert_eq!(word.colour, Theme::BLACK);
}
