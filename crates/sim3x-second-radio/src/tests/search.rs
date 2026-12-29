extern crate std;

use std::string::{String, ToString};
use std::vec::Vec;

use sim3x_lines::{ComRequest, Direction, Miles, Radio, RadioRequest, StationIdent};

use super::*;

/// The unit with the search for `band` open. It has a database, and a navigator tells it where
/// it is.
fn searching(band: Band) -> Bench {
    let setup = Setup {
        hears_position: true,
        hears_display: true,
        ..Setup::default()
    };
    let mut bench = Bench::of(kept(), setup);
    bench.inputs.has_position = true;
    if band == Band::Nav {
        bench.press(Key::DoubleKnob).unwrap();
    }
    bench.press(Key::UpperSoft).unwrap();
    bench.wait(STEP_S);
    bench
}

fn search(bench: &Bench) -> SearchView {
    match bench.page() {
        Some(PageView::Search(search)) => search,
        other => panic!("{other:?}"),
    }
}

/// The name of the open category.
fn category(bench: &Bench) -> &'static str {
    match search(bench).head {
        Head::Category { name, .. } => name,
        Head::Station(station) => panic!("the frequencies of {station:?}"),
    }
}

/// Turns the outer knob until the category `name` is open.
fn at(mut bench: Bench, name: &str) -> Bench {
    while category(&bench) != name {
        bench.act(Action::Outer(1)).unwrap();
    }
    bench.wait(STEP_S);
    bench
}

fn ident(name: &str) -> StationIdent {
    StationIdent::new(name).unwrap()
}

fn text<const N: usize>(text: &str) -> Text<N> {
    Text::new(text).unwrap()
}

/// A station 12.3 miles away on a bearing of 0.2 degrees.
fn station(name: &str, offer: Offer) -> Entry {
    Entry {
        station: ident(name),
        name: text("SOMEWHERE"),
        service: text("ATIS"),
        way: Some(Way {
            distance: Miles::new(12.3).unwrap(),
            bearing: Direction::new(0.2).unwrap(),
        }),
        offer,
    }
}

/// A service of a station.
fn service(name: &str, khz: u32) -> Entry {
    Entry {
        way: None,
        name: text(name),
        service: text(name),
        ..station("KABC", Offer::One(Frequency::Com(com(khz))))
    }
}

/// Has the databases answer what is asked now with `found`.
fn answer(bench: &mut Bench, found: &[Entry]) {
    let mut entries = [None; ENTRIES];
    for (place, entry) in entries.iter_mut().zip(found) {
        *place = Some(*entry);
    }
    let query = bench.radio.query().expect("something is asked");
    bench.inputs.answer = Some(Answer { query, entries });
    bench.wait(STEP_S);
}

/// The frequency in the window with what stands beneath it.
fn frequency(bench: &Bench) -> (String, String) {
    match search(bench).shown {
        Shown::Frequency { frequency, name } => (frequency.to_string(), name.as_str().to_string()),
        other => panic!("{other:?}"),
    }
}

fn is_station(bench: &Bench, name: &str) -> bool {
    matches!(search(bench).shown, Shown::Station { station, .. } if station == ident(name))
}

/// A search for speech with the airports ABC, which has several frequencies, and DEF, which has
/// one.
fn among_airports() -> Bench {
    let mut bench = at(searching(Band::Com), "Nearest APT");
    let one = Offer::One(Frequency::Com(com(122_800)));
    let airports = [station("KABC", Offer::Several), station("KDEF", one)];
    answer(&mut bench, &airports);
    bench
}

// 190-02766-02, "Find a COM Frequency" and "Find a NAV Frequency"
#[test]
fn the_outer_knob_goes_through_the_categories_of_the_radio() {
    for (band, names) in [
        (
            Band::Com,
            &[
                "Recent",
                "User",
                "Database",
                "Nearest APT",
                "Nearest ARTCC",
                "Nearest FSS",
                "Nearest WX",
            ][..],
        ),
        (
            Band::Nav,
            &["Recent", "User", "Database", "Nearest VOR", "Nearest LOC"][..],
        ),
    ] {
        let mut bench = searching(band);
        assert_eq!(search(&bench).band, band);
        for (nth, name) in names.iter().enumerate() {
            let has_more = [nth > 0, nth + 1 < names.len()];
            assert_eq!(search(&bench).head, Head::Category { name, has_more });
            bench.act(Action::Outer(1)).unwrap();
        }
        assert_eq!(Some(&category(&bench)), names.last(), "it stops there");
    }
}

