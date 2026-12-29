//! Its supply, its key OFF, and what it keeps.

use super::*;

/// A unit whose start contact is open.
fn waiting_for_a_key() -> Setup {
    Setup {
        starts_with_supply: false,
        ..Setup::default()
    }
}

/// `unit` after its supply was gone for one step and has come back.
fn interrupted(mut unit: Transponder) -> Transponder {
    unit.step(&DARK, STEP_S);
    assert_dead(&unit);
    unit.step(&at(Place::Air), STEP_S);
    unit
}

// XPW-001, XPW-002, XPW-003
#[test]
fn each_of_the_three_mode_keys_switches_it_on_in_its_mode() {
    for before in EVERY_MODE {
        for key in EVERY_MODE {
            let mut unit = switched_off(before);
            assert_eq!(press(&mut unit, Key::Mode(key)), Ok(()));
            assert!(unit.is_on());
            assert_eq!(mode(&unit), key, "from {before:?}");
        }
    }
}

// XPW-004, XPW-005
#[test]
fn one_short_press_of_off_ends_everything_in_every_mode() {
    for mode in EVERY_MODE {
        let mut unit = flying(mode);
        assert!(unit.screen().is_some() && unit.data_link().is_some());
        assert_eq!(press(&mut unit, Key::Off), Ok(()));
        assert_dead(&unit);
        run(&mut unit, &at(Place::Air), 2.0);
        assert_dead(&unit);
    }
}

// XPW-004
#[test]
fn off_loses_the_entry_and_the_pulse() {
    let mut unit = flying(ALTITUDE);
    assert_eq!(press(&mut unit, Key::Ident), Ok(()));
    dial(&mut unit, &[4, 2]);
    assert_eq!(press(&mut unit, Key::Off), Ok(()));
    assert_eq!(press(&mut unit, Key::Mode(ALTITUDE)), Ok(()));
    assert_eq!(state(&unit).ident_left.get(), 0.0);
    let figures = Figures::InUse(Code::VISUAL);
    assert_eq!(unit.screen().map(|screen| screen.figures), Some(figures));
}

// XPW-001: the state machine of the unit; only the three keys do anything while it is off.
#[test]
fn while_it_is_off_every_other_order_is_refused() {
    for order in every_order() {
        let mut unit = switched_off(ALTITUDE);
        let expected = match order {
            Order::Key(Key::Mode(_)) => Ok(()),
            Order::Key(_) => Err(Refused::KeyInhibited),
            Order::Line(_) => Err(Refused::UnitSilent),
        };
        assert_eq!(unit.work(order), expected, "{order:?}");
    }
}

// XPW-006
#[test]
fn it_sends_with_altitude_at_once_after_having_been_off() {
    let mut unit = switched_off(STANDBY);
    assert_eq!(press(&mut unit, Key::Mode(ALTITUDE)), Ok(()));
    unit.step(&at(Place::Air), 0.0);
    let answer = unit.answer(Interrogation::Altitude).unwrap();
    assert_eq!(answer.altitude, Some(altitude(5_500.0)));
    assert!(unit.broadcast().is_some());
}

// XPW-008
#[test]
fn no_order_brings_it_on_without_its_supply() {
    for setup in [Setup::default(), waiting_for_a_key()] {
        for order in every_order() {
            let mut unit = unit_with(setup);
            unit.step(&DARK, STEP_S);
            assert!(unit.work(order).is_err(), "{order:?}");
            unit.step(&DARK, STEP_S);
            assert_dead(&unit);
        }
    }
}

// XPW-007, XPW-016
#[test]
fn with_its_start_contact_to_ground_it_comes_on_with_the_supply_in_the_mode_it_had() {
    for before in EVERY_MODE {
        let mut unit = unit_with(Setup::default());
        assert_eq!(press(&mut unit, Key::Mode(before)), Ok(()));
        assert_eq!(mode(&interrupted(unit)), before);
    }
    // Nobody has ever chosen a mode.
    assert_eq!(mode(&interrupted(unit_with(Setup::default()))), ALTITUDE);
}

