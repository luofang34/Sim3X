//! When the messages are due (190-01004-03 Rev. P, sec. 14.8, and 190-02046-01 Rev. A, sec. 8.7).

extern crate std;

use std::string::{String, ToString};
use std::vec::Vec;

use super::*;

const NOON_S: f64 = 20_812.5 * 86_400.0;

fn at(later_s: f64) -> Option<Seconds> {
    Seconds::new(NOON_S + later_s).ok()
}

/// A message with so many seconds on its timer.
fn timed(words: &str, kind: ReminderKind, timer_s: f64) -> Reminder {
    let reminder = Reminder {
        words: Text::new(words).unwrap(),
        kind,
        timer: TimerTime::over(timer_s),
        ..Reminder::default()
    };
    reminder.begun()
}

/// An event so many seconds after noon.
fn event(words: &str, later_s: f64) -> Reminder {
    let mut reminder = timed(words, ReminderKind::Event, 0.0);
    reminder.set_at(at(later_s).unwrap());
    reminder
}

fn only(reminder: Reminder) -> Reminders {
    let mut reminders = Reminders::default();
    reminders.put(0, Some(reminder));
    reminders
}

fn is_due(reminders: &Reminders) -> bool {
    reminders.get(0).unwrap().is_due()
}

fn left(reminders: &Reminders, now: Option<Seconds>) -> Option<String> {
    let left = reminders.get(0).unwrap().remaining(now);
    left.map(|left| left.to_string())
}

#[test]
fn a_one_time_message_is_due_when_its_timer_has_run_out_and_again_at_each_start() {
    let mut reminders = only(timed("OIL", ReminderKind::OneTime, 10.0));
    reminders.pass(9.75, None);
    assert!(!is_due(&reminders));
    // A second counts until it is over.
    assert_eq!(left(&reminders, None).unwrap(), "00:00:01");
    reminders.pass(0.25, None);
    assert!(is_due(&reminders));
    assert_eq!(left(&reminders, None).unwrap(), "00:00:00");
    reminders.pass(100.0, None);
    assert_eq!(left(&reminders, None).unwrap(), "00:00:00");
    reminders.read(0);
    reminders.pass(100.0, None);
    assert!(!is_due(&reminders));
    for _ in 0..2 {
        reminders.begin();
        reminders.pass(0.25, None);
        assert!(is_due(&reminders));
        reminders.read(0);
        assert!(!is_due(&reminders));
    }
}

#[test]
fn a_start_makes_no_message_due_whose_timer_still_runs() {
    let mut reminders = only(timed("OIL", ReminderKind::OneTime, 10.0));
    reminders.pass(4.0, None);
    reminders.read(0);
    reminders.begin();
    assert!(!is_due(&reminders));
    assert_eq!(left(&reminders, None).unwrap(), "00:00:06");
}

#[test]
fn a_periodic_message_is_due_each_time_and_its_timer_goes_on_by_itself() {
    let mut reminders = only(timed("TANKS", ReminderKind::Periodic, 10.0));
    reminders.pass(10.0, None);
    assert!(is_due(&reminders));
    assert_eq!(left(&reminders, None).unwrap(), "00:00:10");
    // It counts while the message waits to be read.
    reminders.pass(4.0, None);
    assert_eq!(left(&reminders, None).unwrap(), "00:00:06");
    reminders.read(0);
    reminders.begin();
    assert!(!is_due(&reminders));
    assert_eq!(left(&reminders, None).unwrap(), "00:00:06");
    // The two seconds beyond the end count for the next time.
    reminders.pass(8.0, None);
    assert!(is_due(&reminders));
    assert_eq!(left(&reminders, None).unwrap(), "00:00:08");
    // A step of more than a whole count begins with a new one.
    reminders.pass(1_000.0, None);
    assert_eq!(left(&reminders, None).unwrap(), "00:00:10");
}

#[test]
fn an_event_is_due_from_its_moment_on_and_once() {
    let mut reminders = only(event("PLAN", 60.0));
    reminders.pass(0.25, at(59.75));
    assert!(!is_due(&reminders));
    assert_eq!(left(&reminders, at(59.75)).unwrap(), "00:00:01");
    // Without the time nothing is known of it, however long that takes.
    reminders.pass(1_000.0, None);
    assert!(!is_due(&reminders));
    assert_eq!(left(&reminders, None), None);
    reminders.pass(0.25, at(60.0));
    assert!(is_due(&reminders));
    assert_eq!(left(&reminders, at(90.0)).unwrap(), "00:00:00");
    reminders.read(0);
    reminders.begin();
    reminders.pass(0.25, at(90.0));
    assert!(!is_due(&reminders));
}

#[test]
fn an_event_that_fell_into_the_time_without_power_is_due_at_the_start() {
    let mut reminders = only(event("PLAN", 60.0));
    reminders.pass(0.25, at(0.0));
    reminders.begin();
    reminders.pass(0.25, at(7_200.0));
    assert!(is_due(&reminders));
}

#[test]
fn what_nobody_has_read_waits_over_a_start() {
    for reminder in [
        timed("OIL", ReminderKind::OneTime, 1.0),
        timed("TANKS", ReminderKind::Periodic, 1.0),
        event("PLAN", 1.0),
    ] {
        let mut reminders = only(reminder);
        reminders.pass(1.0, at(1.0));
        reminders.begin();
        assert!(is_due(&reminders), "{:?}", reminder.kind);
    }
}

#[test]
fn what_is_due_stands_first_and_the_others_in_the_order_of_their_places() {
    let mut reminders = Reminders::default();
    let timers = [30.0, 5.0, 40.0, 8.0];
    for (place, timer_s) in timers.into_iter().enumerate() {
        let reminder = timed("NOTE", ReminderKind::OneTime, timer_s);
        reminders.put(place, Some(reminder));
    }
    let order = |reminders: &Reminders| -> Vec<usize> {
        reminders.listed().map(|(place, _)| place).collect()
    };
    assert_eq!(order(&reminders), [0, 1, 2, 3]);
    reminders.pass(10.0, None);
    assert_eq!(order(&reminders), [1, 3, 0, 2]);
    reminders.read(1);
    assert_eq!(order(&reminders), [3, 0, 1, 2]);
    assert_eq!(reminders.free(), Some(4));
    assert_eq!(reminders.count(), 4);
}