#[test]
fn without_a_line_to_a_navigator_there_is_no_list_of_what_is_around() {
    let mut bench = Bench::new();
    bench.press(Key::UpperSoft).unwrap();
    bench.act(Action::Outer(9)).unwrap();
    assert_eq!(category(&bench), "Database");
    assert!(!bench.radio.hears_position());
    assert!(searching(Band::Com).radio.hears_position());
}

// 190-02766-02, "Find a COM Frequency"
#[test]
fn the_recent_ones_are_those_that_were_in_use_the_last_one_first() {
    let mut bench = searching(Band::Com);
    assert_eq!(search(&bench).shown, Shown::Why("No recent frequencies"));
    assert_eq!(search(&bench).place, None);
    assert_eq!(bench.press(Key::DoubleKnob), Err(Refused::KeyInhibited));
    bench.press(Key::LowerSoft).unwrap();
    // By the transfer key, over the line and by the emergency frequency.
    bench.press(Key::Transfer).unwrap();
    let ask = |request| Action::Ask(RadioRequest::Com(Radio::Second, request));
    bench.act(ask(ComRequest::Active(com(123_450)))).unwrap();
    bench.act(ask(ComRequest::Swap)).unwrap();
    bench.act(Action::Down(Key::Transfer)).unwrap();
    bench.wait(2.0);
    bench.act(Action::Up(Key::Transfer)).unwrap();
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(search(&bench).title, "Select Frequency");
    let mut seen = Vec::new();
    for _ in 0..4 {
        seen.push((frequency(&bench).0, search(&bench).place.unwrap()));
        bench.act(Action::Inner(1)).unwrap();
    }
    let expected = [
        ("121.500", [1, 3]),
        ("121.900", [2, 3]),
        ("123.450", [3, 3]),
        ("123.450", [3, 3]),
    ];
    assert_eq!(seen, expected.map(|(khz, place)| (khz.to_string(), place)));
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!((bench.com(), bench.page()), ([121_500, 123_450], None));
}

#[test]
fn each_radio_keeps_its_twenty_most_recent_ones_without_power() {
    let mut bench = searching(Band::Nav);
    bench.press(Key::UpperSoft).unwrap();
    bench.press(Key::DoubleKnob).unwrap();
    for _ in 0..25 {
        bench.act(Action::Inner(1)).unwrap();
        bench.press(Key::Transfer).unwrap();
        bench.act(Action::Inner(1)).unwrap();
    }
    let kept = bench.radio.memory().nav.recent;
    assert_eq!(kept.iter().count(), RECENT);
    assert_eq!(kept.iter().next().unwrap().channel.khz(), bench.nav()[0]);
    assert_eq!(bench.radio.memory().com.recent, Recents::default());
    bench.lose_supply(1.0);
    assert_eq!(bench.radio.memory().nav.recent, kept);
}

// 190-02766-02, "Search Results"
#[test]
fn what_is_around_stands_there_with_the_way_to_it() {
    let bench = among_airports();
    let view = search(&bench);
    assert_eq!((view.title, view.place), ("Select Waypoint", Some([1, 2])));
    let magenta = |value| Lit {
        value,
        ink: Ink::Magenta,
    };
    let expected = Shown::Station {
        station: ident("KABC"),
        name: text("SOMEWHERE"),
        distance: Some(Lit {
            value: Distance {
                number: 12.3,
                unit: DistanceUnit::Nautical,
            },
            ink: Ink::Magenta,
        }),
        bearing: Some(magenta(360)),
        frequency: None,
    };
    assert_eq!(view.shown, expected);
}

#[test]
fn a_station_with_one_frequency_gives_it_to_the_standby() {
    let mut bench = among_airports();
    bench.act(Action::Inner(1)).unwrap();
    assert!(is_station(&bench, "KDEF"));
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!((bench.com(), bench.page()), ([119_100, 122_800], None));
    assert_eq!(bench.view().com.standby.look, Look::Framed);
    // It goes into use only by the transfer key, and is known by its station from then on.
    assert_eq!(bench.radio.memory().com.recent, Recents::default());
    bench.press(Key::Transfer).unwrap();
    let last = bench.radio.memory().com.recent.iter().next().unwrap();
    assert_eq!(
        (last.channel, last.label),
        (com(122_800), text("KDEF ATIS"))
    );
}

