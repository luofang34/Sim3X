//! The knobs and keys that a cockpit has built in.

use sim_avionics_bay::PanelControl;

use super::*;

/// An aircraft that has no units beside the display.
fn named() -> Vec<PanelControl> {
    super::named(&Fitting::default())
}

/// How all of them stand, from what is moved alone.
fn standing(moved: &[(&str, f64)]) -> Vec<Option<f64>> {
    let stands = |control: &PanelControl| {
        let id = control.id();
        let moved = moved.iter().find(|(name, _)| *name == id);
        Some(moved.map_or(0.0, |(_, value)| *value))
    };
    named().iter().map(stands).collect()
}

fn built_in() -> BuiltIn {
    let signals: Vec<Signal> = named().iter().map(PanelControl::signal).collect();
    BuiltIn::told(&signals)
}

/// Models of aircraft place them by these names.
#[test]
fn they_have_the_names_that_aircraft_call_them_by() {
    let named = named();
    assert_eq!(PanelControl::first_repeated(&named), None);
    let of = |unit: &str| -> Vec<&str> {
        let on_it = named.iter().filter(|control| control.unit == unit);
        on_it.map(|control| control.name.as_str()).collect()
    };
    let display = "left_large left_small left_push pages_large pages_small pages_push nearest \
                   direct_to menu back";
    assert_eq!(of("main_display"), display.split(' ').collect::<Vec<_>>());
    let modes = "heading heading_push selected_altitude selected_altitude_push nose_wheel \
                 autopilot director level heading_mode track_mode nav_mode approach_mode \
                 altitude_mode vertical_speed_mode vertical_nav_mode airspeed_mode yaw_damper";
    assert_eq!(of("mode_controller"), modes.split(' ').collect::<Vec<_>>());
    let yoke = "disconnect trim_up trim_down go_around";
    assert_eq!(of("yoke"), yoke.split(' ').collect::<Vec<_>>());
    let audio = "audio_large audio_small audio_push mic_com1 mic_com2 hear_com1 hear_com2 \
                 hear_nav1 hear_nav2 hear_auxiliary marker speaker intercom_pilot \
                 intercom_copilot intercom_passengers telephone music1 music2 play squelch";
    assert_eq!(of("audio_panel"), audio.split(' ').collect::<Vec<_>>());
    assert_eq!(named.len(), 51);
}

/// The simulator takes the first of two with the same use, so the second would never be found.
#[test]
fn the_keyboard_finds_each_by_a_use_of_its_own() {
    let named = named();
    let used: Vec<PanelUse> = named.iter().filter_map(|control| control.used_as).collect();
    for (nth, used_as) in used.iter().enumerate() {
        assert_eq!(used.iter().position(|other| other == used_as), Some(nth));
    }
    let called = |used_as| {
        let control = named
            .iter()
            .find(|control| control.used_as == Some(used_as));
        control.map(PanelControl::id)
    };
    let expected = [
        (PanelUse::Autopilot, "mode_controller.autopilot"),
        (PanelUse::Altitude, "mode_controller.selected_altitude"),
        (PanelUse::HeadingSync, "mode_controller.heading_push"),
        (PanelUse::ApproachMode, "mode_controller.approach_mode"),
        (PanelUse::DirectTo, "main_display.direct_to"),
        (PanelUse::Disconnect, "yoke.disconnect"),
        (PanelUse::GoAround, "yoke.go_around"),
    ];
    for (used_as, id) in expected {
        assert_eq!(called(used_as).as_deref(), Some(id));
    }
    // A key for the heading turns it by more than one click of its knob.
    assert_eq!(called(PanelUse::Heading), None);
}

#[test]
fn the_yoke_is_held_until_it_is_let_go_and_needs_no_panel() {
    let mut built_in = built_in();
    assert!(!built_in.step(&standing(&[
        ("yoke.disconnect", 1.0),
        ("yoke.trim_down", 1.0)
    ])));
    let held = Yoke {
        disconnect: true,
        trim: -1,
    };
    assert_eq!(built_in.yoke(), held);
    built_in.step(&standing(&[("yoke.trim_up", 1.0), ("yoke.trim_down", 1.0)]));
    assert_eq!(built_in.yoke(), Yoke::default());
    assert!(built_in.step(&standing(&[("yoke.go_around", 1.0)])));
    assert!(!built_in.step(&standing(&[("yoke.go_around", 1.0)])));
    assert_eq!(built_in.take(), []);
}

#[test]
fn a_hand_in_the_cockpit_comes_to_the_panel_once() {
    let mut built_in = built_in();
    built_in.step(&standing(&[]));
    assert_eq!(built_in.take(), []);
    let turned = ("main_display.left_large", 3.0);
    built_in.step(&standing(&[("mode_controller.autopilot", 1.0), turned]));
    built_in.step(&standing(&[turned]));
    let knob = Handle::Ring(Knob::Left, KnobRing::Outer);
    let autopilot = Handle::Mode(AfcsKey::Autopilot);
    let expected = [
        (knob, Move::Turn(3)),
        (autopilot, Move::Press),
        (autopilot, Move::Release),
    ];
    assert_eq!(built_in.take(), expected);
    assert_eq!(built_in.take(), []);
}

/// The aircraft without a yaw servo has the key for one all the same.
#[test]
fn a_key_without_a_use_moves_and_does_nothing() {
    let mut built_in = built_in();
    built_in.step(&standing(&[("mode_controller.yaw_damper", 1.0)]));
    assert_eq!(built_in.take(), []);
}

/// A flight that is taken back has the knobs as they stood. What the crew did there is done.
#[test]
fn a_flight_that_is_taken_back_repeats_no_hand() {
    let mut built_in = built_in();
    built_in.step(&standing(&[("mode_controller.heading", 2.0)]));
    let mut kept = built_in.clone();
    assert_eq!(built_in.take(), [(Handle::Heading, Move::Turn(2))]);
    kept.step(&standing(&[("mode_controller.heading", 3.0)]));
    assert_eq!(kept.take(), [(Handle::Heading, Move::Turn(1))]);
}

#[test]
fn an_aircraft_without_them_is_no_fault() {
    let mut built_in = BuiltIn::told(&[]);
    built_in.step(&[]);
    assert_eq!(built_in.take(), []);
}
