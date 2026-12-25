//! Checklists of the memory card.

use sim_glass::{Knob, Rgba8, Theme};
use sim3x_avionics::checklists::{
    CardLists, CheckItem, Checklist, ChecklistFault, Checklists, ListAt, ListGroup, Placing, Tone,
    write,
};
use sim3x_avionics::command::{CheckCommand, Command};

use super::crew::Crew;
use super::ink::{Ink, Word};
use crate::unit::Key;
use crate::unit::act::{Act, Page, Popup};

/// How far a thing may be from where the guide's figure has it, whose pixels are 1.6 of ours.
const NEAR_PX: f32 = 2.0;

fn check(challenge: &str, response: &str) -> CheckItem {
    CheckItem::Check {
        placing: Placing::In(0),
        challenge: challenge.to_owned(),
        response: Some(response.to_owned()),
    }
}

fn words(tone: Tone, words: &str) -> CheckItem {
    CheckItem::Words {
        placing: Placing::In(0),
        tone,
        words: words.to_owned(),
    }
}

fn list(title: &str, items: Vec<CheckItem>) -> Checklist {
    Checklist {
        title: title.to_owned(),
        items,
    }
}

/// The first list is as long as the one in the figure of 190-01754-00 Rev. AB, "Electronic
/// Checklists", with an item of two lines at the same place.
pub(super) fn ours() -> Checklists {
    let before_start = vec![
        check("Walk around the aircraft", "Complete"),
        check("Doors, Windows, Loose Baggage", "SHUT and STOWED"),
        check(
            "Landing Lights, Strobe Lights and Navigation Equipment",
            "OFF",
        ),
        check("Parking Brake", "SET"),
        check("Wing Flaps", "UP"),
        check("Fuel in Both Tanks", "ENOUGH"),
        check("Baggage Door", "LOCKED"),
    ];
    let start = vec![
        words(Tone::Heading, "Cold Engine"),
        words(
            Tone::Note,
            "The auxiliary pump stays off until the mixture is rich. With a warm engine leave it \
             off and hold the throttle a little open instead.",
        ),
        check("Fuel selector", "BOTH"),
        CheckItem::Blank,
        words(Tone::Plain, ""),
        words(Tone::Caution, "Mind the propeller."),
    ];
    let fire = vec![
        words(
            Tone::Warning,
            "Leave the aircraft at once if the fire goes on.",
        ),
        check("Mixture", "IDLE CUT OFF"),
        CheckItem::Check {
            placing: Placing::In(1),
            challenge: "Master switch off".to_owned(),
            response: None,
        },
    ];
    let normal = vec![list("BEFORE START", before_start), list("START", start)];
    let group = |name: &str, lists| ListGroup {
        name: name.to_owned(),
        lists,
    };
    Checklists {
        groups: vec![
            group("EVERY FLIGHT", normal),
            group("EMERGENCY", vec![list("Fire During Start", fire)]),
        ],
        ..Checklists::default()
    }
}

/// Puts a card with this file of checklists in, or one without, and turns to them.
pub(super) fn insert(crew: &mut Crew, file: Option<CardLists>) {
    let card = CheckCommand::Card(file.map(Box::new));
    crew.flier.ask(Command::Check(card)).unwrap();
    crew.unit.state.show(Page::Checklists);
    crew.pass(0.1);
}

pub(super) fn file(lists: &Checklists) -> Option<CardLists> {
    Some(CardLists::of(&write(lists).unwrap()))
}

/// Something that is no such file.
pub(super) fn damaged() -> Option<CardLists> {
    let mut bytes = write(&ours()).unwrap();
    bytes[40] ^= 1;
    Some(CardLists::of(&bytes))
}

const fn at(group: usize, list: usize) -> ListAt {
    ListAt { group, list }
}

fn turn(at: ListAt) -> Act {
    Act::Send(Command::Check(CheckCommand::Turn(at)))
}

fn tick(at: ListAt, item: usize) -> Act {
    Act::Send(Command::Check(CheckCommand::Item(at, item, true)))
}

