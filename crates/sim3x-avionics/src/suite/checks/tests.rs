//! Turning through the checklists of the card and ticking them.

use alloc::borrow::ToOwned;

use super::*;
use crate::checklists::{Checklist, ListGroup, Placing, Tone, write};
use crate::command::Command;
use crate::demo::Flier;

const fn at(group: usize, list: usize) -> ListAt {
    ListAt { group, list }
}

/// A file with two groups of two lists with this `title`, each of two items about a note.
fn file(title: &str) -> Box<CardLists> {
    let check = |challenge: &str| CheckItem::Check {
        placing: Placing::In(0),
        challenge: challenge.to_owned(),
        response: None,
    };
    let note = CheckItem::Words {
        placing: Placing::In(0),
        tone: Tone::Note,
        words: "Both of them.".to_owned(),
    };
    let list = Checklist {
        title: title.to_owned(),
        items: vec![check("Doors"), note, check("Belts")],
    };
    let group = ListGroup {
        name: "Normal".to_owned(),
        lists: vec![list.clone(), list],
    };
    let lists = Checklists {
        first: at(1, 0),
        groups: vec![group.clone(), group],
        ..Checklists::default()
    };
    Box::new(CardLists::of(&write(&lists).unwrap()))
}

fn ask(flier: &mut Flier, command: CheckCommand) -> Result<(), Refusal> {
    flier.ask(Command::Check(command))
}

fn insert(flier: &mut Flier, file: Option<&CardLists>) {
    let file = file.cloned().map(Box::new);
    ask(flier, CheckCommand::Card(file)).unwrap();
}

#[test]
fn there_are_no_checklists_but_those_of_the_card() {
    let mut flier = Flier::touring();
    assert!(!flier.suite.aircraft.checklists.groups.is_empty());
    assert!(!flier.suite.checks.has_file());
    assert_eq!(flier.suite.checks.lists(), None);
    let turn = CheckCommand::Turn(at(0, 0));
    assert_eq!(ask(&mut flier, turn), Err(Refusal::NoSuchItem));

    insert(&mut flier, Some(&file("Ours")));
    let checks = &flier.suite.checks;
    let list = checks.lists().unwrap().list(checks.at()).unwrap();
    assert_eq!(list.title, "Ours");
    assert_eq!(checks.at(), at(1, 0), "the one the file names");
    insert(&mut flier, None);
    assert!(!flier.suite.checks.has_file());
    assert_eq!(flier.suite.checks.lists(), None);
}

#[test]
fn items_are_ticked_and_cleared_by_the_list_or_all_at_once() {
    let mut flier = Flier::touring();
    let ours = file("Ours");
    insert(&mut flier, Some(&ours));
    let tick = |list, item| CheckCommand::Item(list, item, true);
    for (list, item) in [(at(0, 1), 0), (at(0, 1), 2), (at(1, 0), 2)] {
        ask(&mut flier, tick(list, item)).unwrap();
    }
    for (list, item) in [(at(0, 1), 1), (at(0, 1), 3), (at(0, 2), 0), (at(2, 0), 0)] {
        let asked = ask(&mut flier, tick(list, item));
        assert_eq!(asked, Err(Refusal::NoSuchItem), "{list:?} {item}");
    }
    // The host tells the same again after it has looked at the card.
    insert(&mut flier, Some(&ours));
    let ticked = |flier: &Flier| {
        let checks = &flier.suite.checks;
        [(at(0, 1), 0), (at(0, 1), 2), (at(1, 0), 2)]
            .map(|(list, item)| checks.is_ticked(list, item))
    };
    assert_eq!(ticked(&flier), [true; 3]);
    ask(&mut flier, CheckCommand::Item(at(0, 1), 2, false)).unwrap();
    assert_eq!(ticked(&flier), [true, false, true]);
    ask(&mut flier, CheckCommand::Clear(at(0, 1))).unwrap();
    assert_eq!(ticked(&flier), [false, false, true]);
    ask(&mut flier, tick(at(0, 1), 0)).unwrap();
    ask(&mut flier, CheckCommand::ClearAll).unwrap();
    assert_eq!(ticked(&flier), [false; 3]);
}

#[test]
fn another_file_begins_anew() {
    let mut flier = Flier::touring();
    insert(&mut flier, Some(&file("Ours")));
    ask(&mut flier, CheckCommand::Item(at(0, 0), 0, true)).unwrap();
    ask(&mut flier, CheckCommand::Turn(at(0, 1))).unwrap();
    assert_eq!(flier.suite.checks.at(), at(0, 1));
    insert(&mut flier, Some(&file("Theirs")));
    assert_eq!(flier.suite.checks.at(), at(1, 0));
    assert!(!flier.suite.checks.is_ticked(at(0, 0), 0));
}

#[test]
fn a_file_that_cannot_be_used_is_there_and_has_no_lists() {
    let mut flier = Flier::touring();
    insert(&mut flier, Some(&file("Ours")));
    let several = CardLists::refused(ChecklistFault::Several);
    let gone = CardLists::refused(ChecklistFault::Unreadable);
    for (file, fault) in [
        (CardLists::of(b"# Normal"), ChecklistFault::OtherForm),
        (several, ChecklistFault::Several),
        (gone, ChecklistFault::Unreadable),
    ] {
        assert!(!flier.suite.checks.knows(Some(&file)));
        insert(&mut flier, Some(&file));
        let checks = &flier.suite.checks;
        assert!(checks.knows(Some(&file)));
        assert!(checks.has_file());
        assert_eq!((checks.fault(), checks.lists()), (Some(fault), None));
    }
}

#[test]
fn nothing_is_ticked_when_the_power_comes_back() {
    let mut flier = Flier::touring();
    let ours = file("Ours");
    insert(&mut flier, Some(&ours));
    ask(&mut flier, CheckCommand::Turn(at(0, 1))).unwrap();
    ask(&mut flier, CheckCommand::Item(at(0, 1), 0, true)).unwrap();
    assert!(flier.suite.checks.is_ticked(at(0, 1), 0));

    let aircraft = flier.suite.aircraft.clone();
    flier.suite = Suite::remembering(aircraft, flier.suite.memory());
    assert!(!flier.suite.checks.has_file());
    insert(&mut flier, Some(&ours));
    assert!(!flier.suite.checks.is_ticked(at(0, 1), 0));
    assert_eq!(flier.suite.checks.at(), at(1, 0));
}

#[test]
fn a_host_without_a_folder_has_a_new_card() {
    let mut flier = Flier::touring();
    flier.suite.insert_new_card();
    let checks = &flier.suite.checks;
    assert_eq!(checks.lists(), Some(&flier.suite.aircraft.checklists));

    flier.suite.aircraft.checklists = Checklists::default();
    flier.suite.insert_new_card();
    assert!(!flier.suite.checks.has_file());
}
