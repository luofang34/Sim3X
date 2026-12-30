//! The pages and the keys that work on them: 190-01499-00 Rev. H, sec. 2.4 and 3.

use super::*;
use crate::{FlightIdChoice, Page, PageSetup};

mod flight_ids;
mod messages;
mod monitor;
mod system;
mod timers;

/// Everything that an installer can allow the crew.
fn open() -> Setup {
    Setup {
        pages: PageSetup {
            edits_flight_id: true,
            switches_broadcast: true,
            ..PageSetup::default()
        },
        ..Setup::default()
    }
}

/// A unit on the ground that allows everything.
fn parked() -> Transponder {
    let mut unit = unit_with(open());
    unit.step(&at(Place::Ground), STEP_S);
    unit
}

fn page(unit: &Transponder) -> Page {
    unit.screen().unwrap().page
}

fn place(unit: &Transponder) -> [usize; 2] {
    unit.screen().unwrap().place
}

/// Presses `keys` one after the other, each of which does something.
fn press_all(unit: &mut Transponder, keys: &[Key]) {
    for key in keys {
        assert_eq!(press(unit, *key), Ok(()), "{key:?}");
    }
}

const UP: Key = Key::Digit(8);
const DOWN: Key = Key::Digit(9);

/// `unit` on the page that stands so many below the first one of this group.
fn turned_to(mut unit: Transponder, group: usize, nth: usize) -> Transponder {
    for _ in 0..group {
        press_all(&mut unit, &[Key::Function]);
    }
    for _ in 0..nth {
        press_all(&mut unit, &[DOWN]);
    }
    assert_eq!(place(&unit)[0], nth);
    unit
}

/// Table 2-4.
#[test]
fn the_function_key_goes_round_four_groups() {
    let mut unit = parked();
    let first = page(&unit);
    assert_eq!(first, Page::FlightId(FlightId::new("TEST12").unwrap()));
    let mut seen = Vec::new();
    for _ in 0..4 {
        seen.push((page(&unit), place(&unit)));
        press_all(&mut unit, &[Key::Function]);
    }
    assert_eq!(page(&unit), first, "and begins again");
    assert_eq!(seen[1], (Page::UpCounter(0), [0, 4]));
    assert_eq!(seen[2], (Page::PressureAltitude(Some(5_500)), [0, 3]));
    assert!(matches!(seen[3], (Page::Backlight(_), [0, 4])));
}

/// Table 2-4, and the pages of each group in sec. 3.1 to 3.4.
#[test]
fn eight_goes_up_and_nine_down_from_the_first_page_of_a_group_to_the_last() {
    for (group, many) in [2, 4, 3, 4].into_iter().enumerate() {
        let mut unit = turned_to(parked(), group, 0);
        let mut down = Vec::new();
        for nth in 0..many {
            assert_eq!(place(&unit), [nth, many]);
            down.push(page(&unit));
            let is_last = nth + 1 == many;
            assert_eq!(press(&mut unit, DOWN).is_err(), is_last, "{group} {nth}");
        }
        for (nth, before) in down.iter().enumerate().rev() {
            assert_eq!(page(&unit), *before);
            assert_eq!(press(&mut unit, UP).is_err(), nth == 0, "{group} {nth}");
        }
    }
}

/// Sec. 3: the function used last in each group is something that the unit has.
#[test]
fn a_group_has_the_page_that_was_used_last_in_it() {
    let mut unit = turned_to(parked(), 1, 3);
    press_all(&mut unit, &[Key::Function, DOWN]);
    press_all(&mut unit, &[Key::Function, Key::Function, Key::Function]);
    assert_eq!(page(&unit), Page::TripTimer(0));
}

/// Sec. 3: unless it is configured otherwise.
#[test]
fn at_power_on_it_begins_with_its_first_page() {
    let mut unit = turned_to(parked(), 2, 1);
    unit.step(&DARK, STEP_S);
    unit.step(&at(Place::Ground), STEP_S);
    assert_eq!(place(&unit), [0, 2]);
    assert!(matches!(page(&unit), Page::FlightId(_)));
}

