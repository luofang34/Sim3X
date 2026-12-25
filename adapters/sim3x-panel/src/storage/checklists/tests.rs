//! Checklists that a person puts on the card.

use std::fs;

use sim3x_avionics::checklists::ListAt;
use sim3x_avionics::demo::Flier;

use super::*;

/// Has the unit look at its card until it has nothing more to tell.
fn look(flier: &mut Flier, file: &mut ChecklistFile) {
    file.looked_again();
    while let Some(command) = file.step_blocking(&flier.suite) {
        flier.ask(command).unwrap();
    }
}

fn first(flier: &Flier) -> Option<&str> {
    let lists = flier.suite.checks.lists()?;
    Some(&lists.list(ListAt::default())?.title)
}

/// The aircraft's own lists, the first of them with this `title`.
fn titled(title: &str) -> Vec<u8> {
    let mut lists = Flier::touring().suite.aircraft.checklists;
    title.clone_into(&mut lists.groups[0].lists[0].title);
    write(&lists).unwrap()
}

#[test]
fn a_file_brings_its_lists_and_takes_them_away_again() {
    let card = tempfile::tempdir().unwrap();
    let path = card.path().join("Ours.ACE");
    let mut flier = Flier::touring();
    let mut file = ChecklistFile::on(card.path().to_owned(), false);
    look(&mut flier, &mut file);
    assert!(!flier.suite.checks.has_file());
    assert_eq!(files_blocking(card.path()), [], "the card is the crew's");

    fs::write(&path, titled("Ours")).unwrap();
    look(&mut flier, &mut file);
    assert_eq!(first(&flier), Some("Ours"));
    // Avionics that were switched off and on are told anew, without another look.
    flier = Flier::touring();
    let told = file.step_blocking(&flier.suite).unwrap();
    flier.ask(told).unwrap();
    assert_eq!(first(&flier), Some("Ours"));

    fs::write(&path, titled("Ours, and longer")).unwrap();
    look(&mut flier, &mut file);
    assert_eq!(first(&flier), Some("Ours, and longer"));
    fs::remove_file(&path).unwrap();
    look(&mut flier, &mut file);
    assert!(!flier.suite.checks.has_file());
}

#[test]
fn a_new_card_has_the_lists_of_the_aircraft_and_only_once() {
    let card = tempfile::tempdir().unwrap();
    let mut flier = Flier::touring();
    let mut file = ChecklistFile::on(card.path().to_owned(), true);
    look(&mut flier, &mut file);
    let aircraft = flier.suite.aircraft.checklists.clone();
    assert_eq!(flier.suite.checks.lists(), Some(&aircraft));
    let names = || fs::read_dir(card.path()).unwrap().count();
    assert_eq!(names(), 1);
    fs::remove_file(card.path().join(NAME)).unwrap();
    look(&mut flier, &mut file);
    assert_eq!(names(), 0);
    assert!(!flier.suite.checks.has_file());

    // Whoever was quicker to put a file there keeps it.
    fs::write(card.path().join("ours.ace"), titled("Ours")).unwrap();
    let mut file = ChecklistFile::on(card.path().to_owned(), true);
    look(&mut flier, &mut file);
    assert_eq!((names(), first(&flier)), (1, Some("Ours")));
}

#[test]
fn a_file_that_cannot_be_used_is_told_of() {
    let card = tempfile::tempdir().unwrap();
    let path = card.path().join(NAME);
    let mut flier = Flier::touring();
    let mut file = ChecklistFile::on(card.path().to_owned(), false);
    let whole = titled("Ours");
    let mut damaged = whole.clone();
    damaged[60] ^= 1;
    let endless = [&whole[..], &vec![0; LONGEST]].concat();
    for (bytes, fault) in [
        (damaged, ChecklistFault::Damaged),
        (whole[..whole.len() / 2].to_vec(), ChecklistFault::Damaged),
        (b"Before Start".to_vec(), ChecklistFault::OtherForm),
        (Vec::new(), ChecklistFault::OtherForm),
        (endless, ChecklistFault::TooLarge),
    ] {
        fs::write(&path, bytes).unwrap();
        look(&mut flier, &mut file);
        assert_eq!(flier.suite.checks.fault(), Some(fault));
        assert_eq!(first(&flier), None);
    }
    // One file is the crew's choice, two are none. What a computer hides there is no second.
    fs::write(&path, &whole).unwrap();
    fs::write(card.path().join("._chklist.ace"), "").unwrap();
    fs::create_dir(card.path().join("folder.ace")).unwrap();
    look(&mut flier, &mut file);
    assert_eq!(first(&flier), Some("Ours"));
    let other = card.path().join("other.ace");
    fs::write(&other, &whole).unwrap();
    look(&mut flier, &mut file);
    let several = Some(ChecklistFault::Several);
    assert_eq!((flier.suite.checks.fault(), first(&flier)), (several, None));
    fs::remove_file(other).unwrap();
    look(&mut flier, &mut file);
    assert_eq!(first(&flier), Some("Ours"));
}
