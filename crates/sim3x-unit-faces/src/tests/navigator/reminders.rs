//! The pages for the messages that the crew writes for itself (190-01004-03 Rev. P, sec. 14.8).

use sim_glass::Theme;
use sim3x_navigator::{
    HomeKey, ReminderKey, ReminderKind, ReminderTouch, Touch, UtilityKey, UtilityTouch, WhenTouch,
};

use super::super::ink::lies_in;
use super::bench::Bench;
use super::planning::{does, press, then};
use super::{Shots, ink};
use crate::navigator::touched;

const CREATE: Touch = reminder(ReminderTouch::Create);
const WORDS: Touch = reminder(ReminderTouch::Words);
const KIND: Touch = reminder(ReminderTouch::Kind);
const TIMER: Touch = reminder(ReminderTouch::Timer);
const DATE: Touch = Touch::Utility(UtilityTouch::When(WhenTouch::Date));
const TIME: Touch = Touch::Utility(UtilityTouch::When(WhenTouch::Time));

const fn reminder(touch: ReminderTouch) -> Touch {
    Touch::Utility(UtilityTouch::Reminder(touch))
}

const fn key(key: ReminderKey) -> Touch {
    reminder(ReminderTouch::Key(key))
}

fn begun() -> Bench {
    let key = Touch::Utility(UtilityTouch::Key(UtilityKey::ScheduledMessages));
    then(Bench::new(), &[Touch::Home(HomeKey::Utilities), key])
}

fn typed(bench: Bench, words: &str) -> Bench {
    let signs: Vec<_> = words.chars().map(Touch::Sign).collect();
    then(bench, &signs)
}

/// The page with a message of these words, which is shown in this way.
fn written(bench: Bench, words: &str, kind: ReminderKind) -> Bench {
    let bench = typed(then(bench, &[CREATE, WORDS]), words);
    let choose = reminder(ReminderTouch::Choose(kind));
    then(bench, &[Touch::Enter, KIND, choose])
}

/// The same with these figures typed behind `key`.
fn set(bench: Bench, key: Touch, digits: &[u8]) -> Bench {
    let digits: Vec<_> = digits.iter().copied().map(Touch::Digit).collect();
    let bench = then(then(bench, &[key]), &digits);
    then(bench, &[Touch::Enter])
}

/// Fig. 14-51.
fn sample() -> Bench {
    let bench = written(begun(), "CHECK FUEL", ReminderKind::Periodic);
    set(bench, TIMER, &[1, 0, 0])
}

/// One of each kind after a quarter of a minute.
fn several() -> Bench {
    let bench = then(sample(), &[Touch::Enter]);
    let bench = written(bench, "SWITCH FUEL TANKS 12", ReminderKind::OneTime);
    let bench = set(bench, TIMER, &[3, 0, 0, 0]);
    let bench = then(bench, &[Touch::Enter]);
    let bench = written(bench, "CLOSE FLIGHT PLAN", ReminderKind::Event);
    let bench = set(bench, TIME, &[2, 3, 5, 9]);
    let mut bench = then(bench, &[Touch::Enter]);
    bench.wait(15.0);
    bench
}

fn full() -> Bench {
    (0..10).fold(begun(), |bench, nth| {
        let bench = written(bench, &format!("NOTE {nth}"), ReminderKind::OneTime);
        then(set(bench, TIMER, &[1, 0, 0]), &[Touch::Enter])
    })
}

fn menu() -> Bench {
    then(several(), &[reminder(ReminderTouch::Open(0))])
}

/// The list with what the unit tells, after one of them was due.
fn due() -> Bench {
    let mut bench = several();
    bench.wait(31.0);
    bench.inputs.faults.fan = true;
    bench.wait(0.25);
    then(bench, &[Touch::Messages])
}

pub(super) fn shots() -> Shots {
    let shots = [
        ("begun", begun()),
        ("new", then(begun(), &[CREATE])),
        (
            "words",
            typed(then(begun(), &[CREATE, WORDS]), "CHECK FUEL"),
        ),
        ("kinds", then(sample(), &[KIND])),
        ("timer", then(sample(), &[TIMER])),
        ("sample", sample()),
        (
            "event",
            written(begun(), "CLOSE FLIGHT PLAN", ReminderKind::Event),
        ),
        ("several", several()),
        ("full", full()),
        ("menu", menu()),
        ("asks", then(menu(), &[key(ReminderKey::Delete)])),
        ("edited", then(menu(), &[key(ReminderKey::Edit)])),
        ("due", due()),
    ];
    shots
        .into_iter()
        .map(|(name, bench)| (format!("scheduled_{name}"), bench))
        .collect()
}

// Fig. 14-49
#[test]
fn the_key_for_a_new_message_stands_under_the_names_of_the_columns() {
    let bench = begun();
    does(
        &bench,
        &[
            ("Utilities - Scheduled Messages", None),
            ("Message", None),
            ("Remaining", None),
            ("Create Scheduled Message", Some(CREATE)),
        ],
    );
    let page = ink(&bench);
    let at = |word: &str| page.word(word).over.centre();
    assert!(at("Message").x < at("Create Scheduled Message").x);
    assert!(at("Create Scheduled Message").x < at("Remaining").x);
    assert!(at("Remaining").y < at("Create Scheduled Message").y);
    // The feet of the letters end above the key.
    let screen = bench.unit.screen().unwrap();
    let under = page.word("Message").over.bottom() + 4.0;
    assert_eq!(touched(&screen, [at("Message").x, under]), None);
    assert_eq!(
        ink(&full()).word("Create Scheduled Message").colour,
        Theme::DISABLED
    );
}