/// Sec. 3: when enabled by installation configuration, the last menu group and per-group page
/// are saved and restored across power cycles.
#[test]
fn last_page_persists_across_power_cycle_when_configured() {
    let mut setup = open();
    setup.pages.restores_last_page = true;
    let mut unit = unit_with(setup);
    unit.step(&at(Place::Ground), STEP_S);
    let mut unit = turned_to(unit, 2, 1);
    assert!(matches!(page(&unit), Page::AltitudeMonitor { .. }));
    unit.step(&DARK, STEP_S);
    unit.step(&at(Place::Ground), STEP_S);
    assert_eq!(place(&unit), [1, 3]);
    assert!(matches!(page(&unit), Page::AltitudeMonitor { .. }));

    // Fresh instance built from persisted memory restores the same group and page.
    let mut restored = Transponder::new(setup, unit.memory());
    restored.step(&at(Place::Ground), STEP_S);
    assert_eq!(place(&restored), [1, 3]);
    assert!(matches!(page(&restored), Page::AltitudeMonitor { .. }));
}

/// Table 2-4: it leaves the menus.
#[test]
fn clear_leaves_a_page_that_has_nothing_to_take_back() {
    for (group, nth) in [
        (0, 1),
        (2, 0),
        (2, 1),
        (2, 2),
        (3, 0),
        (3, 1),
        (3, 2),
        (3, 3),
    ] {
        let mut unit = turned_to(parked(), group, nth);
        press_all(&mut unit, &[Key::Clear]);
        assert!(matches!(page(&unit), Page::FlightId(_)), "{group} {nth}");
    }
    assert_eq!(press(&mut parked(), Key::Clear), Err(Refused::KeyInhibited));
}

/// Sec. 2.3: the keys from 0 to 7 enter a code whatever page there is, and until it is entered
/// or given up the two with the arrows turn nothing.
#[test]
fn a_code_is_entered_beside_any_page() {
    let mut unit = turned_to(parked(), 2, 1);
    let before = page(&unit);
    dial(&mut unit, &[4, 2]);
    for key in [UP, DOWN] {
        assert_eq!(press(&mut unit, key), Err(Refused::KeyInhibited));
    }
    press_all(&mut unit, &[Key::Function]);
    dial(&mut unit, &[7]);
    press_all(&mut unit, &[Key::Function, Key::Function, Key::Function]);
    assert_eq!(page(&unit), before);
    dial(&mut unit, &[1]);
    assert_eq!(code_of(&unit), code(0o4271));
    press_all(&mut unit, &[UP]);
}

/// Sec. 3.1 and 7.1.
#[test]
fn the_broadcast_is_switched_on_its_page_where_the_installer_allows_it() {
    let mut unit = turned_to(parked(), 0, 1);
    let shows = |unit: &Transponder, is_on, is_chosen| {
        assert_eq!(page(unit), Page::Broadcast { is_on, is_chosen });
        assert_eq!(state(unit).broadcasts, is_on);
        assert_eq!(unit.screen().unwrap().is_silent, !is_on);
    };
    shows(&unit, true, false);
    assert_eq!(press(&mut unit, Key::Enter), Err(Refused::KeyInhibited));
    press_all(&mut unit, &[Key::Cursor]);
    shows(&unit, true, true);
    press_all(&mut unit, &[Key::Enter]);
    shows(&unit, false, false);
    assert_eq!(unit.broadcast(), None);
    press_all(&mut unit, &[Key::Mode(STANDBY)]);
    assert!(!unit.screen().unwrap().is_silent, "nor does it answer");
    press_all(&mut unit, &[Key::Mode(ON), Key::Cursor, Key::Enter]);
    shows(&unit, true, false);

    let mut unit = turned_to(placed(ALTITUDE, Place::Ground), 0, 1);
    for key in [Key::Cursor, Key::Enter] {
        assert_eq!(press(&mut unit, key), Err(Refused::KeyInhibited));
    }
}

/// Every page and every place of the cursor, by all the ways through them that are this long: a
/// key that is refused changes nothing, and no key leads where nothing can be shown.
#[test]
fn a_key_that_is_refused_on_any_page_changes_nothing() {
    let keys = [Key::Function, Key::Enter, Key::Cursor, Key::Clear, UP, DOWN];
    let mut units = Vec::from([parked()]);
    for _ in 0..5 {
        let mut next = Vec::new();
        for unit in &units {
            for key in keys {
                let mut after = *unit;
                if press(&mut after, key).is_err() {
                    assert_eq!(after, *unit, "{key:?}");
                } else if !next.contains(&after) {
                    next.push(after);
                }
                let [nth, many] = place(&after);
                assert!(nth < many);
            }
        }
        units = next;
    }
    assert!(units.len() > 100, "{}", units.len());
}
