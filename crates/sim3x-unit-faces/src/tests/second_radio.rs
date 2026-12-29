//! The screen of the second radio.

mod editor;
mod lines;
mod names;
mod needle;
mod search;
mod timer;

use sim_glass::{Theme, UnitFrame};
use sim3x_lines::{ComChannel, NavChannel, Volume};
use sim3x_second_radio::{Action, Inputs, Key, Layout, Memory, Pair, SecondRadio, Setup, VorInfo};

use super::ink::{Ink, lies_in};
use super::{faces, words};
use crate::second_radio::{PLACE, rect};
use crate::{SECOND_RADIO, UnitFaces};

const STEP_S: f64 = 0.02;

/// A unit that works, with what reaches it.
struct Bench {
    unit: SecondRadio,
    inputs: Inputs,
}

impl Bench {
    fn new() -> Self {
        let com = |khz| ComChannel::new(khz).unwrap();
        let nav = |khz| NavChannel::new(khz).unwrap();
        let half = Volume::new(0.5).unwrap();
        let memory = Memory::new(
            Pair {
                active: com(121_500),
                standby: com(132_800),
            },
            Pair {
                active: nav(112_900),
                standby: nav(109_100),
            },
            half,
            half,
        );
        let mut bench = Self {
            unit: SecondRadio::remembered(memory, Setup::default()),
            inputs: Inputs::default(),
        };
        bench.wait(STEP_S);
        bench
    }

    fn wait(&mut self, for_s: f64) {
        let steps = (for_s / STEP_S).round() as u32;
        for _ in 0..steps {
            self.unit.step(&self.inputs, STEP_S);
        }
    }

    fn act(mut self, actions: &[Action]) -> Self {
        for action in actions {
            self.unit.act(*action).unwrap();
        }
        self.wait(STEP_S);
        self
    }

    fn pressed(self, key: Key) -> Self {
        self.act(&[Action::Down(key), Action::Up(key)])
    }

    fn told(mut self, change: impl FnOnce(&mut Inputs)) -> Self {
        change(&mut self.inputs);
        self.wait(STEP_S);
        self
    }

    fn picture(&self, faces: &mut UnitFaces) -> UnitFrame {
        faces.second_radio(&self.unit.view().unwrap()).unwrap()
    }

    fn ink(&self) -> Ink {
        Ink::of(&self.picture(&mut faces()))
    }
}

/// The page with the settings of the radio for speech.
fn com_settings() -> Bench {
    let turned = [
        Action::Outer(1),
        Action::Down(Key::DoubleKnob),
        Action::Up(Key::DoubleKnob),
    ];
    Bench::new().pressed(Key::Menu).act(&turned)
}

/// The pictures of the album.
pub(super) fn shots(faces: &mut UnitFaces) -> Vec<(&'static str, UnitFrame)> {
    let mut going_off = Bench::new().act(&[Action::Down(Key::SmallKnob)]);
    going_off.wait(1.0);
    let failed = |inputs: &mut Inputs| {
        inputs.com_failed = true;
        inputs.nav_failed = true;
    };
    let nav_in_use = Bench::new().pressed(Key::DoubleKnob);
    let shown = [
        ("second_radio", Bench::new()),
        ("second_radio_turned", Bench::new().act(&[Action::Inner(3)])),
        ("second_radio_nav", nav_in_use),
        ("second_radio_volume", Bench::new().act(&[Action::Small(4)])),
        (
            "second_radio_sends",
            Bench::new().told(|inputs| inputs.talk[0] = true),
        ),
        ("second_radio_failed", Bench::new().told(failed)),
        ("second_radio_knob_held", going_off),
        ("second_radio_menu", Bench::new().pressed(Key::Menu)),
        ("second_radio_com_settings", com_settings()),
    ];
    let mut shots: Vec<_> = shown
        .into_iter()
        .chain(search::shots())
        .chain(lines::shots())
        .chain(names::shots())
        .chain(editor::shots())
        .chain(timer::shots())
        .chain(needle::shots())
        .map(|(name, bench)| (name, bench.picture(faces)))
        .collect();
    shots.push(("second_radio_starts", starts(faces)));
    shots
}

/// A unit that has its supply back after a while without.
fn starting() -> Bench {
    let mut bench = Bench::new().told(|inputs| inputs.is_fed = false);
    bench.wait(1.0);
    assert_eq!(bench.unit.view(), None, "without a supply it is dark");
    assert_eq!(bench.unit.start_picture(), None);
    bench.told(|inputs| inputs.is_fed = true)
}

fn starts(faces: &mut UnitFaces) -> UnitFrame {
    let picture = starting().unit.start_picture().unwrap();
    faces.second_radio_starts(picture).unwrap()
}

