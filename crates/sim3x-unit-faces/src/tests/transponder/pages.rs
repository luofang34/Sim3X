//! The pages at the right: 190-01499-00 Rev. H, sec. 3 and 7.

use sim_glass::Rect;

use super::*;

const UP: Key = Key::Digit(8);
const DOWN: Key = Key::Digit(9);

/// The unit after these keys on the page that is so many below the first of this group.
fn on(group: usize, nth: usize, keys: &[Key]) -> Transponder {
    let there = [vec![Key::Function; group], vec![DOWN; nth], keys.to_vec()];
    pressed(&there.concat())
}

/// The unit that watches over 5,500 feet, so many seconds after it came to `feet`.
fn watching(feet: f64, seconds: f64) -> Transponder {
    let mut unit = on(2, 1, &[Key::Cursor, Key::Enter]);
    unit.step(&told(feet), 0.02);
    unit.step(&told(feet), seconds);
    unit
}

/// The unit without a position and an altitude.
fn cut_off(mut unit: Transponder) -> Transponder {
    unit.step(&Inputs::only(true), 0.02);
    unit
}

fn read(downs: usize) -> Transponder {
    let mut unit = cut_off(on(3, 2, &[]));
    for key in [&[Key::Cursor, Key::Enter][..], &vec![DOWN; downs]].concat() {
        unit.work(Order::Key(key)).unwrap();
    }
    unit
}

/// A unit on each page, and what can be done there, for the album.
pub(super) fn units() -> Vec<(&'static str, Transponder)> {
    let digits = |digits: &[u8]| digits.iter().copied().map(Key::Digit).collect::<Vec<_>>();
    let id = [&[Key::Enter, Key::Enter][..], &digits(&[4, 1, 7, 7, 5])].concat();
    let time = [&[Key::Cursor][..], &digits(&[0, 1, 3])].concat();
    let off = on(0, 1, &[Key::Cursor, Key::Enter]);
    vec![
        ("transponder_page_flight_id_edit", on(0, 0, &[Key::Cursor])),
        (
            "transponder_page_flight_id_clear",
            on(0, 0, &[Key::Cursor, DOWN]),
        ),
        ("transponder_page_flight_id_entry", pressed(&id)),
        ("transponder_page_broadcast", on(0, 1, &[])),
        (
            "transponder_page_broadcast_chosen",
            on(0, 1, &[Key::Cursor]),
        ),
        ("transponder_page_broadcast_off", off),
        ("transponder_page_up_counter", on(1, 0, &[])),
        ("transponder_page_down_counter", on(1, 1, &[])),
        ("transponder_page_down_counter_entry", on(1, 1, &time)),
        ("transponder_page_flight_timer", on(1, 2, &[])),
        ("transponder_page_trip_timer", on(1, 3, &[])),
        ("transponder_page_pressure_altitude", on(2, 0, &[])),
        ("transponder_page_monitor_off", on(2, 1, &[])),
        ("transponder_page_monitor_chosen", on(2, 1, &[Key::Cursor])),
        ("transponder_page_monitor", watching(5_410.0, 0.02)),
        ("transponder_page_leaving", watching(5_100.0, 1.0)),
        ("transponder_page_outside_air", on(2, 2, &[])),
        ("transponder_page_backlight", on(3, 0, &[])),
        (
            "transponder_page_backlight_chosen",
            on(3, 0, &[Key::Cursor, UP]),
        ),
        (
            "transponder_page_contrast",
            on(3, 1, &[Key::Cursor, UP, UP, UP, Key::Enter]),
        ),
        ("transponder_page_messages", cut_off(on(3, 2, &[]))),
        ("transponder_page_message_1", read(0)),
        ("transponder_page_message_2", read(1)),
        ("transponder_page_message_3", read(2)),
        ("transponder_page_position", on(3, 3, &[])),
        (
            "transponder_page_position_source",
            on(3, 3, &[Key::Cursor, Key::Enter]),
        ),
    ]
}