fn word(crew: &Crew, begins: &str) -> Word {
    let mut words = Ink::of(crew.frame()).words.into_iter();
    words
        .find(|word| word.text.starts_with(begins))
        .unwrap_or_else(|| panic!("no {begins:?}"))
}

#[test]
fn the_page_is_that_of_the_guide() {
    let mut crew = Crew::aboard();
    insert(&mut crew, file(&ours()));
    let area = crate::unit::popup::area(&crew.flier.suite);
    // Where the figure has the middle of each word, from the corner of the page. Its letters are
    // a tenth wider than ours, so that there one item more takes two lines.
    for (begins, y) in [
        ("Group", 24.5),
        ("EVERY FLIGHT", 56.5),
        ("Checklist", 114.0),
        ("BEFORE START", 146.0),
        ("Walk around the aircraft", 204.0),
        ("Doors, Windows, Loose Baggage", 235.5),
        ("Landing Lights, Strobe Lights and Navigation", 267.5),
        ("Equipment", 299.0),
        ("Parking Brake", 331.0),
        ("Baggage Door", 426.0),
        ("LOCKED", 426.0),
    ] {
        let found = word(&crew, begins).at.y - area.y;
        assert!((found - y).abs() <= NEAR_PX, "{begins}: {found}, not {y}");
    }
    let left = word(&crew, "Walk around the aircraft").at.x - area.x;
    assert!((left - 45.3).abs() <= NEAR_PX, "{left}");
    let right = word(&crew, "Complete").at.x - area.x;
    assert!((right - 543.0).abs() <= NEAR_PX, "{right}");
    // Dots lead from what there is to check to its response, in the first line alone.
    let dotted = |y: f32| {
        let words = Ink::of(crew.frame()).words;
        words
            .iter()
            .filter(|word| word.text.contains(". ."))
            .any(|word| (word.at.y - area.y - y).abs() <= NEAR_PX)
    };
    assert!(dotted(204.0) && dotted(267.5) && !dotted(299.0));
    let foot = ["Info", "Chk", "Eng"].map(|page| word(&crew, page).at.x);
    assert!(foot.is_sorted(), "{foot:?}");
    assert_eq!(crew.lettered("Scroll List"), 1);
}

#[test]
fn the_arrows_turn_to_the_other_lists_and_stop_at_the_ends() {
    let mut crew = Crew::aboard();
    insert(&mut crew, file(&ours()));
    assert!(!crew.offers(|act| *act == turn(at(0, 0))), "at the first");
    crew.tap(&turn(at(0, 1)));
    assert_eq!(crew.lettered("Fuel selector"), 1);
    assert!(crew.offers(|act| *act == turn(at(0, 0))));
    crew.tap(&turn(at(1, 0)));
    assert_eq!(crew.lettered("Fire During Start"), 1);
    assert_eq!(crew.flier.suite.checks.at(), at(1, 0));
    assert!(!crew.offers(|act| *act == turn(at(1, 1))));
    // Between the arrows is the choice of any.
    let choice = |name: &'static str| move |act: &Act| matches!(act, Act::Open(Popup::Choices(all)) if all.title == name);
    crew.tap_on(choice("Group"));
    crew.tap(&Act::SendClose(Command::Check(CheckCommand::Turn(at(
        0, 0,
    )))));
    assert_eq!(crew.top(), None);
    crew.tap_on(choice("Checklist"));
    assert!(crew.lettered("START") > 1);
    crew.tap(&Act::SendClose(Command::Check(CheckCommand::Turn(at(
        0, 1,
    )))));
    assert_eq!(crew.flier.suite.checks.at(), at(0, 1));
}

