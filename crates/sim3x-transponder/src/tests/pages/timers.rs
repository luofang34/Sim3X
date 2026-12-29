//! The timers: 190-01499-00 Rev. H, sec. 3.2.

use super::*;

const GROUND: Inputs = DARK;

/// Whole seconds that a page with a timer shows.
fn seconds(unit: &Transponder) -> u32 {
    match page(unit) {
        Page::UpCounter(seconds) | Page::FlightTimer(seconds) | Page::TripTimer(seconds) => seconds,
        Page::DownCounter { left_s, .. } => left_s,
        other => panic!("{other:?}"),
    }
}

/// The unit at the timer that counts down, set to two seconds.
fn set_to_two() -> Transponder {
    let mut unit = turned_to(parked(), 1, 1);
    press_all(&mut unit, &[Key::Cursor]);
    press_all(&mut unit, &[0, 0, 0, 0, 0, 2].map(Key::Digit));
    press_all(&mut unit, &[Key::Enter]);
    unit
}

#[test]
fn the_one_that_counts_up_is_started_stopped_and_set_back() {
    let mut unit = turned_to(parked(), 1, 0);
    run(&mut unit, &at(Place::Ground), 3.0);
    assert_eq!(seconds(&unit), 0);
    press_all(&mut unit, &[Key::Enter]);
    run(&mut unit, &at(Place::Ground), 3.875);
    assert_eq!(seconds(&unit), 3);
    press_all(&mut unit, &[Key::Enter]);
    run(&mut unit, &at(Place::Ground), 3.0);
    assert_eq!(seconds(&unit), 3, "it stands");
    press_all(&mut unit, &[Key::Enter, Key::Function]);
    run(&mut unit, &at(Place::Ground), 2.0);
    press_all(&mut unit, &[Key::Function; 3]);
    assert_eq!(seconds(&unit), 5, "it goes on behind another page");
    press_all(&mut unit, &[Key::Clear]);
    assert_eq!(seconds(&unit), 0);
    run(&mut unit, &at(Place::Ground), 2.0);
    assert_eq!(seconds(&unit), 2);
}

#[test]
fn a_timer_stops_where_there_is_no_more_room() {
    let mut unit = turned_to(parked(), 1, 0);
    press_all(&mut unit, &[Key::Enter]);
    unit.step(&at(Place::Ground), 1.0e9);
    assert_eq!(seconds(&unit), 100 * 3_600 - 1);
}

/// Table 2-4: 8 and 9 are figures here.
#[test]
fn a_time_is_entered_for_the_one_that_counts_down() {
    let mut unit = turned_to(parked(), 1, 1);
    assert_eq!(
        press(&mut unit, Key::Enter),
        Err(Refused::KeyInhibited),
        "nothing to count"
    );
    press_all(&mut unit, &[Key::Cursor]);
    assert_eq!(page(&unit), Page::DownCounterEntry([None; 6]));
    press_all(&mut unit, &[Key::Digit(8), Key::Digit(9)]);
    assert_eq!(
        press(&mut unit, Key::Digit(6)),
        Err(Refused::KeyInhibited),
        "minutes"
    );
    press_all(&mut unit, &[Key::Digit(5), Key::Digit(9)]);
    let entered = [Some(8), Some(9), Some(5), Some(9), None, None];
    assert_eq!(page(&unit), Page::DownCounterEntry(entered));
    press_all(&mut unit, &[Key::Clear, Key::Digit(7), Key::Enter]);
    assert_eq!(seconds(&unit), 89 * 3_600 + 57 * 60);
    assert_eq!(code_of(&unit), Code::VISUAL, "no figure went to the code");

    // Given up, it stays as it was.
    press_all(&mut unit, &[Key::Cursor, Key::Digit(1), Key::Cursor]);
    assert_eq!(seconds(&unit), 89 * 3_600 + 57 * 60);
    press_all(&mut unit, &[Key::Cursor, Key::Clear]);
    assert_eq!(seconds(&unit), 89 * 3_600 + 57 * 60);
}

#[test]
fn it_counts_down_stops_goes_on_and_is_set_back() {
    let mut unit = set_to_two();
    run(&mut unit, &at(Place::Ground), 5.0);
    assert_eq!(seconds(&unit), 2, "it waits");
    press_all(&mut unit, &[Key::Enter]);
    run(&mut unit, &at(Place::Ground), 0.5);
    assert_eq!(seconds(&unit), 2);
    run(&mut unit, &at(Place::Ground), 0.75);
    press_all(&mut unit, &[Key::Enter]);
    run(&mut unit, &at(Place::Ground), 5.0);
    assert_eq!(seconds(&unit), 1);
    press_all(&mut unit, &[Key::Clear]);
    assert_eq!(seconds(&unit), 2);
}

#[test]
fn at_its_end_its_page_comes_up_and_flashes_until_a_key_says_that_it_was_seen() {
    let mut unit = set_to_two();
    press_all(&mut unit, &[Key::Enter, Key::Function]);
    run(&mut unit, &at(Place::Ground), 1.875);
    assert!(matches!(page(&unit), Page::PressureAltitude(_)));
    unit.step(&at(Place::Ground), STEP_S);
    let mut lit = Vec::new();
    for _ in 0..16 {
        match page(&unit) {
            Page::DownCounter { left_s: 0, is_lit } => lit.push(is_lit),
            other => panic!("{other:?}"),
        }
        unit.step(&at(Place::Ground), STEP_S);
    }
    assert_eq!(lit.iter().filter(|is_lit| **is_lit).count(), 8, "{lit:?}");
    for key in [Key::Enter, Key::Clear] {
        let mut unit = unit;
        press_all(&mut unit, &[key]);
        run(&mut unit, &at(Place::Ground), 0.625);
        let waiting = Page::DownCounter {
            left_s: 2,
            is_lit: true,
        };
        assert_eq!(page(&unit), waiting);
    }
}

/// What goes with the flight: the first counts from the last take-off, and the other all the time
/// in the air since it was set back.
#[test]
fn two_of_them_start_and_stop_with_the_flight() {
    let mut unit = parked();
    let shown = |unit: &Transponder| [2, 3].map(|nth| seconds(&turned_to(*unit, 1, nth)));
    run(&mut unit, &at(Place::Ground), 9.0);
    assert_eq!(shown(&unit), [0, 0]);
    run(&mut unit, &at(Place::Air), 5.0);
    run(&mut unit, &at(Place::Ground), 9.0);
    assert_eq!(shown(&unit), [5, 5]);
    run(&mut unit, &at(Place::Air), 3.0);
    assert_eq!(shown(&unit), [3, 8]);
    let mut trip = turned_to(unit, 1, 3);
    press_all(&mut trip, &[Key::Clear]);
    run(&mut trip, &at(Place::Air), 4.0);
    assert_eq!(seconds(&trip), 4, "since it was set back");
    let mut flight = turned_to(unit, 1, 2);
    press_all(&mut flight, &[Key::Enter]);
    run(&mut flight, &at(Place::Air), 4.0);
    assert_eq!(seconds(&flight), 3, "stopped by hand");
}

/// The trip timer counts until it is set back, which the supply does not do.
#[test]
fn only_the_trip_timer_outlasts_the_supply() {
    let mut unit = parked();
    run(&mut unit, &at(Place::Air), 5.0);
    run(&mut unit, &at(Place::Ground), 1.0);
    unit.step(&GROUND, STEP_S);
    unit.step(&at(Place::Ground), STEP_S);
    assert_eq!(
        [0, 1, 2, 3].map(|nth| seconds(&turned_to(unit, 1, nth))),
        [0, 0, 0, 5]
    );
}