/// The windows stand where the unit has them, in the middle of the screen of the aircraft.
#[test]
fn each_frequency_stands_in_its_own_window() {
    let bench = Bench::new();
    assert_eq!(bench.picture(&mut faces()).size, SECOND_RADIO);
    let ink = bench.ink();
    let layout = Layout::of(false);
    let windows = [
        ("121.500", layout.com_active, Theme::GREEN),
        ("132.800", layout.com_standby, Theme::CYAN),
        ("112.90", layout.nav_active.unwrap(), Theme::GREEN),
        ("109.10", layout.nav_lower.unwrap(), Theme::WHITE),
    ];
    for (text, window, colour) in windows {
        let word = ink.word(text);
        let window = rect(window);
        let window = sim_glass::Rect::new(window.x, window.y + PLACE.y, window.w, window.h);
        assert!(lies_in(word.over, window), "{text}: {:?}", word.over);
        assert_eq!(word.colour, colour, "{text}");
    }
    let [active, standby] = ["121.500", "132.800"].map(|text| ink.word(text).over.h);
    assert!(active > standby, "the active one is the larger");
}

/// The unit says what a window looks like, and the picture has it so.
#[test]
fn the_standby_with_the_knob_is_framed_and_filled_once_it_is_turned() {
    let of = |bench: &Bench, text: &str| {
        let ink = bench.ink();
        let word = ink.word(text).clone();
        let round = |shapes: &[super::ink::Shape]| {
            shapes
                .iter()
                .any(|shape| shape.colour == Theme::CYAN && lies_in(word.over, shape.over))
        };
        (word.colour, round(&ink.strokes), round(&ink.fills))
    };
    let mut bench = Bench::new();
    assert_eq!(of(&bench, "132.800"), (Theme::CYAN, true, false));
    assert_eq!(of(&bench, "109.10"), (Theme::WHITE, false, false));
    bench = bench.act(&[Action::Outer(1)]);
    assert_eq!(of(&bench, "133.800"), (Theme::BLACK, false, true));
    bench = Bench::new().pressed(Key::DoubleKnob);
    assert_eq!(of(&bench, "132.800"), (Theme::WHITE, false, false));
    assert_eq!(of(&bench, "109.10"), (Theme::CYAN, true, false));
}

#[test]
fn a_failed_radio_has_a_red_cross_over_its_windows_alone() {
    let crosses = |bench: &Bench| {
        let ink = bench.ink();
        let red = ink
            .strokes
            .into_iter()
            .filter(|line| line.colour == Theme::RED);
        red.map(|line| line.over.x > 270.0).collect::<Vec<_>>()
    };
    assert_eq!(crosses(&Bench::new()), []);
    let com = Bench::new().told(|inputs| inputs.com_failed = true);
    assert_eq!(crosses(&com), [false; 2]);
    let nav = Bench::new().told(|inputs| inputs.nav_failed = true);
    assert_eq!(crosses(&nav), [true; 2]);
}

/// The wedge is filled as far as the volume goes.
#[test]
fn the_volume_stands_with_its_wedge_while_it_is_turned() {
    let filled = |bench: &Bench| {
        let ink = bench.ink();
        assert!(ink.says("COM VOL"));
        let green = ink.fills.iter().find(|fill| fill.colour == Theme::GREEN);
        green.map_or(0.0, |fill| fill.over.w)
    };
    let quiet = Bench::new().act(&[Action::Small(-10)]);
    let loud = Bench::new().act(&[Action::Small(10)]);
    assert!(filled(&loud) > filled(&quiet) + 5.0);
    assert!(
        !loud.ink().says("132.800"),
        "it has the place of the standby"
    );
}

#[test]
fn the_sign_of_sending_is_in_the_active_window() {
    let bench = Bench::new().told(|inputs| inputs.talk[0] = true);
    let ink = bench.ink();
    let (sign, active) = (ink.word("TX"), ink.word("121.500"));
    assert_eq!(sign.colour, Theme::GREEN);
    assert!(sign.over.right() < active.over.x);
    assert!(!Bench::new().ink().says("TX"));
}

/// Without a signal there are dashes and never a zero.
#[test]
fn a_bearing_that_is_not_known_is_three_dashes() {
    let mut memory = Bench::new().unit.memory();
    memory.vor_info = VorInfo::To;
    let mut bench = Bench::new();
    bench.unit = SecondRadio::remembered(memory, Setup::default());
    bench.wait(STEP_S);
    let ink = bench.ink();
    assert_eq!(ink.word("---").colour, Theme::DISABLED);
    assert!(ink.says("TO"));
}

#[test]
fn an_open_page_takes_the_place_of_the_receiver_for_navigation() {
    let bench = Bench::new().pressed(Key::Menu);
    let ink = bench.ink();
    assert!(!ink.says("112.90"));
    for name in [
        "Display", "Setup", "System", "Off", "To", "From", "Home", "Back",
    ] {
        assert!(ink.says(name), "{name}");
    }
    let page = rect(Layout::of(true).page.unwrap());
    assert!(ink.word("Display").over.x >= page.x);
    assert!(ink.word("121.500").over.right() < page.x);
}

#[test]
fn the_settings_say_what_holds() {
    let ink = com_settings().ink();
    for name in [
        "COM Squelch",
        "Auto",
        "COM Spacing",
        "25 kHz",
        "Fixed+Offset",
    ] {
        assert!(ink.says(name), "{name}");
    }
}

/// The start picture has the name that the display starts with, and nothing of a value.
#[test]
fn a_unit_that_starts_shows_no_frequency() {
    assert_eq!(words(&starts(&mut faces())), ["SIM3X"]);
}
