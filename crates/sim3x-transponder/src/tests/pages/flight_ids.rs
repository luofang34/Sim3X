//! Entering the flight identification: 190-01499-00 Rev. H, sec. 3.1.

use super::*;

fn id(text: &str) -> FlightId {
    FlightId::new(text).unwrap()
}

/// The unit in a new flight identification.
fn entering() -> Transponder {
    let mut unit = parked();
    press_all(&mut unit, &[Key::Enter, Key::Enter]);
    unit
}

/// Presses `key` so many `times`, and then waits until it would enter another sign.
fn type_in(unit: &mut Transponder, key: u8, times: usize) {
    press_all(unit, &[Key::Digit(key)].repeat(times));
    run(unit, &at(Place::Ground), 1.0);
}

fn entered(unit: &Transponder) -> std::string::String {
    match page(unit) {
        Page::FlightIdEntry(signs) => signs
            .map(|sign| sign.map_or('_', char::from))
            .iter()
            .collect(),
        other => panic!("{other:?}"),
    }
}

fn choice(unit: &Transponder) -> (FlightIdChoice, [bool; 2]) {
    match page(unit) {
        Page::FlightIdChoice {
            choice,
            is_above,
            is_below,
        } => (choice, [is_above, is_below]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn it_can_only_be_entered_where_the_installer_allows_it() {
    let mut unit = placed(ALTITUDE, Place::Ground);
    for key in [Key::Cursor, Key::Enter] {
        assert_eq!(press(&mut unit, key), Err(Refused::KeyInhibited));
    }
    for key in [Key::Cursor, Key::Enter] {
        let mut unit = parked();
        press_all(&mut unit, &[key]);
        assert_eq!(choice(&unit), (FlightIdChoice::Edit, [false, true]));
    }
}

/// Figure 3-2: each key has a figure and the letters over it.
#[test]
fn a_key_enters_its_figure_and_with_more_presses_its_letters() {
    let mut unit = entering();
    assert_eq!(entered(&unit), "________");
    for (key, times) in [
        (4, 3),
        (6, 1),
        (4, 1),
        (2, 1),
        (6, 2),
        (5, 2),
        (8, 1),
        (9, 1),
    ] {
        type_in(&mut unit, key, times);
    }
    assert_eq!(entered(&unit), "N642SP89");
    assert_eq!(state(&unit).flight_id, id("TEST12"), "until it is accepted");
    assert_eq!(press(&mut unit, Key::Digit(1)), Err(Refused::KeyInhibited));
    press_all(&mut unit, &[Key::Enter]);
    assert_eq!(page(&unit), Page::FlightId(id("N642SP89")));
    assert_eq!(state(&unit).flight_id, id("N642SP89"));
    assert_eq!(code_of(&unit), Code::VISUAL, "no figure went to the code");
}

#[test]
fn a_key_goes_round_its_signs_and_another_key_or_a_pause_begins_the_next_place() {
    let mut unit = entering();
    let mut seen = Vec::new();
    for _ in 0..5 {
        press_all(&mut unit, &[Key::Digit(0)]);
        seen.push(entered(&unit));
        run(&mut unit, &at(Place::Ground), 0.5);
    }
    let expected = ["0", "A", "B", "C", "0"].map(|sign| std::format!("{sign}_______"));
    assert_eq!(seen, expected);
    press_all(&mut unit, &[Key::Digit(8), Key::Digit(0)]);
    assert_eq!(entered(&unit), "080_____");
    run(&mut unit, &at(Place::Ground), 1.0);
    press_all(&mut unit, &[Key::Digit(0)]);
    assert_eq!(entered(&unit), "0800____");
}

#[test]
fn clear_goes_one_place_back_held_to_the_first_and_from_there_out() {
    let mut unit = entering();
    press_all(&mut unit, &[1, 2, 3, 4].map(Key::Digit));
    press_all(&mut unit, &[Key::Clear]);
    assert_eq!(entered(&unit), "123_____");
    press_all(&mut unit, &[Key::Digit(3)]);
    assert_eq!(entered(&unit), "1233____", "a sign of its own");
    press_all(&mut unit, &[Key::Clear]);
    let down = Inputs {
        clear_is_down: true,
        ..at(Place::Ground)
    };
    run(&mut unit, &down, 1.0);
    assert_eq!(entered(&unit), "________");
    assert_eq!(press(&mut unit, Key::Enter), Err(Refused::KeyInhibited));
    press_all(&mut unit, &[Key::Clear]);
    assert_eq!(page(&unit), Page::FlightId(id("TEST12")));
}

/// Figures 3-1 and 3-3: entering one stands first, and forgetting the list last.
#[test]
fn one_of_the_last_four_can_be_taken_again_and_the_list_forgotten() {
    let mut unit = parked();
    for name in ["ONE1", "TWO2", "THREE3", "FOUR4", "FIVE5", "THREE3"] {
        assert_eq!(
            ask(&mut unit, TransponderRequest::FlightId(id(name))),
            Ok(())
        );
    }
    press_all(&mut unit, &[Key::Cursor]);
    let mut seen = Vec::new();
    loop {
        seen.push(choice(&unit));
        if press(&mut unit, DOWN).is_err() {
            break;
        }
    }
    let earlier = |name| (FlightIdChoice::Earlier(id(name)), [true, true]);
    let expected = [
        (FlightIdChoice::Edit, [false, true]),
        earlier("THREE3"),
        earlier("FIVE5"),
        earlier("FOUR4"),
        earlier("TWO2"),
        (FlightIdChoice::ClearHistory, [true, false]),
    ];
    assert_eq!(seen, expected);
    press_all(&mut unit, &[UP, UP, Key::Enter]);
    assert_eq!(page(&unit), Page::FlightId(id("FOUR4")));
    assert_eq!(state(&unit).flight_id, id("FOUR4"));

    let mut unit = Transponder::new(open(), unit.memory());
    unit.step(&at(Place::Ground), STEP_S);
    press_all(&mut unit, &[Key::Cursor, DOWN]);
    assert_eq!(choice(&unit), earlier("FOUR4"), "it is kept");
    press_all(&mut unit, &[DOWN, DOWN, DOWN, DOWN, Key::Enter]);
    assert_eq!(page(&unit), Page::FlightId(id("FOUR4")), "that stays");
    press_all(&mut unit, &[Key::Cursor, DOWN]);
    assert_eq!(choice(&unit), (FlightIdChoice::ClearHistory, [true, false]));
}

#[test]
fn a_code_that_is_begun_ends_where_an_identification_is_entered() {
    let mut unit = parked();
    press_all(&mut unit, &[Key::Enter]);
    dial(&mut unit, &[4, 2]);
    press_all(&mut unit, &[Key::Enter, Key::Digit(7)]);
    assert_eq!(entered(&unit), "7_______");
    let figures = unit.screen().unwrap().figures;
    assert_eq!(figures, Figures::InUse(Code::VISUAL));
}