// 190-02766-02, "Multiple Frequencies"
#[test]
fn a_station_with_more_frequencies_opens_a_list_of_them() {
    let mut bench = among_airports();
    bench.press(Key::DoubleKnob).unwrap();
    let asked = Query::Station(Band::Com, ident("KABC"));
    assert_eq!(bench.radio.query(), Some(asked));
    assert_eq!(bench.com(), [119_100, 121_900], "nothing is tuned yet");
    // What is there answers the question before.
    assert_eq!(search(&bench).shown, Shown::Nothing);
    assert_eq!(bench.press(Key::DoubleKnob), Err(Refused::KeyInhibited));
    answer(
        &mut bench,
        &[service("ATIS", 128_350), service("TWR", 118_700)],
    );
    assert_eq!(search(&bench).head, Head::Station(ident("KABC")));
    assert_eq!(search(&bench).title, "Select Frequency");
    assert_eq!(frequency(&bench), ("128.350".into(), "ATIS".into()));
    bench.act(Action::Inner(1)).unwrap();
    assert_eq!(frequency(&bench), ("118.700".into(), "TWR".into()));
    assert_eq!(search(&bench).place, Some([2, 2]));
    let mut back = bench;
    back.press(Key::LowerSoft).unwrap();
    assert_eq!(category(&back), "Nearest APT");
    back.press(Key::LowerSoft).unwrap();
    assert_eq!(back.page(), None);
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!((bench.com(), bench.page()), ([119_100, 118_700], None));
}

/// The step in which another category is opened must not show the list of the one before.
#[test]
fn an_answer_to_another_question_is_not_shown() {
    let mut bench = among_airports();
    bench.act(Action::Outer(1)).unwrap();
    assert_eq!(category(&bench), "Nearest ARTCC");
    assert_eq!(search(&bench).shown, Shown::Nothing);
    assert_eq!(bench.press(Key::DoubleKnob), Err(Refused::KeyInhibited));
    bench.wait(STEP_S);
    assert_eq!(search(&bench).shown, Shown::Nothing);
}

// 190-02766-02, "Frequency Search Errors"
#[test]
fn the_window_says_why_there_is_nothing_to_select() {
    for band in [Band::Com, Band::Nav] {
        let name = match band {
            Band::Com => "Nearest APT",
            Band::Nav => "Nearest VOR",
        };
        let mut bench = at(searching(band), name);
        bench.inputs.has_position = false;
        bench.wait(STEP_S);
        assert_eq!(search(&bench).shown, Shown::Why("No GPS position"));
        assert_eq!(bench.radio.query(), None);
        for name in [name, "Database"] {
            let mut bench = at(searching(band), name);
            bench.inputs.lacks_database = true;
            bench.wait(STEP_S);
            assert_eq!(search(&bench).shown, Shown::Why("No database present"));
            assert_eq!(bench.radio.query(), None);
            assert_eq!(bench.press(Key::DoubleKnob), Err(Refused::KeyInhibited));
        }
        let mut bench = at(searching(band), name);
        answer(&mut bench, &[]);
        assert_eq!(search(&bench).shown, Shown::Why("None within 200 NM"));
        assert_eq!(bench.press(Key::DoubleKnob), Err(Refused::KeyInhibited));
    }
}

/// The signs of the name to look up, and the place that is being changed.
fn typed(bench: &Bench) -> (String, Option<usize>) {
    match search(bench).shown {
        Shown::Ident { signs, cursor } => (signs.iter().collect(), cursor),
        other => panic!("{other:?}"),
    }
}

/// The database with the name `KDC` in its window, still being entered.
fn typing(band: Band) -> Bench {
    let mut bench = at(searching(band), "Database");
    assert_eq!(typed(&bench), ("     ".into(), None));
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(typed(&bench), ("     ".into(), Some(0)));
    for clicks in [11, 4, 3] {
        bench.act(Action::Inner(clicks)).unwrap();
        bench.act(Action::Outer(1)).unwrap();
    }
    assert_eq!(typed(&bench), ("KDC  ".into(), Some(3)));
    bench
}

