//! The lines to the display and the other units.

use sim3x_lines::ReceiverState;

use super::*;
use crate::Page;

/// The line by which the display works the unit is broken: neither the pressure altitude nor
/// a request arrives. Everything else does.
fn without_display() -> Inputs {
    Inputs {
        display: None,
        ..at(Place::Air)
    }
}

// XIN-007: the unit's part. All that the display knows of code, mode and answers stands in this
// one value, which whoever carries the lines does not deliver over a broken one.
#[test]
fn code_mode_and_answers_are_on_one_line_and_nowhere_else() {
    let mut unit = flying(ALTITUDE);
    let link = unit.data_link();
    let before = unit.state();
    dial(&mut unit, &[4, 2, 7, 1]);
    assert_eq!(press(&mut unit, Key::Mode(ON)), Ok(()));
    let answering = Inputs {
        has_answered: true,
        ..at(Place::Air)
    };
    unit.step(&answering, STEP_S);
    assert_ne!(unit.state(), before);
    assert_eq!(unit.data_link(), link);
}

// XIN-008
#[test]
fn traffic_and_weather_go_on_without_the_line_that_brings_the_commands() {
    let mut unit = flying(ALTITUDE);
    unit.step(&without_display(), STEP_S);
    let link = unit.data_link().unwrap();
    assert_eq!(link.state, ReceiverState::Operating);
    let passes = link.passes;
    assert!(passes.traffic_978 && passes.traffic_1090);
    assert!(passes.weather && passes.stations);
}

// XIN-008: as today, traffic needs a position and nothing else does.
#[test]
fn without_a_position_the_receivers_give_no_traffic() {
    let mut unit = flying(ALTITUDE);
    let inputs = Inputs {
        position: None,
        hears_station: true,
        ..at(Place::Air)
    };
    unit.step(&inputs, STEP_S);
    let link = unit.data_link().unwrap();
    assert_eq!(link.state, ReceiverState::Unavailable);
    assert!(!link.passes.traffic_978 && !link.passes.traffic_1090);
    assert!(link.passes.weather && link.uplink);
}

// XIN-009
#[test]
fn without_the_display_its_own_keys_go_on_working_it() {
    let mut unit = flying(STANDBY);
    unit.step(&without_display(), STEP_S);
    for key in [Key::Mode(ALTITUDE), Key::Ident, Key::Visual] {
        assert_eq!(press(&mut unit, key), Ok(()), "{key:?}");
    }
    dial(&mut unit, &[4, 2, 7, 1]);
    unit.step(&without_display(), STEP_S);
    let answer = unit.answer(Interrogation::Altitude).unwrap();
    let expected = Answer {
        code: code(0o4271),
        altitude: None,
        ident: true,
    };
    assert_eq!(answer, expected);
}

// XIN-011
#[test]
fn code_and_mode_stay_as_set_when_nothing_arrives() {
    for before in EVERY_MODE {
        let mut unit = flying(before);
        let request = TransponderRequest::Code(code(0o4271));
        assert_eq!(ask(&mut unit, request), Ok(()));
        run(&mut unit, &Inputs::only(true), 600.0);
        assert_eq!((code_of(&unit), mode(&unit)), (code(0o4271), before));
    }
}

// XRM-003
#[test]
fn unit_and_display_show_one_code_and_one_mode_whichever_was_used_last() {
    let mut unit = flying(ALTITUDE);
    let keys = |unit: &mut Transponder| {
        dial(unit, &[4, 2, 7, 1]);
        press(unit, Key::Mode(ON))
    };
    let display = |unit: &mut Transponder| {
        ask(unit, TransponderRequest::Code(code(0o0123)))?;
        ask(unit, TransponderRequest::Mode(STANDBY))
    };
    let last_by_keys = (code(0o4271), ON);
    let last_by_display = (code(0o0123), STANDBY);
    for _ in 0..2 {
        assert_eq!(keys(&mut unit), Ok(()));
        assert_shows(&unit, last_by_keys);
        assert_eq!(display(&mut unit), Ok(()));
        assert_shows(&unit, last_by_display);
    }
}

/// The unit's screen and its line to the display have this code and this mode.
fn assert_shows(unit: &Transponder, (code, mode): (Code, TransponderMode)) {
    let figures = Figures::InUse(code);
    let shown = unit.screen().map(|screen| (screen.mode, screen.figures));
    assert_eq!(shown, Some((mode, figures)));
    assert_eq!((state(unit).code, state(unit).mode), (code, mode));
}

// No row of this stage: the sign on the line, as the display has it today.
#[test]
fn the_sign_of_an_answer_stays_for_half_a_second_and_never_in_standby() {
    let answering = Inputs {
        has_answered: true,
        ..at(Place::Air)
    };
    let mut unit = flying(ALTITUDE);
    assert!(!state(&unit).replied);
    unit.step(&answering, STEP_S);
    run(&mut unit, &at(Place::Air), 0.375);
    assert!(state(&unit).replied);
    unit.step(&at(Place::Air), STEP_S);
    assert!(!state(&unit).replied);

    unit.step(&answering, STEP_S);
    assert_eq!(press(&mut unit, Key::Mode(STANDBY)), Ok(()));
    unit.step(&answering, STEP_S);
    assert!(!state(&unit).replied);
}

// XSC-007, and the word of the pulse in 190-01499-00 sec. 2.2.
#[test]
fn the_screen_has_the_signs_that_the_line_tells_of() {
    let mut unit = flying(ALTITUDE);
    let signs = |unit: &Transponder| {
        let screen = unit.screen().unwrap();
        let state = state(unit);
        assert_eq!(screen.has_replied, state.replied);
        assert_eq!(screen.is_identifying, state.ident_left.get() > 0.0);
        assert_eq!(screen.page, Page::FlightId(state.flight_id));
        [screen.has_replied, screen.is_identifying]
    };
    assert_eq!(signs(&unit), [false, false]);
    let answering = Inputs {
        has_answered: true,
        ..at(Place::Air)
    };
    unit.step(&answering, STEP_S);
    assert_eq!(signs(&unit), [true, false]);
    run(&mut unit, &at(Place::Air), 1.0);
    assert_eq!(press(&mut unit, Key::Ident), Ok(()));
    assert_eq!(signs(&unit), [false, true]);
}
