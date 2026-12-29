//! Entering a code on the unit.

use super::*;

const OLD: u16 = 0o4271;

/// A unit on code [`OLD`] in which these figures have been entered.
fn entering(digits: &[u8]) -> Transponder {
    let mut unit = flying(ALTITUDE);
    let request = TransponderRequest::Code(code(OLD));
    assert_eq!(ask(&mut unit, request), Ok(()));
    dial(&mut unit, digits);
    unit
}

fn figures(unit: &Transponder) -> Figures {
    unit.screen().unwrap().figures
}

/// What the screen shows of an entry with these figures.
fn entry(digits: &[u8]) -> Figures {
    let mut places = [None; 4];
    for (place, digit) in places.iter_mut().zip(digits) {
        *place = Some(*digit);
    }
    Figures::Entry(places)
}

fn sent(unit: &Transponder) -> Code {
    unit.answer(Interrogation::Code).unwrap().code
}

/// Holds the key that takes figures back for `seconds`.
fn hold_clear(unit: &mut Transponder, seconds: f64) {
    assert_eq!(press(unit, Key::Clear), Ok(()));
    let down = Inputs {
        clear_is_down: true,
        ..at(Place::Air)
    };
    run(unit, &down, seconds);
}

// XCD-001, XCD-003
#[test]
fn each_figure_from_0_to_7_begins_an_entry_in_the_first_place() {
    for digit in 0..=7 {
        assert_eq!(figures(&entering(&[digit])), entry(&[digit]));
        let mut unit = entering(&[]);
        dial(&mut unit, &[digit; 4]);
        assert_eq!(code_of(&unit).digits(), [digit; 4]);
    }
}

// XCD-002. Without an entry, 8 and 9 turn the pages.
#[test]
fn figures_above_7_enter_nothing() {
    for (digits, above) in [(&[][..], 10), (&[1], 8), (&[1, 2, 3], 8)] {
        for digit in (above..=10).chain([u8::MAX]) {
            let before = entering(digits);
            let mut unit = before;
            let refused = press(&mut unit, Key::Digit(digit));
            assert_eq!(refused, Err(Refused::KeyInhibited));
            assert_eq!(unit, before);
        }
    }
}

// XCD-004
#[test]
fn places_that_are_not_filled_yet_are_blanks() {
    assert_eq!(figures(&entering(&[])), Figures::InUse(code(OLD)));
    let expected = Figures::Entry([Some(1), Some(0), None, None]);
    assert_eq!(figures(&entering(&[1, 0])), expected);
}

// XCD-005, XCD-006
#[test]
fn the_fourth_figure_puts_the_new_code_in_use_and_until_then_the_old_one_is_sent() {
    let mut unit = entering(&[]);
    for digit in [1, 2, 0] {
        dial(&mut unit, &[digit]);
        unit.step(&at(Place::Air), STEP_S);
        assert_eq!(sent(&unit), code(OLD));
        assert_eq!(code_of(&unit), code(OLD));
    }
    dial(&mut unit, &[3]);
    assert_eq!(sent(&unit), code(0o1203));
    assert_eq!(code_of(&unit), code(0o1203));
    assert_eq!(figures(&unit), Figures::InUse(code(0o1203)));
}

// XCD-007, XCD-010
#[test]
fn clear_goes_one_place_back_and_from_the_first_place_ends_the_entry() {
    let mut unit = entering(&[1, 2, 3]);
    for left in [&[1, 2][..], &[1], &[]] {
        assert_eq!(press(&mut unit, Key::Clear), Ok(()));
        assert_eq!(figures(&unit), entry(left));
    }
    assert_eq!(press(&mut unit, Key::Clear), Ok(()));
    assert_eq!(figures(&unit), Figures::InUse(code(OLD)));
    assert_eq!(code_of(&unit), code(OLD));
}

// XCD-007
#[test]
fn a_figure_that_was_taken_back_is_replaced_by_the_next() {
    let mut unit = entering(&[1, 2, 3]);
    assert_eq!(press(&mut unit, Key::Clear), Ok(()));
    dial(&mut unit, &[5, 6]);
    assert_eq!(code_of(&unit), code(0o1256));
}

// XCD-008, XCD-009
#[test]
fn clear_held_for_a_second_goes_to_the_first_place() {
    let mut unit = entering(&[1, 2, 3]);
    hold_clear(&mut unit, 0.875);
    assert_eq!(figures(&unit), entry(&[1, 2]));
    let mut held = unit;
    let down = Inputs {
        clear_is_down: true,
        ..at(Place::Air)
    };
    held.step(&down, STEP_S);
    assert_eq!(figures(&held), entry(&[]), "the entry stays open");
    assert_eq!(code_of(&held), code(OLD));

    // Let go in time, and down again without a press that was told, it does nothing.
    unit.step(&at(Place::Air), STEP_S);
    run(&mut unit, &down, 5.0);
    assert_eq!(figures(&unit), entry(&[1, 2]));
}

// XCD-011
#[test]
fn the_cursor_key_ends_the_entry() {
    for digits in [&[1][..], &[1, 2, 3]] {
        let mut unit = entering(digits);
        assert_eq!(press(&mut unit, Key::Cursor), Ok(()));
        assert_eq!(figures(&unit), Figures::InUse(code(OLD)));
        assert_eq!(code_of(&unit), code(OLD));
    }
}

// XCD-007, XCD-011: without an entry there is nothing to take back or to end.
#[test]
fn without_an_entry_clear_and_cursor_are_refused() {
    let mut unit = entering(&[]);
    for key in [Key::Clear, Key::Cursor] {
        assert_eq!(press(&mut unit, key), Err(Refused::KeyInhibited));
    }
}

// XCD-012
#[test]
fn no_time_ends_an_entry() {
    let mut unit = entering(&[1, 2]);
    unit.step(&at(Place::Air), 86_400.0);
    assert_eq!(figures(&unit), entry(&[1, 2]));
    dial(&mut unit, &[3, 4]);
    assert_eq!(code_of(&unit), code(0o1234));
}

// No row: what is proposed for an open entry, assumed.
#[test]
fn another_code_ends_an_entry_and_nothing_else_does() {
    let ends = [
        Order::Key(Key::Visual),
        Order::Line(TransponderRequest::VisualCode),
        Order::Line(TransponderRequest::Code(code(OLD))),
    ];
    for order in ends {
        let mut unit = entering(&[1, 2]);
        assert_eq!(unit.work(order), Ok(()));
        assert!(matches!(figures(&unit), Figures::InUse(_)), "{order:?}");
    }
    let stays = [
        Order::Key(Key::Ident),
        Order::Key(Key::Mode(ON)),
        Order::Line(TransponderRequest::Broadcast(false)),
    ];
    for order in stays {
        let mut unit = entering(&[1, 2]);
        assert_eq!(unit.work(order), Ok(()));
        assert_eq!(figures(&unit), entry(&[1, 2]), "{order:?}");
    }
}