#[test]
fn a_station_is_looked_up_by_the_name_that_the_knobs_enter() {
    for band in [Band::Com, Band::Nav] {
        let mut bench = typing(band);
        assert_eq!(bench.names(), ["Home", "Cancel"]);
        assert_eq!(bench.double(), ["Ident", "", "Push ENT"]);
        assert_eq!(bench.radio.query(), None);
        bench.press(Key::DoubleKnob).unwrap();
        let asked = Query::Station(band, ident("KDC"));
        assert_eq!(bench.radio.query(), Some(asked));
        answer(&mut bench, &[]);
        assert_eq!(search(&bench).shown, Shown::Why("No frequencies found"));
        bench.press(Key::LowerSoft).unwrap();
        assert_eq!(typed(&bench), ("KDC  ".into(), None));
    }
}

#[test]
fn a_name_that_is_not_entered_to_the_end_is_forgotten() {
    for key in [Key::LowerSoft, Key::UpperSoft] {
        let mut bench = typing(Band::Com);
        bench.press(key).unwrap();
        if key == Key::UpperSoft {
            assert_eq!(bench.page(), None);
            bench.press(Key::UpperSoft).unwrap();
        }
        assert_eq!(typed(&bench), ("     ".into(), None), "{key:?}");
    }
    // An empty name is none, and the signs go round.
    let mut bench = typing(Band::Com);
    bench.act(Action::Outer(-9)).unwrap();
    bench.act(Action::Inner(-12)).unwrap();
    assert_eq!(typed(&bench), ("9DC  ".into(), Some(0)));
    let mut bench = at(searching(Band::Com), "Database");
    bench.act(Action::Inner(1)).unwrap();
    assert_eq!(typed(&bench), ("     ".into(), Some(0)));
    assert_eq!(bench.press(Key::DoubleKnob), Err(Refused::KeyInhibited));
}

// RKN-033, and 190-02766-02, "Find Frequency via Control Knob"
#[test]
fn it_opens_again_where_it_was_left() {
    let mut bench = among_airports();
    bench.act(Action::Inner(1)).unwrap();
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(bench.page(), None);
    bench.press(Key::Menu).unwrap();
    bench.act(Action::Down(Key::DoubleKnob)).unwrap();
    bench.wait(1.5);
    bench.act(Action::Up(Key::DoubleKnob)).unwrap();
    assert!(is_station(&bench, "KDEF"));
    // The other radio has a place of its own.
    let mut bench = at(searching(Band::Com), "Nearest WX");
    bench.press(Key::UpperSoft).unwrap();
    bench.press(Key::DoubleKnob).unwrap();
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(
        (search(&bench).band, category(&bench)),
        (Band::Nav, "Recent")
    );
}

#[test]
fn a_range_goes_into_the_standby_for_navigation_which_keeps_the_knob() {
    let mut bench = at(searching(Band::Nav), "Nearest VOR");
    let range = Offer::One(Frequency::Nav(nav(113_100)));
    answer(&mut bench, &[station("UBG", range)]);
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!((bench.nav(), bench.page()), ([117_400, 113_100], None));
    assert_eq!(bench.names(), ["Find NAV", "NAV VOL"]);
    bench.press(Key::Transfer).unwrap();
    assert_eq!(bench.nav(), [113_100, 117_400]);
}

#[test]
fn a_radio_that_cannot_have_the_frequency_refuses_it() {
    let narrow = Offer::One(Frequency::Com(ComChannel::new(118_005).unwrap()));
    let mut bench = at(searching(Band::Com), "Nearest APT");
    answer(&mut bench, &[station("KABC", narrow)]);
    let refused = Err(Refused::FrequencyOutOfRange);
    assert_eq!(bench.press(Key::DoubleKnob), refused);
    assert_eq!(bench.com(), [119_100, 121_900]);
    let mut bench = among_airports();
    bench.act(Action::Inner(1)).unwrap();
    bench.inputs.com_failed = true;
    bench.wait(STEP_S);
    assert_eq!(bench.press(Key::DoubleKnob), Err(Refused::UnitFailed));
    assert_eq!(bench.searches(), Some(Band::Com));
}

/// A list that becomes shorter while somebody looks at its end has another end then.
#[test]
fn a_shorter_list_shows_its_last_entry() {
    let mut bench = among_airports();
    bench.act(Action::Inner(1)).unwrap();
    answer(&mut bench, &[station("KABC", Offer::Several)]);
    assert_eq!(search(&bench).place, Some([1, 1]));
    assert!(is_station(&bench, "KABC"));
}