/// What stands on the screen of `unit` at the right of its code, from the top.
fn page(unit: &Transponder) -> Vec<String> {
    let ink = Ink::of(&picture(&mut faces(), unit));
    let mut words: Vec<_> = ink
        .words
        .iter()
        .filter(|word| word.over.x > 300.0)
        .collect();
    words.sort_by(|one, other| {
        let place = |of: Rect| (of.centre().y / 20.0, of.x);
        let [(row, x), (other_row, other_x)] = [place(one.over), place(other.over)];
        row.floor()
            .total_cmp(&other_row.floor())
            .then(x.total_cmp(&other_x))
    });
    words.iter().map(|word| word.text.clone()).collect()
}

/// Sec. 3.1 to 3.4: the name of each page and below it what it shows.
#[test]
fn each_page_has_its_name_and_its_value() {
    let expected: [(Transponder, &[&str]); 15] = [
        (on(0, 0, &[]), &["FLIGHT ID", "TEST12"]),
        (on(0, 0, &[Key::Cursor]), &["FLIGHT ID", "EDIT"]),
        (on(0, 0, &[Key::Cursor, DOWN]), &["FLIGHT ID", "CLR HIST"]),
        (on(0, 1, &[]), &["1090ES TX CTRL", "ON"]),
        (on(1, 0, &[]), &["UP COUNTER", "00:00:00"]),
        (on(1, 1, &[]), &["DOWN COUNTER", "00:00:00"]),
        (on(1, 2, &[]), &["FLIGHT TIMER", "00:00:00"]),
        (on(1, 3, &[]), &["TRIP TIMER", "00:00:00"]),
        (on(2, 0, &[]), &["PRESSURE ALT", "5500", "ft"]),
        (on(2, 1, &[]), &["ALT MONITOR", "OFF"]),
        (watching(5_410.0, 0.02), &["ALT MONITOR", "-90", "ft"]),
        (on(3, 0, &[]), &["BACKLIGHT", "50", "OFFSET", "0"]),
        (cut_off(on(3, 2, &[])), &["MESSAGES", "3"]),
        (on(3, 3, &[]), &["GPS STATUS", "3D DIFF"]),
        (watching(5_100.0, 1.0), &["LEAVING", "ALTITUDE"]),
    ];
    for (unit, words) in expected {
        assert_eq!(page(&unit), words, "{:?}", unit.screen());
    }
}

#[test]
fn a_time_has_hours_minutes_and_seconds() {
    let mut unit = on(1, 0, &[Key::Enter]);
    unit.step(&told(5_500.0), 11.0 * 3_600.0 + 20.0 * 60.0 + 15.5);
    assert_eq!(page(&unit), ["UP COUNTER", "11:20:15"]);
    let entry = [Key::Cursor, Key::Digit(0), Key::Digit(1), Key::Digit(3)];
    assert_eq!(page(&on(1, 1, &entry)), ["DOWN COUNTER", "01:3_:__"]);
}

/// The white part of the bar goes down with the pages, between the two arrows.
#[test]
fn the_bar_says_which_page_of_its_group_it_is() {
    let part = |unit: &Transponder| {
        let ink = Ink::of(&picture(&mut faces(), unit));
        let part = ink
            .fills
            .iter()
            .find(|fill| fill.over.x > 580.0 && fill.over.h > 20.0);
        part.unwrap().over
    };
    for (group, many) in [(0, 2), (1, 4), (2, 3), (3, 4)] {
        let parts: Vec<Rect> = (0..many).map(|nth| part(&on(group, nth, &[]))).collect();
        assert!(
            parts.windows(2).all(|pair| pair[0].y < pair[1].y),
            "{group}"
        );
        let ends = [parts[0].y, parts[many - 1].bottom()];
        assert_eq!(ends, [26.0, 100.0], "{group}");
    }
}

