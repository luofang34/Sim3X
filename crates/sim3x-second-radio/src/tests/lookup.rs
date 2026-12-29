extern crate std;

use std::borrow::ToOwned;
use std::string::String;

use sim3x_lines::StationIdent;

use super::*;

fn text<const N: usize>(text: &str) -> Text<N> {
    Text::new(text).unwrap()
}

/// A unit that is told its position, with four stations for the four channels it is on.
fn around() -> Bench {
    let mut bench = Bench::new();
    bench.inputs.has_position = true;
    let com = |khz, label| {
        let channel = com(khz);
        Some(Named { channel, label })
    };
    let nav = |khz, label| {
        let channel = nav(khz);
        Some(Named { channel, label })
    };
    bench.inputs.labels = Labels {
        com: [
            com(119_100, text("KSLE TWR")),
            com(121_900, text("KSLE GND+")),
        ],
        nav: [nav(117_400, text("UBG VOR")), nav(115_400, text("CVO VOR"))],
    };
    bench.wait(STEP_S);
    bench
}

/// What stands under the four frequencies: those for speech and those for navigation, the
/// active one of each first.
fn under(bench: &Bench) -> [String; 4] {
    let words =
        |name: Option<Text<LABEL>>| name.map_or_else(String::new, |name| name.as_str().to_owned());
    let view = bench.view();
    let nav = bench.nav_view();
    let Lower::Standby { window, .. } = nav.lower else {
        panic!("{nav:?}");
    };
    [
        words(view.com.name),
        words(view.com.standby.name.map(|name| name.value)),
        words(nav.name.map(|name| name.value)),
        words(window.name.map(|name| name.value)),
    ]
}

// 190-02766-02, "Reverse Frequency Look-up"
#[test]
fn the_nearest_station_and_its_service_stand_under_each_frequency() {
    let mut bench = around();
    assert_eq!(
        under(&bench),
        ["KSLE TWR", "KSLE GND+", "UBG VOR", "CVO VOR"]
    );
    bench.press(Key::Transfer).unwrap();
    assert_eq!(
        under(&bench),
        ["KSLE GND+", "KSLE TWR", "UBG VOR", "CVO VOR"]
    );
}

/// What was found for one channel never stands under another.
#[test]
fn a_frequency_that_was_turned_away_from_has_its_name_no_more() {
    let mut bench = around();
    bench.act(Action::Inner(1)).unwrap();
    assert_eq!(under(&bench), ["KSLE TWR", "", "UBG VOR", "CVO VOR"]);
    let asked = bench.radio.looks_up().unwrap();
    assert_eq!(asked.com.standby, com(121_925));
}

// 190-02766-02, "Reverse Frequency Look-up"
#[test]
fn the_databases_are_asked_again_every_minute() {
    let mut bench = around();
    let first = bench.radio.looks_up().unwrap();
    bench.wait(59.0);
    assert_eq!(bench.radio.looks_up(), Some(first));
    bench.wait(1.0);
    let second = bench.radio.looks_up().unwrap();
    assert_ne!(second.round, first.round);
    assert_eq!((second.com, second.nav), (first.com, first.nav));
    bench.wait(60.0);
    assert_ne!(bench.radio.looks_up(), Some(second));
}

#[test]
fn without_a_position_or_a_database_nothing_is_looked_up() {
    let mut bench = around();
    bench.inputs.has_position = false;
    bench.wait(STEP_S);
    assert_eq!(bench.radio.looks_up(), None);
    assert_eq!(under(&bench), [""; 4], "what is told is not to be believed");
    let mut bench = around();
    bench.inputs.lacks_database = true;
    bench.wait(STEP_S);
    assert_eq!(bench.radio.looks_up(), None);
    assert_eq!(under(&bench), [""; 4]);
}

/// Loads a frequency out of the database and leaves the unit without a position.
fn loaded(khz: u32) -> Bench {
    let mut bench = Bench::new();
    for action in [
        Action::Down(Key::UpperSoft),
        Action::Up(Key::UpperSoft),
        Action::Outer(2),
        Action::Down(Key::DoubleKnob),
        Action::Up(Key::DoubleKnob),
        Action::Inner(1),
        Action::Down(Key::DoubleKnob),
        Action::Up(Key::DoubleKnob),
    ] {
        bench.act(action).unwrap();
    }
    let mut entries = [None; ENTRIES];
    entries[0] = Some(Entry {
        station: StationIdent::new("A").unwrap(),
        name: text("Tower"),
        service: text("TWR"),
        way: None,
        offer: Offer::One(Frequency::Com(com(khz))),
    });
    let query = bench.radio.query().unwrap();
    bench.inputs.answer = Some(Answer { query, entries });
    bench.wait(STEP_S);
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(bench.radio.memory().com.channels.standby, com(khz));
    bench
}

// 190-02766-02, "Data Source Priority"
#[test]
fn without_a_position_what_the_search_has_loaded_keeps_its_name() {
    let mut bench = loaded(122_800);
    assert_eq!(under(&bench), ["", "A TWR", "", ""]);
    bench.press(Key::Transfer).unwrap();
    assert_eq!(under(&bench), ["A TWR", "", "", ""]);
    bench.inputs.lacks_database = true;
    bench.wait(STEP_S);
    assert_eq!(under(&bench), [""; 4]);
    bench.inputs.lacks_database = false;
    bench.inputs.has_position = true;
    bench.wait(STEP_S);
    assert_eq!(under(&bench), [""; 4], "around here nobody has it");
}

// 190-02766-02, "Data Source Priority"
#[test]
fn the_name_that_the_crew_has_given_stands_there_when_nobody_knows_better() {
    let mut memory = kept();
    let farm = Own {
        channel: com(121_900),
        name: text("FARM"),
    };
    memory.com.own.put(None, farm);
    let mut bench = Bench::of(memory, Setup::default());
    bench.inputs.lacks_database = true;
    bench.wait(STEP_S);
    assert_eq!(under(&bench), ["", "FARM", "", ""]);
    bench.inputs = around().inputs;
    bench.wait(STEP_S);
    assert_eq!(under(&bench)[1], "KSLE GND+");
    bench.inputs.labels = Labels::default();
    bench.wait(STEP_S);
    assert_eq!(under(&bench)[1], "FARM");
}
