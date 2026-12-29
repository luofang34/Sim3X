//! The pages for a frequency of the crew on the screen.

use super::*;

/// The list of the crew in the search, which is empty.
fn list() -> Bench {
    Bench::new()
        .pressed(Key::UpperSoft)
        .act(&[Action::Outer(1)])
}

/// The form for a new frequency, out of the search.
fn form() -> Bench {
    list().pressed(Key::DoubleKnob)
}

/// The form with a name that is being entered.
fn typing() -> Bench {
    let named = form().act(&[Action::Outer(2)]).pressed(Key::DoubleKnob);
    named.act(&[
        Action::Inner(1),
        Action::Inner(23),
        Action::Outer(1),
        Action::Inner(13),
        Action::Outer(1),
    ])
}

/// The list with one that is kept.
fn listed() -> Bench {
    typing()
        .pressed(Key::DoubleKnob)
        .act(&[Action::Outer(1)])
        .pressed(Key::DoubleKnob)
}

/// The form of one that is kept, with its name.
fn changing() -> Bench {
    listed().pressed(Key::UpperSoft)
}

fn removing() -> Bench {
    changing().act(&[Action::Outer(4)]).pressed(Key::DoubleKnob)
}

fn removing_all() -> Bench {
    removing().act(&[Action::Outer(1)]).pressed(Key::DoubleKnob)
}

pub(super) fn shots() -> Vec<(&'static str, Bench)> {
    vec![
        ("second_radio_find_user_none", list()),
        ("second_radio_find_user", listed()),
        ("second_radio_user_new", form()),
        ("second_radio_user_name", typing()),
        ("second_radio_user_edit", changing()),
        ("second_radio_user_delete", removing()),
        ("second_radio_user_delete_all", removing_all()),
    ]
}

#[test]
fn every_page_of_a_frequency_of_the_crew_says_what_it_is_for() {
    for (bench, words) in [
        (list(), ["New frequency", "Push to add"]),
        (listed(), ["132.800", "XM"]),
        (form(), ["Add User Frequency", "Save"]),
        (changing(), ["Edit User Frequency", "Delete"]),
        (removing(), ["Confirm Delete", "Delete All Frequencies"]),
        (removing_all(), ["Delete all COM", "User Frequencies?"]),
    ] {
        let ink = bench.ink();
        for word in words {
            assert!(ink.says(word), "{word} among {:?}", ink.words);
        }
    }
}
