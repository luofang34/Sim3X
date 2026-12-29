//! The search for a frequency on the screen.

use sim3x_lines::{Direction, Miles, StationIdent};
use sim3x_second_radio::{Answer, ENTRIES, Entry, Frequency, Offer, Text, Way};

use super::*;

/// A unit in the search for speech, or for navigation, with its category `turns` further.
fn searching(is_nav: bool, turns: i32) -> Bench {
    let setup = Setup {
        hears_position: true,
        ..Setup::default()
    };
    let mut bench = Bench::new();
    bench.unit = SecondRadio::remembered(bench.unit.memory(), setup);
    let mut bench = bench.told(|inputs| inputs.has_position = true);
    if is_nav {
        bench = bench.pressed(Key::DoubleKnob);
    }
    bench.pressed(Key::UpperSoft).act(&[Action::Outer(turns)])
}

fn answered(bench: Bench, found: &[Entry]) -> Bench {
    let mut entries = [None; ENTRIES];
    for (place, entry) in entries.iter_mut().zip(found) {
        *place = Some(*entry);
    }
    let query = bench.unit.query().unwrap();
    bench.told(|inputs| inputs.answer = Some(Answer { query, entries }))
}

fn entry(station: &str, name: &str, service: &str, offer: Offer) -> Entry {
    Entry {
        station: StationIdent::new(station).unwrap(),
        name: Text::new(name).unwrap(),
        service: Text::new(service).unwrap(),
        way: Some(Way {
            distance: Miles::new(123.4).unwrap(),
            bearing: Direction::new(271.0).unwrap(),
        }),
        offer,
    }
}

fn com(khz: u32) -> Offer {
    Offer::One(Frequency::Com(ComChannel::new(khz).unwrap()))
}

/// The nearest airports, the second of them in the window.
fn airports() -> Bench {
    let found = [
        entry("KABC", "SOMEWHERE", "ATIS", Offer::Several),
        entry("KWWWM", "SOMEWHERE MUNICIPAL ARPT", "CTAF", com(122_800)),
        entry("KDEF", "ELSEWHERE", "ATIS", Offer::Several),
    ];
    answered(searching(false, 3), &found).act(&[Action::Inner(1)])
}

/// The frequencies of an airport.
fn frequencies() -> Bench {
    let first = [entry("KWWWM", "SOMEWHERE", "ATIS", Offer::Several)];
    let bench = answered(searching(false, 3), &first).pressed(Key::DoubleKnob);
    let services = [
        entry("KWWWM", "Washington Center Radio1", "ARTCC", com(128_350)),
        entry("KWWWM", "Tower", "TWR", com(118_700)),
    ];
    answered(bench, &services)
}

/// A name that is being entered.
fn entering() -> Bench {
    let turned = [
        Action::Inner(1),
        Action::Inner(23),
        Action::Outer(1),
        Action::Inner(13),
        Action::Outer(1),
    ];
    searching(false, 2).act(&turned)
}

pub(super) fn shots() -> Vec<(&'static str, Bench)> {
    let recent = Bench::new().pressed(Key::Transfer).pressed(Key::UpperSoft);
    let range = Offer::One(Frequency::Nav(NavChannel::new(117_400).unwrap()));
    let ranges = [entry("UBG", "NEWBERG", "VOR", range)];
    let lost = |inputs: &mut Inputs| inputs.has_position = false;
    let empty = |inputs: &mut Inputs| inputs.lacks_database = true;
    vec![
        ("second_radio_find_none", searching(false, 0)),
        ("second_radio_find_recent", recent),
        ("second_radio_find_airport", airports()),
        ("second_radio_find_frequency", frequencies()),
        ("second_radio_find_ident", entering()),
        (
            "second_radio_find_vor",
            answered(searching(true, 3), &ranges),
        ),
        (
            "second_radio_find_no_position",
            searching(false, 4).told(lost),
        ),
        (
            "second_radio_find_no_database",
            searching(false, 2).told(empty),
        ),
        (
            "second_radio_find_nothing_near",
            answered(searching(false, 6), &[]),
        ),
    ]
}

/// The way to a station is magenta, as all that comes from the position by satellite.
#[test]
fn a_station_stands_there_with_the_way_to_it() {
    let ink = airports().ink();
    for (text, colour) in [
        ("KWWWM", Theme::CYAN),
        ("123.4", Theme::MAGENTA),
        ("271", Theme::MAGENTA),
        ("TO", Theme::DISABLED),
        ("122.800", Theme::WHITE),
        ("Nearest APT", Theme::WHITE),
    ] {
        assert_eq!(ink.word(text).colour, colour, "{text}");
    }
    assert!(ink.says("Select Waypoint") && ink.says("2 of 3"));
}

/// An arrow stands only where the knob leads further.
#[test]
fn the_arrows_stand_where_there_is_more() {
    let arrows = |bench: &Bench| {
        let ink = bench.ink();
        let window = rect(Layout::of(true).page.unwrap());
        let cyan = ink.fills.iter().filter(|fill| fill.colour == Theme::CYAN);
        let mut sides: Vec<_> = cyan
            .filter(|fill| fill.over.w < 10.0)
            .map(|fill| (fill.over.centre().x > window.centre().x, fill.over.y > 48.0))
            .collect();
        sides.sort_unstable();
        sides
    };
    let (left, right, upper, lower) = (false, true, false, true);
    let all = [(left, upper), (left, lower), (right, upper), (right, lower)];
    assert_eq!(arrows(&airports()), all);
    assert_eq!(arrows(&searching(false, 0)), [(right, upper)]);
    let last = airports().act(&[Action::Inner(1)]);
    assert_eq!(
        arrows(&last),
        [(left, upper), (left, lower), (right, upper)]
    );
}

#[test]
fn a_frequency_stands_there_with_its_service() {
    let ink = frequencies().ink();
    assert_eq!(ink.word("128.350").colour, Theme::CYAN);
    assert_eq!(ink.word("Washington Center Radio1").colour, Theme::WHITE);
    assert!(ink.says("KWWWM") && ink.says("1 of 2"));
}

/// A number at the end of one line and its unit on the next is read as something else.
#[test]
fn a_distance_stays_on_one_line_with_its_unit() {
    let ink = answered(searching(false, 6), &[]).ink();
    assert!(
        ink.says("None within") && ink.says("200 NM"),
        "{:?}",
        ink.words
    );
}
