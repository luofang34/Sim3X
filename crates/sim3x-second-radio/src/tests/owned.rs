extern crate std;

use std::borrow::ToOwned;
use std::string::{String, ToString};
use std::vec::Vec;

use super::*;

/// The unit in the list of the crew's own frequencies.
fn listing() -> Bench {
    let mut bench = Bench::new();
    bench.press(Key::UpperSoft).unwrap();
    bench.act(Action::Outer(1)).unwrap();
    let Some(PageView::Search(search)) = bench.page() else {
        panic!("no search");
    };
    assert!(matches!(search.head, Head::Category { name: "User", .. }));
    bench
}

fn shown(bench: &Bench) -> Shown {
    match bench.page() {
        Some(PageView::Search(search)) => search.shown,
        other => panic!("{other:?}"),
    }
}

fn editor(bench: &Bench) -> EditorView {
    match bench.page() {
        Some(PageView::Editor(editor)) => editor,
        other => panic!("{other:?}"),
    }
}

/// The frequency and the name in the form.
fn form(bench: &Bench) -> (u32, String) {
    match editor(bench) {
        EditorView::Form { channel, name, .. } => (channel.khz(), name.iter().collect()),
        other => panic!("{other:?}"),
    }
}

fn marked(bench: &Bench) -> Field {
    match editor(bench) {
        EditorView::Form { marked, .. } => marked,
        other => panic!("{other:?}"),
    }
}

/// What the crew has in its list.
fn list(bench: &Bench) -> Vec<(u32, String)> {
    let own = bench.radio.memory().com.own;
    own.iter()
        .map(|own| (own.channel.khz(), own.name.as_str().to_owned()))
        .collect()
}

fn work(bench: &mut Bench, actions: &[Action]) {
    for action in actions {
        bench.act(*action).unwrap();
    }
}

const PUSH: [Action; 2] = [Action::Down(Key::DoubleKnob), Action::Up(Key::DoubleKnob)];

/// Makes a frequency `megahertz` above the standby, named with the letter `sign` of the
/// alphabet.
fn add(bench: &mut Bench, megahertz: i32, sign: i32) {
    bench.act(Action::Inner(99)).unwrap();
    assert_eq!(shown(bench), Shown::New);
    work(bench, &PUSH);
    work(bench, &[Action::Inner(megahertz), Action::Outer(2)]);
    work(bench, &PUSH);
    bench.act(Action::Inner(sign)).unwrap();
    work(bench, &PUSH);
    bench.act(Action::Outer(1)).unwrap();
    work(bench, &PUSH);
}

// 190-02766-02, "Create COM User Frequencies"
#[test]
fn a_push_at_the_empty_list_makes_a_frequency_with_a_name_of_its_own() {
    let mut bench = listing();
    assert_eq!(shown(&bench), Shown::New);
    work(&mut bench, &PUSH);
    let EditorView::Form { title, fields, .. } = editor(&bench) else {
        panic!("no form");
    };
    assert_eq!(title, "Add User Frequency");
    assert!(
        !fields.contains(&Field::Delete),
        "there is nothing to take out"
    );
    assert_eq!(bench.names(), ["Home", "Cancel"]);
    assert_eq!(form(&bench), (121_900, " ".repeat(10)));
    work(
        &mut bench,
        &[Action::Inner(2), Action::Outer(1), Action::Inner(3)],
    );
    assert_eq!(form(&bench).0, 123_975);
    bench.act(Action::Outer(1)).unwrap();
    work(&mut bench, &PUSH);
    assert_eq!(bench.double(), ["Name", "", "Push ENT"]);
    work(
        &mut bench,
        &[
            Action::Inner(4),
            Action::Outer(1),
            Action::Inner(29),
            Action::Outer(1),
        ],
    );
    work(&mut bench, &[Action::Inner(-10)]);
    work(&mut bench, &PUSH);
    assert_eq!(form(&bench), (123_975, "D20       ".to_owned()));
    bench.act(Action::Outer(9)).unwrap();
    assert_eq!(marked(&bench), Field::Save);
    work(&mut bench, &PUSH);
    let Shown::Frequency { frequency, name } = shown(&bench) else {
        panic!("{:?}", shown(&bench));
    };
    assert_eq!(
        (frequency.to_string().as_str(), name.as_str()),
        ("123.975", "D20")
    );
    assert_eq!(bench.com(), [119_100, 121_900], "it is not tuned by that");
}

#[test]
fn a_push_loads_one_and_they_are_kept_without_power() {
    let mut bench = listing();
    for (megahertz, sign) in [(1, 1), (2, 2)] {
        add(&mut bench, megahertz, sign);
    }
    bench.lose_supply(1.0);
    let expected = [(122_900, "A".to_owned()), (123_900, "B".to_owned())];
    assert_eq!(list(&bench), expected);
    bench.press(Key::UpperSoft).unwrap();
    work(&mut bench, &[Action::Outer(1), Action::Inner(1)]);
    work(&mut bench, &PUSH);
    assert_eq!(bench.com(), [119_100, 123_900]);
    bench.press(Key::Transfer).unwrap();
    let recent = bench.radio.memory().com.recent.iter().next().unwrap();
    assert_eq!(recent.label.as_str(), "B");
}