/// Figure 3-1: what the cursor is on is black on white.
#[test]
fn what_is_chosen_is_black_on_white() {
    let on_page = |unit: &Transponder, text: &str| {
        // The code has figures too, and is never chosen.
        let ink = Ink::of(&picture(&mut faces(), unit));
        let mut at_right = ink.words.iter().filter(|word| word.over.x > 300.0);
        at_right.find(|word| word.text == text).unwrap().colour
    };
    for (group, nth, text) in [(0, 1, "ON"), (2, 1, "OFF"), (3, 0, "0")] {
        assert_eq!(on_page(&on(group, nth, &[]), text), Theme::WHITE);
        let chosen = on(group, nth, &[Key::Cursor]);
        assert_eq!(on_page(&chosen, text), Theme::BLACK, "{text}");
    }
    assert_eq!(on_page(&on(0, 0, &[Key::Cursor]), "EDIT"), Theme::BLACK);
    for (name, unit) in units() {
        let ink = Ink::of(&picture(&mut faces(), &unit));
        for word in ink.words.iter().filter(|word| word.colour == Theme::BLACK) {
            let mut white = ink.fills.iter().filter(|fill| fill.colour == Theme::WHITE);
            let is_seen = white
                .any(|fill| fill.over.x <= word.over.x && fill.over.right() >= word.over.right());
            assert!(is_seen, "{name}: {word:?}");
        }
    }
}

/// Figure 3-2: the new identification has the whole screen, with the letters over the keys.
#[test]
fn a_flight_identification_is_entered_over_the_whole_screen() {
    let unit = pressed(&[
        Key::Enter,
        Key::Enter,
        Key::Digit(6),
        Key::Digit(0),
        Key::Digit(0),
    ]);
    let ink = Ink::of(&picture(&mut faces(), &unit));
    assert!(!ink.says("ALT") && !ink.says("1090ES TX CTRL"));
    let letters = ink.word("ABC").over;
    assert!(letters.bottom() < 100.0 && ink.word("YZ").over.x > letters.x);
    let entered: Vec<_> = ink.words.iter().filter(|word| word.over.y < 20.0).collect();
    let entered: Vec<&str> = entered.iter().map(|word| &*word.text).collect();
    assert_eq!(entered, ["FLIGHT ID", "6", "A"]);
}

/// Sec. 7.1 and 7.2.
#[test]
fn the_left_side_says_that_there_are_messages_and_that_nothing_is_broadcast() {
    let mut faces = faces();
    let mut ink = |unit: &Transponder| Ink::of(&picture(&mut faces, unit));
    let still = ink(&unit());
    assert!(!still.says("MSG") && !still.says("NO 1090ES TX"));
    let sign = ink(&cut_off(unit())).word("MSG").over;
    assert!(sign.right() < 60.0 && sign.y > 90.0, "at the lower left");
    let silent = on(0, 1, &[Key::Cursor, Key::Enter]);
    assert!(
        ink(&silent).word("NO 1090ES TX").over.y > 90.0,
        "under the code"
    );
}

/// The unit is as light as the cockpit wants it.
#[test]
fn the_picture_is_as_light_as_the_unit_makes_it() {
    let mut faces = faces();
    let mut light = |unit: &Transponder| faces.of_transponder(unit).unwrap().unwrap().brightness;
    assert_eq!(light(&unit()), 0.5);
    assert_eq!(light(&on(3, 0, &[Key::Cursor, UP, UP, UP])), 0.65);
    assert_eq!(light(&cut_off(unit())), 1.0, "nobody tells it");
}

#[test]
fn outside_air_renders_sat_and_dalt() {
    let mut unit = on(2, 2, &[]);
    unit.step(
        &Inputs {
            outside_air_c: Some(20.0),
            ..told(5_000.0)
        },
        0.02,
    );
    assert_eq!(page(&unit), ["SAT", "20", "°C", "DALT", "6770", "ft"]);
}

#[test]
fn lowering_contrast_dims_the_rendered_foreground() {
    let mut faces = faces();
    let default = Ink::of(&picture(&mut faces, &unit())).word("ALT").colour;
    assert_eq!(default, Theme::WHITE);
    let low = on(3, 1, &[Key::Cursor, DOWN, DOWN, DOWN, DOWN, DOWN]);
    let dimmed = Ink::of(&picture(&mut faces, &low)).word("ALT").colour;
    assert!(dimmed.r < default.r, "{dimmed:?} vs {default:?}");
}