// Fig. 14-49
#[test]
fn each_message_stands_beside_what_is_left_and_leads_to_its_menu() {
    let bench = several();
    let page = ink(&bench);
    let rows = [
        ("CHECK FUEL", "00:00:30"),
        ("SWITCH FUEL TANKS 12", "00:29:38"),
        ("CLOSE FLIGHT PLAN", "11:59:00"),
    ];
    for (place, (words, left)) in rows.into_iter().enumerate() {
        let open = Some(reminder(ReminderTouch::Open(place)));
        does(&bench, &[(words, open), (left, open)]);
        let [words, left] = [words, left].map(|word| page.word(word).over);
        assert!(words.right() < left.x, "{place}");
        assert!((words.centre().y - left.centre().y).abs() < 1.0, "{place}");
    }
}

// Fig. 14-50 and 14-51
#[test]
fn a_message_is_written_with_the_keys_of_the_figure() {
    does(
        &then(begun(), &[CREATE]),
        &[
            ("Create Scheduled Message", None),
            ("__________", Some(WORDS)),
            ("One Time", Some(KIND)),
            ("00:00:00", Some(TIMER)),
            ("Cancel", Some(Touch::Back)),
            ("Enter", None),
        ],
    );
    let bench = sample();
    does(
        &bench,
        &[
            ("CHECK FUEL", Some(WORDS)),
            ("Periodic", Some(KIND)),
            ("00:01:00", Some(TIMER)),
            ("Enter", Some(Touch::Enter)),
        ],
    );
    let page = ink(&bench);
    let at = |word: &str| page.word(word).over.centre();
    assert!(at("Message").x < at("Type").x);
    assert!(at("Type").y < at("CHECK FUEL").y && at("CHECK FUEL").y < at("Timer").y);
    for value in ["CHECK FUEL", "Periodic", "00:01:00"] {
        assert_eq!(page.word(value).colour, Theme::CYAN, "{value}");
    }
}

// Fig. 14-50
#[test]
fn enter_is_lit_before_there_is_anything_to_keep() {
    let empty = then(begun(), &[CREATE]);
    let past = written(begun(), "CLOSE FLIGHT PLAN", ReminderKind::Event);
    for bench in [empty, past] {
        does(&bench, &[("Enter", None)]);
        assert_eq!(ink(&bench).word("Enter").colour, Theme::WHITE);
    }
    let keypad = then(begun(), &[CREATE, WORDS]);
    assert_eq!(ink(&keypad).word("Enter").colour, Theme::DISABLED);
}

// 190-02046-01 Rev. A, sec. 8.7
#[test]
fn an_event_has_a_date_and_a_time_in_the_place_of_the_timer() {
    let bench = written(begun(), "OIL", ReminderKind::Event);
    does(
        &bench,
        &[("25-DEC-26", Some(DATE)), ("12:00 UTC", Some(TIME))],
    );
    assert!(!ink(&bench).says("Timer"));
    let mut nowhen = bench;
    nowhen.inputs.satellites.clock = None;
    nowhen.wait(0.25);
    does(
        &nowhen,
        &[("Date", None), ("Time", None), ("OIL", Some(WORDS))],
    );
}

#[test]
fn the_way_that_is_chosen_has_another_ground_than_the_others() {
    let bench = then(sample(), &[KIND]);
    let page = ink(&bench);
    let ground = |word: &str| -> Vec<_> {
        let over = page.word(word).over;
        let fills = page.fills.iter().filter(|fill| lies_in(over, fill.over));
        fills.map(|fill| fill.colour).collect()
    };
    assert_eq!(ground("One Time"), ground("Event"));
    assert_ne!(ground("Periodic"), ground("Event"));
    for kind in ReminderKind::ALL {
        let choose = reminder(ReminderTouch::Choose(*kind));
        does(&bench, &[(kind.as_str(), Some(choose))]);
    }
}

// 190-02327-03 Rev. H, "Modifying Scheduled Messages"
#[test]
fn the_menu_names_the_message_and_asks_before_it_is_deleted() {
    let bench = menu();
    let edit = Some(key(ReminderKey::Edit));
    does(
        &bench,
        &[
            ("Message Options", None),
            ("CHECK FUEL", None),
            ("Edit Message", edit),
            ("Reset Timer", Some(key(ReminderKey::Reset))),
            ("Delete Message", Some(key(ReminderKey::Delete))),
        ],
    );
    let mut asks = then(bench, &[key(ReminderKey::Delete)]);
    let accept = reminder(ReminderTouch::Accept);
    does(
        &asks,
        &[
            ("Delete Message?", None),
            ("CHECK FUEL", None),
            ("OK", Some(accept)),
        ],
    );
    press(&mut asks, accept);
    assert!(!ink(&asks).says("CHECK FUEL"));
    // An event has no timer to begin again.
    let last = reminder(ReminderTouch::Open(2));
    does(&asks, &[("CLOSE FLIGHT PLAN", Some(last))]);
    does(
        &then(asks, &[last]),
        &[("Reset Timer", None), ("Edit Message", edit)],
    );
}

// 190-02327-03 Rev. H, "Pilot-specified Advisories"
#[test]
fn one_that_is_due_stands_with_its_words_in_the_list_of_what_the_unit_tells() {
    let page = ink(&due());
    let at = |word: &str| page.word(word).over;
    let [title, words] = ["SCHEDULED MESSAGE", "CHECK FUEL"].map(at);
    assert!(title.y < words.y && (title.x - words.x).abs() < 1.0);
    assert!(title.h > words.h, "its words are the text under the title");
    assert!(at("COOLING FAN").y < title.y, "the newest stands first");
    for other in ["SWITCH FUEL TANKS 12", "CLOSE FLIGHT PLAN"] {
        assert!(!page.says(other), "{other}");
    }
}
