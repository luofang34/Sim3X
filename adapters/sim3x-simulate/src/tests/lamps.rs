//! The lamps of the mode controller and the audio panel in the cockpit.

use std::collections::BTreeSet;
use std::iter;

use sim_avionics_bay::PanelLamp;
use sim_core::ControlWork;
use sim3x_avionics::suite::mode_lamps::MODE_LAMPS;
use sim3x_avionics::suite::radios::AUDIO_LAMPS;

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

/// The names of the lamps of `unit` that are lit, as the simulator is told of them.
fn lit_on(bench: &Bench, unit: &str) -> BTreeSet<String> {
    let lights = bench.avionics().unwrap().lamps();
    let named = lamps::named();
    assert_eq!(named.len(), lights.len());
    let lit = named.into_iter().zip(lights);
    let lit = lit.filter(|(lamp, light)| lamp.unit == unit && light.brightness > 0.0);
    lit.map(|(lamp, _)| lamp.name).collect()
}

/// Those of the mode controller.
fn lit(bench: &Bench) -> BTreeSet<String> {
    lit_on(bench, "mode_controller")
}

/// Those of the audio panel.
fn lit_beside(bench: &Bench) -> BTreeSet<String> {
    lit_on(bench, "audio_panel")
}

fn names<const N: usize>(names: [&str; N]) -> BTreeSet<String> {
    names.map(str::to_owned).into()
}

/// Whatever the deck has for a hand or for the eye stands somewhere on N642SP's panel, but for the
/// lamps that its model has not got: those are named to the simulator and seen by nobody.
#[test]
fn every_control_and_every_lamp_of_the_deck_has_a_place_in_the_cockpit() {
    let named = lamps::named();
    assert_eq!(named.len(), MODE_LAMPS.len() + AUDIO_LAMPS.len());
    assert_eq!(PanelLamp::first_repeated(&named), None);
    let bench = n642sp(Options::default());
    let unplaced = bench.unplaced();
    assert_eq!(unplaced.controls, [""; 0]);
    let bars = (1..=8).map(|bar| format!("audio_panel.scale_{bar}"));
    let expected: Vec<_> = iter::once("audio_panel.marker".to_owned())
        .chain(bars)
        .collect();
    assert_eq!(unplaced.lamps, expected);
    // A lamp is beside the key of the same name; the markers and the scale have none.
    for lamp in named {
        let has_key = bench.standing(&lamp.id()).is_some();
        let is_alone = ["marker_", "scale_"]
            .iter()
            .any(|of| lamp.name.starts_with(of));
        assert_eq!(has_key, !is_alone, "{}", lamp.id());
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

/// From the hand in the cockpit to the light above the key.
#[test]
fn the_keys_of_the_audio_panel_light_their_lamps() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 3.0);
    let first = [
        "mic_com1",
        "hear_com1",
        "intercom_pilot",
        "intercom_copilot",
    ];
    let mut expected = names(first);
    assert_eq!(lit_beside(&bench), expected);
    for key in [
        "hear_com2",
        "hear_nav1",
        "hear_nav2",
        "marker",
        "speaker",
        "intercom_passengers",
        "intercom_passengers",
        "marker",
        "hear_com2",
        "telephone",
        "music1",
        "music2",
        "music1",
        "squelch",
        "squelch",
    ] {
        press_in_cockpit(&mut bench, key);
        if !expected.remove(key) {
            expected.insert(key.to_owned());
        }
        assert_eq!(lit_beside(&bench), expected, "{key}");
    }
    press_in_cockpit(&mut bench, "mic_com2");
    for (off, on) in [("mic_com1", "mic_com2"), ("hear_com1", "hear_com2")] {
        assert!(expected.remove(off) && expected.insert(on.to_owned()));
    }
    // Those that have no light for want of what they select, and the radio that is talked on.
    for key in ["mic_com2", "hear_auxiliary", "play"] {
        press_in_cockpit(&mut bench, key);
        assert_eq!(lit_beside(&bench), expected, "{key}");
    }
}

/// 190-01134-12, "Blue-Select Mode": while it is chosen who hears the telephone, the lamps above the
/// places shine in blue, and with that of the telephone no other.
#[test]
fn the_lamps_that_tell_who_hears_the_telephone_are_blue() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 0.2);
    let blue = |bench: &Bench| {
        let lights = bench.avionics().unwrap().lamps().iter();
        let blue = lights.zip(lamps::named()).filter(|(light, _)| {
            let [red, _, blue] = light.colour;
            blue > red
        });
        blue.map(|(_, lamp)| lamp.name).collect::<BTreeSet<_>>()
    };
    assert_eq!(blue(&bench), names([]));
    press_in_cockpit(&mut bench, "audio_push");
    let places = [
        "intercom_pilot",
        "intercom_copilot",
        "intercom_passengers",
        "telephone",
    ];
    assert_eq!(blue(&bench), names(places));
    press_in_cockpit(&mut bench, "audio_push");
    assert_eq!(blue(&bench), names([]));
}

/// Presses a key of the audio panel, which is wired to the deck without a screen.
fn press_in_cockpit(bench: &mut Bench, key: &str) {
    for work in [ControlWork::ToDetent(1), ControlWork::Release] {
        assert!(bench.work(&format!("audio_panel.{key}"), work), "{key}");
        fly(bench, 0.1);
    }
}

/// It tests itself as its power comes on, and comes to what it was left with.
#[test]
fn the_lamps_of_the_audio_panel_are_all_lit_as_its_power_comes_back() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 3.0);
    press_in_cockpit(&mut bench, "intercom_copilot");
    let left = lit_beside(&bench);
    assert!(bench.work(SWITCH, OFF));
    fly(&mut bench, 1.0);
    assert_eq!(lit_beside(&bench), names([]));
    assert!(bench.work(SWITCH, ControlWork::ToDetent(1)));
    fly(&mut bench, 1.0);
    let testing = lit_beside(&bench);
    assert_eq!(testing.len(), AUDIO_LAMPS.len());
    fly(&mut bench, 3.0);
    assert_eq!(lit_beside(&bench), left);
    bench.rewind(3.0).unwrap();
    assert_eq!(lit_beside(&bench), testing);
}
