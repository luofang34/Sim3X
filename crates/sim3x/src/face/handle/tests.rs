//! Every knob and key does in a cockpit what it does on the face.

use sim_glass::{Faces, UnitInput};
use sim3x_avionics::command::Select;

use super::*;
use crate::face::layout;

const NOW: Duration = Duration::ZERO;

fn face() -> Face {
    Face::new(Faces::load().unwrap())
}

fn pressed(handle: Handle) -> Option<Worked> {
    let mut face = face();
    assert_eq!(face.move_handle(handle, Move::Press, NOW), None);
    face.move_handle(handle, Move::Release, NOW)
}

fn turned(handle: Handle) -> Option<Worked> {
    face().move_handle(handle, Move::Turn(1), NOW)
}

const RINGS: [(Knob, KnobRing); 4] = [
    (Knob::Left, KnobRing::Outer),
    (Knob::Left, KnobRing::Inner),
    (Knob::Right, KnobRing::Outer),
    (Knob::Right, KnobRing::Inner),
];

#[test]
fn the_knobs_turn_and_can_be_pushed() {
    for (knob, ring) in RINGS {
        let turn = UnitInput::Turn {
            knob,
            ring,
            detents: 1,
        };
        let handle = Handle::Ring(knob, ring);
        assert_eq!(turned(handle), Some(Worked::Display(turn)));
        let push = UnitInput::Press(knob);
        assert_eq!(pressed(handle), Some(Worked::Display(push)));
    }
    for (handle, turn, push) in [
        (
            Handle::Heading,
            Select::TurnHeading(1),
            Select::HeadingToCurrent,
        ),
        (
            Handle::Altitude,
            Select::TurnAltitude(1),
            Select::AltitudeToCurrent,
        ),
    ] {
        assert_eq!(turned(handle), Some(Worked::Select(turn)));
        assert_eq!(pressed(handle), Some(Worked::Select(push)));
    }
    let wheel = Worked::Autopilot(AfcsKey::Wheel(-1));
    assert_eq!(turned(Handle::Wheel), Some(wheel));
}

#[test]
fn every_key_is_its_own() {
    for (key, _, _) in KEYS {
        let expected = Worked::Display(UnitInput::Key(key));
        assert_eq!(pressed(Handle::Key(key)), Some(expected));
    }
    for (key, _, _) in MODE_KEYS {
        assert_eq!(pressed(Handle::Mode(key)), Some(Worked::Autopilot(key)));
    }
    let none = Handle::Mode(AfcsKey::Disconnect);
    assert_eq!((none.place(), pressed(none)), (None, None));
}

/// Two keys can be down at once, and a knob be turned meanwhile.
#[test]
fn no_two_handles_share_a_hand() {
    let rings = RINGS.map(|(knob, ring)| Handle::Ring(knob, ring));
    let keys = KEYS.map(|(key, _, _)| Handle::Key(key));
    let modes = MODE_KEYS.map(|(key, _, _)| Handle::Mode(key));
    let others = [Handle::Heading, Handle::Altitude, Handle::Wheel];
    let all = rings.into_iter().chain(keys).chain(modes).chain(others);
    let hands: Vec<u32> = all.filter_map(Handle::hand).collect();
    let apart: std::collections::BTreeSet<_> = hands.iter().collect();
    assert_eq!((apart.len(), hands.len()), (23, 23));
    assert!(hands.iter().all(|hand| *hand != u32::MAX));
}

#[test]
fn a_key_that_is_held_in_the_cockpit_counts_as_held() {
    let mut face = face();
    let menu = Handle::Key(Key::Menu);
    face.move_handle(menu, Move::Press, NOW);
    let later = Duration::from_secs(1);
    let held = Worked::Display(UnitInput::HoldKey(Key::Menu));
    assert_eq!(face.held(later), Some(held));
    assert_eq!(face.move_handle(menu, Move::Release, later), None);
}

/// Back, Menu and Nearest together, as the crew does with the keys built in.
#[test]
fn the_keys_that_start_the_display_again_do_so_in_the_cockpit() {
    let mut face = face();
    let worked = [Key::Back, Key::Menu, Key::Nearest]
        .map(|key| face.move_handle(Handle::Key(key), Move::Press, NOW));
    assert_eq!(worked, [None, None, Some(Worked::Restart)]);
}

/// A finger that nobody hears of again must not hold the servos off, or the trim running.
#[test]
fn fingers_that_are_ended_hold_nothing_and_do_nothing() {
    let mut face = face();
    let mut down = |id, at| face.finger(id, TouchPhase::Down, at, NOW);
    let held = down(1, layout::DISCONNECT.centre());
    assert_eq!(held, Some(Worked::Disconnect(true)));
    let [(nose, _, switch), _] = layout::TRIM;
    assert_eq!(down(u32::MAX, switch.centre()), Some(Worked::Trim(nose)));
    let director = Handle::Mode(AfcsKey::Director);
    assert_eq!(down(2, director.place().unwrap()), None);
    let altitude = Handle::Mode(AfcsKey::Altitude);
    assert_eq!(face.move_handle(altitude, Move::Press, NOW), None);

    let ended = face.fingers_off(NOW);
    assert_eq!(ended, [Worked::Disconnect(false), Worked::Trim(0)]);
    assert!([1, 2, u32::MAX].iter().all(|id| !face.holds(*id)));
    // The hand in the cockpit is still on its key.
    let let_go = face.move_handle(altitude, Move::Release, NOW);
    assert_eq!(let_go, Some(Worked::Autopilot(AfcsKey::Altitude)));
}
