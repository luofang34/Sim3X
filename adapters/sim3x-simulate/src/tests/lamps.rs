//! The lamps of the mode controller in the cockpit.

use std::collections::BTreeSet;

use sim_avionics_bay::PanelLamp;
use sim_core::ControlWork;
use sim3x_avionics::suite::afcs::MODE_LAMPS;

use super::*;
use crate::controls::lamps;

/// The switch of the bus that the avionics live on.
const SWITCH: &str = "elec.avionics";
const OFF: ControlWork = ControlWork::ToDetent(0);

/// The crew presses a key of the controller, which without a screen is nowhere but in the deck.
fn press(bench: &mut Bench, key: AfcsKey) {
    deck_mut(bench).ask(Command::Afcs(key));
    fly(bench, 0.1);
}

/// The names of the lamps that are lit, as the simulator is told of them.
fn lit(bench: &Bench) -> BTreeSet<String> {
    let lights = bench.avionics().unwrap().lamps();
    let named = lamps::named();
    assert_eq!(named.len(), lights.len());
    let lit = named.into_iter().zip(lights);
    let lit = lit.filter(|(_, light)| light.brightness > 0.0);
    lit.map(|(lamp, _)| lamp.name).collect()
}

fn names<const N: usize>(names: [&str; N]) -> BTreeSet<String> {
    names.map(str::to_owned).into()
}

#[test]
fn each_lamp_has_a_name_of_its_own_and_a_place_in_the_cockpit() {
    let named = lamps::named();
    assert_eq!(named.len(), MODE_LAMPS.len());
    assert_eq!(PanelLamp::first_repeated(&named), None);
    let bench = n642sp(Options::default());
    assert_eq!(bench.unplaced().lamps, Vec::<String>::new());
    // A lamp is beside the key of the same name.
    for lamp in &named {
        assert!(bench.standing(&lamp.id()).is_some(), "{}", lamp.id());
    }
}

/// The simulator is told of them after each step, under the names that the aircraft has.
#[test]
fn the_lamps_of_the_cockpit_are_those_beside_the_keys_pressed() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 0.2);
    assert_eq!(lit(&bench), names([]));
    for (key, expected) in [
        (AfcsKey::Director, names(["director"])),
        (AfcsKey::Heading, names(["director", "heading_mode"])),
        (AfcsKey::Track, names(["director", "track_mode"])),
        (
            AfcsKey::Altitude,
            names(["director", "track_mode", "altitude_mode"]),
        ),
        (
            AfcsKey::VerticalSpeed,
            names(["director", "track_mode", "vertical_speed_mode"]),
        ),
        (
            AfcsKey::Airspeed,
            names(["director", "track_mode", "airspeed_mode"]),
        ),
        (
            AfcsKey::Autopilot,
            names(["director", "track_mode", "airspeed_mode", "autopilot"]),
        ),
        (AfcsKey::Level, names(["director", "level", "autopilot"])),
        // This aircraft has none, and the key does nothing.
        (
            AfcsKey::YawDamper,
            names(["director", "level", "autopilot"]),
        ),
    ] {
        press(&mut bench, key);
        assert_eq!(lit(&bench), expected, "{key:?}");
    }
}

#[test]
fn they_are_dark_without_the_bus_of_the_avionics() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 1.0);
    press(&mut bench, AfcsKey::Autopilot);
    assert_eq!(lit(&bench), names(["autopilot", "director"]));
    assert!(bench.work(SWITCH, OFF));
    fly(&mut bench, 1.0);
    assert_eq!(lit(&bench), names([]));
    assert!(bench.work(SWITCH, ControlWork::ToDetent(1)));
    fly(&mut bench, 1.0);
    assert_eq!(lit(&bench), names([]), "nothing is engaged yet");
}

/// A flight that is taken back has the lamps of that moment before its next step.
#[test]
fn they_go_back_with_the_flight() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 3.0);
    press(&mut bench, AfcsKey::Director);
    let then = lit(&bench);
    fly(&mut bench, 2.0);
    press(&mut bench, AfcsKey::Autopilot);
    press(&mut bench, AfcsKey::Heading);
    assert_ne!(lit(&bench), then);
    bench.rewind(2.0).unwrap();
    assert_eq!(lit(&bench), then);
}