#[test]
fn an_item_that_is_ticked_turns_green_and_the_menu_clears_it() {
    let mut crew = Crew::aboard();
    insert(&mut crew, file(&ours()));
    let green = |crew: &Crew, begins: &str| word(crew, begins).colour == Theme::GREEN;
    let ticks = |crew: &Crew| {
        let checks = &crew.flier.suite.checks;
        [(at(0, 0), 2), (at(0, 0), 3), (at(1, 0), 1)]
            .map(|(list, item)| checks.is_ticked(list, item))
    };
    crew.tap(&tick(at(0, 0), 2));
    crew.tap(&tick(at(0, 0), 3));
    // Both lines of it, and its response.
    for words in ["Landing Lights", "Equipment", "OFF", "Parking Brake"] {
        assert!(green(&crew, words), "{words}");
    }
    assert_eq!(word(&crew, "Wing Flaps").colour, Theme::CYAN);
    let clear = Command::Check(CheckCommand::Item(at(0, 0), 3, false));
    crew.tap(&Act::Send(clear));
    assert!(!green(&crew, "Parking Brake"));
    crew.tap(&turn(at(1, 0)));
    crew.tap(&tick(at(1, 0), 1));
    assert_eq!(ticks(&crew), [true, false, true]);

    crew.key(Key::Menu);
    let clear = CheckCommand::Clear(at(1, 0));
    crew.tap(&Act::SendClose(Command::Check(clear)));
    assert_eq!(ticks(&crew), [true, false, false], "the current one");
    crew.tap(&tick(at(1, 0), 1));
    crew.key(Key::Menu);
    crew.tap(&Act::SendClose(Command::Check(CheckCommand::ClearAll)));
    assert_eq!(ticks(&crew), [false; 3]);
    assert_eq!(crew.top(), None);
}

#[test]
fn what_is_no_item_has_the_colour_of_its_kind_and_no_box() {
    let mut crew = Crew::aboard();
    insert(&mut crew, file(&ours()));
    crew.tap(&turn(at(0, 1)));
    let kinds: [(&str, Rgba8); 3] = [
        ("Cold Engine", Theme::WHITE),
        ("The auxiliary pump", Theme::EDGE),
        ("Mind the propeller", Theme::YELLOW),
    ];
    for (begins, colour) in kinds {
        assert_eq!(word(&crew, begins).colour, colour, "{begins}");
    }
    assert_eq!(crew.lettered("instead."), 1, "to its end");
    // An empty line takes its row, of whatever kind it is.
    let apart = word(&crew, "Mind the").at.y - word(&crew, "Fuel selector").at.y;
    assert!((apart - 96.0).abs() <= NEAR_PX, "{apart}");
    for item in 0..6 {
        let offered = crew.offers(|act| *act == tick(at(0, 1), item));
        assert_eq!(offered, item == 2, "{item}");
    }
    crew.tap(&turn(at(1, 0)));
    assert_eq!(word(&crew, "Leave the").colour, Theme::RED);
    let by = word(&crew, "Master switch off").at.x - word(&crew, "Mixture").at.x;
    assert!(by > 10.0, "a step in: {by}");
}

#[test]
fn a_knob_begins_with_the_first_item() {
    let mut crew = Crew::aboard();
    insert(&mut crew, file(&ours()));
    crew.turn(Knob::Right, true, 1);
    crew.press(Knob::Right);
    assert!(crew.flier.suite.checks.is_ticked(at(0, 0), 0));
    crew.turn(Knob::Right, true, 1);
    crew.press(Knob::Right);
    assert!(crew.flier.suite.checks.is_ticked(at(0, 0), 1));
}

#[test]
fn a_file_that_is_refused_is_told_of_on_the_page_alone() {
    let mut crew = Crew::aboard();
    insert(&mut crew, damaged());
    assert_eq!(crew.lettered("Checklist file is damaged"), 1);
    assert_eq!(crew.lettered("BEFORE START"), 0);
    let several = CardLists::refused(ChecklistFault::Several);
    insert(&mut crew, Some(several));
    assert_eq!(crew.lettered("More than one checklist file"), 1);
    crew.key(Key::Menu);
    assert_eq!(crew.lettered("No Options"), 1);
    crew.key(Key::Back);
    insert(&mut crew, file(&ours()));
    assert_eq!(crew.lettered("BEFORE START"), 1);
    // The card is taken out while a list of it is open.
    insert(&mut crew, None);
    assert_eq!(crew.lettered("BEFORE START"), 0);
    assert_eq!(crew.lettered("No Checklists"), 1);
}
