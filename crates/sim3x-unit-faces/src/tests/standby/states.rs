//! What it shows while it aligns, lives on its battery, or has lost something.

use sim3x_standby::Horizon;

use super::*;

/// Sec. 1.4.1: a cross and the name for each value that is lost, and nothing of it beneath.
#[test]
fn what_is_lost_is_crossed_out_and_named() {
    let crosses = |ink: &Ink| {
        let red = ink.strokes.iter().filter(|line| line.colour == Theme::RED);
        red.count() / 2
    };
    let ink = seen(|it| it.air = None);
    assert_eq!(crosses(&ink), 2);
    let column = |x: f32| {
        let of = |word: &&Word| (word.over.centre().x - x).abs() < 1.0;
        let letters = ink.words.iter().filter(of).map(|word| &*word.text);
        letters.collect::<String>()
    };
    let columns = [40.0, 92.0, 520.0, 588.0].map(column);
    assert_eq!(columns, ["AIRSPEED", "FAIL", "ALTITUDE", "FAIL"]);
    let ink = seen(|it| it.attitude = None);
    assert_eq!(crosses(&ink), 1);
    let between = Rect::new(132.0, 48.0, 336.0, 390.0);
    assert_eq!(read(&ink, between), "ATTITUDEFAIL");
    assert!(ink.says("081"), "the track is there");
    let ink = seen(|it| it.ground = None);
    assert_eq!(crosses(&ink), 1);
    assert!(!ink.says("121"));
}

/// Fig. 1-3 and 1-4.
#[test]
fn it_says_that_it_aligns() {
    let view = aligning(5.0);
    assert_eq!(view.horizon, Horizon::Levelling);
    let ink = super::ink(&view);
    assert!(ink.word("ALIGNING").over.bottom() < ink.word("KEEP WINGS LEVEL").over.y);
    assert_eq!(at_rest(&ink, AIRSPEED), "108", "the air is there at once");
    let ink = super::ink(&aligning(33.0));
    assert!(ink.says("ALIGNING") && !ink.says("KEEP WINGS LEVEL"));
    assert!(pitch_figures(&ink, true)[0].y < CENTRE.y);
}

/// Sec. 2.1.7.
#[test]
fn the_battery_has_its_charge_and_then_its_time() {
    let cell = |view: &View| {
        let ink = ink(view);
        let part = Rect::new(75.0, 8.0, 48.0, 19.0);
        let cells = |colour: Rgba8| filled(&ink, colour, part).len();
        let words = read(&ink, Rect::new(0.0, 4.0, 74.0, 26.0));
        (words, [Theme::GREEN, Theme::YELLOW, Theme::RED].map(cells))
    };
    let word = |view: &View| cell(view).0;
    assert!(word(&on_battery(30.0, 1.0)).ends_with("99%"));
    assert_eq!(cell(&on_battery(30.0, 1.0)).1, [5, 0, 0]);
    assert_eq!(cell(&on_battery(30.0, 0.3)).1, [0, 2, 0]);
    let (says, cells) = cell(&on_battery(70.0, 0.158));
    assert!(says.ends_with("0:36"), "{says}");
    assert_eq!(cells, [0, 0, 1]);
}

#[test]
fn a_dark_unit_has_no_picture_and_a_lit_one_is_as_light_as_it_says() {
    let mut faces = faces();
    let dark = StandbyDisplay::new(setup(), Memory::default());
    assert_eq!(faces.of_standby(&dark).unwrap(), None);
    let mut inputs = level();
    let shown = faces.of_standby(&unit(&inputs)).unwrap().unwrap();
    assert_eq!(shown.brightness, 1.0);
    inputs.cockpit_light = Some(0.25);
    let shown = faces.of_standby(&unit(&inputs)).unwrap().unwrap();
    assert_eq!(shown.brightness, 0.25);
}