/// One without a name, or with that of another one, cannot be kept.
#[test]
fn a_name_has_to_be_there_and_to_be_the_only_one_of_its_kind() {
    let mut bench = listing();
    add(&mut bench, 1, 1);
    bench.act(Action::Inner(9)).unwrap();
    work(&mut bench, &PUSH);
    bench.act(Action::Outer(3)).unwrap();
    let is_ready = |bench: &Bench| matches!(editor(bench), EditorView::Form { is_ready: true, .. });
    let save = |bench: &mut Bench| bench.press(Key::DoubleKnob);
    assert!(!is_ready(&bench));
    assert_eq!(save(&mut bench), Err(Refused::KeyInhibited));
    for (sign, expected) in [(1, false), (1, true)] {
        bench.act(Action::Outer(-1)).unwrap();
        work(&mut bench, &PUSH);
        bench.act(Action::Inner(sign)).unwrap();
        work(&mut bench, &PUSH);
        bench.act(Action::Outer(1)).unwrap();
        assert_eq!((is_ready(&bench), form(&bench).0), (expected, 121_900));
        assert_eq!(save(&mut bench).is_ok(), expected);
    }
    assert_eq!(list(&bench).len(), 2);
}

// 190-02766-02, "Create COM User Frequencies"
#[test]
fn there_is_room_for_twenty() {
    let mut bench = listing();
    for sign in 1..=20 {
        add(&mut bench, 0, sign);
    }
    assert_eq!(list(&bench).len(), OWNED);
    bench.act(Action::Inner(99)).unwrap();
    assert!(matches!(shown(&bench), Shown::Frequency { name, .. } if name.as_str() == "T"));
}

// 190-02766-02, "Edit a COM User Frequency"
#[test]
fn the_soft_key_changes_one_that_is_in_the_list() {
    let mut bench = listing();
    assert_eq!(bench.names(), ["Home", "Back"], "nothing to change yet");
    add(&mut bench, 1, 1);
    add(&mut bench, 2, 2);
    bench.act(Action::Inner(-1)).unwrap();
    assert_eq!(bench.names(), ["Edit", "Back"]);
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(form(&bench), (122_900, "A         ".to_owned()));
    work(&mut bench, &[Action::Inner(-4), Action::Outer(3)]);
    work(&mut bench, &PUSH);
    let expected = [(118_900, "A".to_owned()), (123_900, "B".to_owned())];
    assert_eq!(list(&bench), expected);
    assert!(matches!(shown(&bench), Shown::Frequency { name, .. } if name.as_str() == "A"));
}

#[test]
fn cancel_goes_back_by_one_page_and_keeps_nothing() {
    let mut bench = listing();
    add(&mut bench, 1, 1);
    bench.press(Key::UpperSoft).unwrap();
    work(&mut bench, &[Action::Inner(5), Action::Outer(2)]);
    work(&mut bench, &PUSH);
    bench.act(Action::Inner(7)).unwrap();
    assert_eq!(form(&bench).1.trim(), "H");
    bench.press(Key::LowerSoft).unwrap();
    assert_eq!(form(&bench).1.trim(), "A");
    bench.press(Key::LowerSoft).unwrap();
    assert!(matches!(shown(&bench), Shown::Frequency { .. }));
    assert_eq!(list(&bench), [(122_900, "A".to_owned())]);
    // Leaving for the frequencies closes the form as well.
    bench.press(Key::UpperSoft).unwrap();
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(bench.page(), None);
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(bench.searches(), Some(Band::Com));
}

/// A unit with three frequencies, asked whether to take out the second.
fn asked() -> Bench {
    let mut bench = listing();
    for sign in 1..=3 {
        add(&mut bench, sign, sign);
    }
    bench.act(Action::Inner(-1)).unwrap();
    bench.press(Key::UpperSoft).unwrap();
    bench.act(Action::Outer(4)).unwrap();
    assert_eq!(marked(&bench), Field::Delete);
    work(&mut bench, &PUSH);
    bench
}

fn letters(bench: &Bench) -> String {
    list(bench).into_iter().map(|(_, name)| name).collect()
}

// 190-02766-02, "Delete a COM User Frequency"
#[test]
fn one_is_taken_out_only_after_a_question() {
    let mut bench = asked();
    let EditorView::RemoveOne { channel, marked } = editor(&bench) else {
        panic!("no question");
    };
    assert_eq!((channel.khz(), marked), (123_900, Removal::Delete));
    assert_eq!(letters(&bench), "ABC");
    let mut stays = bench;
    stays.act(Action::Inner(-1)).unwrap();
    work(&mut stays, &PUSH);
    assert_eq!((letters(&stays).as_str(), form(&stays).0), ("ABC", 123_900));
    work(&mut bench, &PUSH);
    assert_eq!(letters(&bench), "AC");
    assert!(matches!(shown(&bench), Shown::Frequency { name, .. } if name.as_str() == "C"));
}

// 190-02766-02, "Delete a COM User Frequency"
#[test]
fn all_are_taken_out_only_after_a_second_question() {
    let mut bench = asked();
    bench.act(Action::Inner(1)).unwrap();
    work(&mut bench, &PUSH);
    assert_eq!(editor(&bench), EditorView::RemoveAll { removes: false });
    let mut stays = bench;
    work(&mut stays, &PUSH);
    assert!(matches!(editor(&stays), EditorView::RemoveOne { .. }));
    bench.act(Action::Inner(-1)).unwrap();
    work(&mut bench, &PUSH);
    assert_eq!((letters(&bench).as_str(), shown(&bench)), ("", Shown::New));
}

// 190-02766-02, "Find a NAV Frequency"
#[test]
fn the_list_for_navigation_is_there_and_empty() {
    let mut bench = Bench::new();
    bench.press(Key::DoubleKnob).unwrap();
    bench.press(Key::UpperSoft).unwrap();
    bench.act(Action::Outer(1)).unwrap();
    assert_eq!(shown(&bench), Shown::Why("No user frequencies"));
    assert_eq!(bench.names(), ["Home", "Back"]);
    assert_eq!(bench.press(Key::DoubleKnob), Err(Refused::KeyInhibited));
}
