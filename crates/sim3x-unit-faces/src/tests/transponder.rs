//! The screen of the transponder.

use sim_glass::{Theme, UnitFrame};
use sim3x_lines::{
    Code, FlightId, Latitude, Longitude, PositionKind, PositionReport, PressureAltitude,
    ToTransponder, TransponderMode,
};
use sim3x_transponder::{Inputs, Key, Memory, Order, PageSetup, Setup, Transponder};

use super::ink::Ink;
use super::{faces, words};
use crate::{TRANSPONDER, UnitFaces};

mod pages;

/// What all its lines bring at an altitude of so many `feet`.
fn told(feet: f64) -> Inputs {
    let position = PositionReport {
        latitude: Latitude::new(39.0).unwrap(),
        longitude: Longitude::new(-75.5).unwrap(),
        height: None,
        ground_speed: None,
        track: None,
        kind: Some(PositionKind::Differential),
        accuracy: None,
        utc: None,
    };
    Inputs {
        display: Some(ToTransponder {
            pressure_altitude: PressureAltitude::new(feet).ok(),
        }),
        position: Some(position),
        cockpit_light: Some(0.5),
        ..Inputs::only(true)
    }
}

/// A unit that is on, in an aircraft with this name.
fn unit() -> Transponder {
    let setup = Setup {
        pages: PageSetup {
            edits_flight_id: true,
            switches_broadcast: true,
            ..PageSetup::default()
        },
        ..Setup::default()
    };
    let kept = Memory::new(&setup, FlightId::new("TEST12").unwrap());
    let mut unit = Transponder::new(setup, kept);
    unit.step(&told(5_500.0), 0.02);
    unit
}

fn pressed(keys: &[Key]) -> Transponder {
    let mut unit = unit();
    for key in keys {
        unit.work(Order::Key(*key)).unwrap();
    }
    unit
}

fn picture(faces: &mut UnitFaces, unit: &Transponder) -> UnitFrame {
    faces.transponder(&unit.screen().unwrap()).unwrap()
}

/// The pictures of the album.
pub(super) fn shots(faces: &mut UnitFaces) -> Vec<(&'static str, UnitFrame)> {
    let mut answering = pressed(&[Key::Ident]);
    let answered = Inputs {
        has_answered: true,
        ..Inputs::only(true)
    };
    answering.step(&answered, 0.02);
    let coded = |digits: [u8; 4]| pressed(&digits.map(Key::Digit));
    let units = [
        ("transponder", unit()),
        ("transponder_identifies", answering),
        (
            "transponder_entry",
            pressed(&[Key::Digit(4), Key::Digit(2)]),
        ),
        ("transponder_lost_communication", coded([7, 6, 0, 0])),
        ("transponder_emergency", coded([7, 7, 0, 0])),
        (
            "transponder_standby",
            pressed(&[Key::Mode(TransponderMode::Standby)]),
        ),
    ];
    let units = units.into_iter().chain(pages::units());
    units
        .map(|(name, unit)| (name, picture(faces, &unit)))
        .collect()
}

/// 190-01499-00 sec. 2.1: the mode, the code at its right, and the page beside both.
#[test]
fn the_mode_the_code_and_the_page_stand_side_by_side() {
    let frame = picture(&mut faces(), &unit());
    assert_eq!(frame.size, TRANSPONDER);
    let ink = Ink::of(&frame);
    assert_eq!(
        words(&frame),
        ["0", "0", "1", "2", "ALT", "FLIGHT ID", "TEST12"]
    );
    let code: Vec<&str> = ink
        .words
        .iter()
        .skip(1)
        .take(4)
        .map(|word| &*word.text)
        .collect();
    assert_eq!(code, ["1", "2", "0", "0"]);
    let of = |text| ink.word(text).over;
    assert!(of("ALT").right() < of("1").x);
    assert!(of("2").right() < of("TEST12").x);
    assert!(of("1").h > of("TEST12").h && of("TEST12").h > of("ALT").h);
    assert!(of("FLIGHT ID").bottom() < of("TEST12").y);
    assert!(ink.words.iter().all(|word| word.colour == Theme::WHITE));
}

/// Sec. 2.3: figures that are not entered yet are underscored blanks.
#[test]
fn a_place_that_is_not_filled_is_an_underscored_blank() {
    let blanks = |unit: &Transponder| {
        let ink = Ink::of(&picture(&mut faces(), unit));
        let code = ink.words.iter().filter(|word| word.text.len() == 1);
        let lines = ink
            .fills
            .iter()
            .filter(|fill| fill.colour == Theme::WHITE && fill.over.w > 5.0 * fill.over.h);
        (code.count(), lines.count())
    };
    let mut unit = unit();
    assert_eq!(blanks(&unit), (4, 0));
    for (nth, digit) in [4, 2, 7].into_iter().enumerate() {
        unit.work(Order::Key(Key::Digit(digit))).unwrap();
        assert_eq!(blanks(&unit), (nth + 1, 3 - nth));
    }
    unit.work(Order::Key(Key::Digit(1))).unwrap();
    assert_eq!(blanks(&unit), (4, 0));
    let code = Code::from_digits([4, 2, 7, 1]).unwrap();
    assert_eq!(unit.state().unwrap().code, code);
}

/// Sec. 2.2: the word stands in the upper left corner for as long as the pulse is sent.
#[test]
fn the_word_of_the_pulse_goes_with_the_pulse() {
    let mut unit = pressed(&[Key::Ident]);
    let mut faces = faces();
    let ink = Ink::of(&picture(&mut faces, &unit));
    let word = ink.word("IDENT").over;
    assert!(word.right() < 90.0 && word.bottom() < ink.word("ALT").over.y);
    unit.step(&Inputs::only(true), 18.0);
    assert!(!Ink::of(&picture(&mut faces, &unit)).says("IDENT"));
}

#[test]
fn the_sign_of_an_answer_is_lit_as_long_as_the_unit_says() {
    let mut unit = unit();
    let mut faces = faces();
    assert!(!Ink::of(&picture(&mut faces, &unit)).says("R"));
    let answered = Inputs {
        has_answered: true,
        ..Inputs::only(true)
    };
    unit.step(&answered, 0.02);
    assert!(Ink::of(&picture(&mut faces, &unit)).says("R"));
    unit.step(&Inputs::only(true), 1.0);
    assert!(!Ink::of(&picture(&mut faces, &unit)).says("R"));
}

/// Sec. 2.3: the words stand under the code.
#[test]
fn the_codes_that_call_for_help_are_named() {
    let mut faces = faces();
    for (digits, name) in [([7, 6, 0, 0], "LOST COMM"), ([7, 7, 0, 0], "EMERGENCY")] {
        let unit = pressed(&digits.map(Key::Digit));
        let ink = Ink::of(&picture(&mut faces, &unit));
        let code = ink.words.iter().find(|word| word.text == "0").unwrap();
        assert!(ink.word(name).over.y > code.over.bottom());
    }
    let ink = Ink::of(&picture(&mut faces, &unit()));
    assert!(!ink.says("LOST COMM") && !ink.says("EMERGENCY"));
}