// XPW-007: assumed, its own key's OFF outlasts the supply.
#[test]
fn put_out_by_its_key_it_stays_off_when_the_supply_comes() {
    let mut unit = unit_with(Setup::default());
    assert_eq!(press(&mut unit, Key::Off), Ok(()));
    let mut unit = interrupted(unit);
    assert_dead(&unit);
    assert_eq!(press(&mut unit, Key::Mode(ON)), Ok(()));
    assert_eq!(mode(&interrupted(unit)), ON);
}

// XPW-007: the same for a unit that is made anew from its memory. On the ground, since in the
// air its trip timer goes on.
#[test]
fn a_unit_from_its_memory_is_on_or_off_as_it_was_left() {
    let left_on = placed(ON, Place::Ground);
    let mut unit = Transponder::new(Setup::default(), left_on.memory());
    unit.step(&at(Place::Ground), STEP_S);
    assert_eq!(unit, left_on);
    let mut unit = Transponder::new(Setup::default(), switched_off(ON).memory());
    unit.step(&at(Place::Air), STEP_S);
    assert_dead(&unit);
}

// XPW-017
#[test]
fn with_its_start_contact_open_it_stays_off_until_a_key_is_pressed() {
    let mut unit = interrupted(unit_with(waiting_for_a_key()));
    assert_dead(&unit);
    run(&mut unit, &at(Place::Air), 10.0);
    assert_dead(&unit);
    assert_eq!(press(&mut unit, Key::Mode(ON)), Ok(()));
    assert_eq!(mode(&unit), ON);
}

// XMM-001, XMM-002
#[test]
fn codes_and_flight_identification_outlast_the_supply() {
    let id = FlightId::new("OTHER1").unwrap();
    let mut unit = unit_with(Setup::default());
    let orders = [
        TransponderRequest::Code(code(0o4271)),
        TransponderRequest::VisualCode,
        TransponderRequest::FlightId(id),
        TransponderRequest::Broadcast(false),
    ];
    for request in orders {
        assert_eq!(ask(&mut unit, request), Ok(()));
    }
    let mut unit = interrupted(unit);
    assert_eq!(code_of(&unit), Code::VISUAL);
    assert_eq!(state(&unit).flight_id, id);
    assert!(!state(&unit).broadcasts);
    assert_eq!(press(&mut unit, Key::Visual), Ok(()));
    assert_eq!(code_of(&unit), code(0o4271));
}

// XMM-001: what is not listed as kept is lost.
#[test]
fn the_entry_the_pulse_and_the_sign_do_not_outlast_the_supply() {
    let mut unit = unit_with(Setup::default());
    let answering = Inputs {
        has_answered: true,
        ..at(Place::Air)
    };
    unit.step(&answering, STEP_S);
    assert_eq!(press(&mut unit, Key::Ident), Ok(()));
    dial(&mut unit, &[4, 2]);
    let kept = unit.memory();
    // Of what has happened it keeps only that the trip timer has gone on.
    let mut expected = unit_with(Setup::default()).memory();
    expected.pages.trip_s = STEP_S;
    assert_eq!(kept, expected);
    let mut fresh = Transponder::new(Setup::default(), kept);
    fresh.step(&at(Place::Air), STEP_S);
    assert_eq!(interrupted(unit), fresh);
}

// XMM-004
#[test]
fn the_settings_outlast_the_supply_and_the_key() {
    let setup = Setup {
        visual_code: code(0o7000),
        leaves_standby_in_flight: true,
        ..Setup::default()
    };
    let mut unit = interrupted(unit_with(setup));
    for key in [Key::Off, Key::Mode(STANDBY)] {
        assert_eq!(press(&mut unit, key), Ok(()));
    }
    assert_eq!(ask(&mut unit, TransponderRequest::Code(code(1))), Ok(()));
    assert_eq!(press(&mut unit, Key::Visual), Ok(()));
    assert_eq!(code_of(&unit), code(0o7000));
    unit.step(&at(Place::Ground), STEP_S);
    unit.step(&at(Place::Air), STEP_S);
    assert_eq!(mode(&unit), ALTITUDE);
}
