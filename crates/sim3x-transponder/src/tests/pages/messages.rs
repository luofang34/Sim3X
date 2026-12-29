//! The messages: 190-01499-00 Rev. H, sec. 7.2 and table 7-1.

use super::*;
use crate::Message;

/// Neither a position nor an altitude.
fn cut_off() -> Inputs {
    Inputs {
        display: None,
        position: None,
        ..at(Place::Ground)
    }
}

/// How the sign of a message stands in each of the eight steps of a second.
fn sign(unit: &Transponder, inputs: &Inputs) -> usize {
    let mut unit = *unit;
    let mut lit = 0;
    for _ in 0..8 {
        unit.step(inputs, STEP_S);
        lit += usize::from(unit.screen().unwrap().has_message);
    }
    lit
}

fn read(unit: &Transponder) -> (Message, [bool; 2]) {
    match page(unit) {
        Page::Message {
            message,
            is_above,
            is_below,
        } => (message, [is_above, is_below]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_message_stands_as_long_as_its_cause() {
    let mut unit = turned_to(parked(), 3, 2);
    let count = |unit: &Transponder| match page(unit) {
        Page::Messages { count, .. } => count,
        other => panic!("{other:?}"),
    };
    assert_eq!((count(&unit), sign(&unit, &at(Place::Ground))), (0, 0));
    assert_eq!(press(&mut unit, Key::Cursor), Err(Refused::KeyInhibited));
    let no_altitude = Inputs {
        display: None,
        ..at(Place::Ground)
    };
    unit.step(&no_altitude, STEP_S);
    assert_eq!(count(&unit), 1);
    unit.step(&cut_off(), STEP_S);
    assert_eq!(count(&unit), 3);
    unit.step(&at(Place::Ground), STEP_S);
    assert_eq!((count(&unit), sign(&unit, &at(Place::Ground))), (0, 0));
}

#[test]
fn its_sign_flashes_until_all_that_stand_are_read() {
    let mut unit = turned_to(parked(), 3, 2);
    unit.step(&cut_off(), STEP_S);
    assert_eq!(sign(&unit, &cut_off()), 4);
    press_all(&mut unit, &[Key::Cursor]);
    let chosen = Page::Messages {
        count: 3,
        is_chosen: true,
    };
    assert_eq!(page(&unit), chosen);
    press_all(&mut unit, &[Key::Enter]);
    assert_eq!(read(&unit), (Message::TrafficAlerting, [false, true]));
    press_all(&mut unit, &[DOWN]);
    assert_eq!(read(&unit), (Message::PositionInput, [true, true]));
    assert_eq!(sign(&unit, &cut_off()), 4, "one is left");
    press_all(&mut unit, &[DOWN]);
    assert_eq!(read(&unit), (Message::PressureAltitude, [true, false]));
    assert_eq!(press(&mut unit, DOWN), Err(Refused::KeyInhibited));
    assert_eq!(sign(&unit, &cut_off()), 8, "it stands still");
    press_all(&mut unit, &[Key::Clear]);
    assert!(matches!(page(&unit), Page::Messages { count: 3, .. }));

    // One that comes again is new.
    unit.step(&at(Place::Ground), STEP_S);
    unit.step(&cut_off(), STEP_S);
    assert_eq!(sign(&unit, &cut_off()), 4);
}

/// The installer can have the sign stand still.
#[test]
fn a_sign_that_does_not_flash_is_always_there() {
    let mut setup = open();
    setup.pages.message_flashes = false;
    let mut unit = unit_with(setup);
    unit.step(&cut_off(), STEP_S);
    assert_eq!(sign(&unit, &cut_off()), 8);
}

#[test]
fn a_message_that_goes_while_it_is_read_gives_the_page_back() {
    let mut unit = turned_to(parked(), 3, 2);
    unit.step(&cut_off(), STEP_S);
    press_all(&mut unit, &[Key::Cursor, Key::Enter, DOWN, DOWN]);
    let no_position = Inputs {
        position: None,
        ..at(Place::Ground)
    };
    unit.step(&no_position, STEP_S);
    let page = page(&unit);
    assert!(matches!(page, Page::Messages { count: 2, .. }), "{page:?}");
}
