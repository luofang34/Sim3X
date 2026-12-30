//! The lamps of the mode controller.

use alloc::vec::Vec;

use super::table::{at_localizer, cruise, on_course, on_localizer, on_radial, press as press_all};
use super::*;
use crate::command::Setting;
use crate::suite::afcs::Afcs;
use crate::suite::light::DIMMEST;
use crate::suite::mode_lamps::MODE_LAMPS;
use crate::suite::settings::{BacklightControl, DisplaySetup};

use AfcsKey::{
    Airspeed, Altitude, Approach, Autopilot, Descent, Director, Heading, Level, Navigation, Track,
    VerticalSpeed, YawDamper,
};

/// The keys whose lamps are lit, in the order of the lamps.
fn lit(flier: &Flier) -> Vec<AfcsKey> {
    flier.suite.mode_lamps().lit().collect()
}

#[test]
fn before_a_key_is_pressed_every_lamp_is_dark() {
    assert_eq!(lit(&cruise()), []);
}

#[test]
fn every_lamp_is_dark_without_power() {
    let mut flier = cruise();
    press(&mut flier, Autopilot);
    let lamps = flier.suite.mode_lamps();
    for key in MODE_LAMPS {
        let is_lit = [Autopilot, Director].contains(&key);
        assert_eq!(lamps.brightness(key) > 0.0, is_lit, "{key:?}");
        assert!(lamps.dark().brightness(key).abs() < f32::EPSILON);
    }
    assert_eq!(lamps.dark().lit().count(), 0);
}

/// What each key switches on has its lamp, and what gives way to it has it no more.
#[test]
fn the_lamp_beside_a_key_is_lit_while_its_mode_flies() {
    let mut flier = cruise();
    for (key, expected) in [
        (Director, &[Director][..]),
        (Autopilot, &[Autopilot, Director]),
        (Heading, &[Autopilot, Director, Heading]),
        (Altitude, &[Autopilot, Director, Heading, Altitude]),
        (Track, &[Autopilot, Director, Track, Altitude]),
        (VerticalSpeed, &[Autopilot, Director, Track, VerticalSpeed]),
        (Airspeed, &[Autopilot, Director, Track, Airspeed]),
        // The same key again leaves the mode for the hold of the pitch, which has no key.
        (Airspeed, &[Autopilot, Director, Track]),
        (Level, &[Autopilot, Director, Level]),
        // The director stays when the pilot flies.
        (Autopilot, &[Director, Level]),
        (Director, &[]),
    ] {
        press(&mut flier, key);
        flier.fly(0.1);
        assert_eq!(lit(&flier), expected, "after {key:?}");
    }
}

/// A key selects a mode that may have to wait for what it follows. Its lamp tells of the
/// selection.
#[test]
fn the_lamp_of_a_mode_that_is_armed_is_lit_too() {
    let mut flier = at_localizer(290.0, 9.0, 90.0);
    press_all(&mut flier, &[Heading, Navigation]);
    flier.fly(0.1);
    let afcs = &flier.suite.afcs;
    assert_eq!(afcs.lateral(), Some(Lateral::Heading));
    assert_eq!(afcs.lateral_armed(), Some(Lateral::Localizer));
    assert_eq!(lit(&flier), [Director, Heading, Navigation]);
}

/// Of an approach with a path only the key of the approach is lit, which selects both.
#[test]
fn an_approach_with_a_path_lights_its_own_key_and_not_that_of_the_course() {
    let mut flier = on_localizer();
    press_all(&mut flier, &[Autopilot, Approach]);
    flier.fly(0.1);
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Localizer));
    assert_eq!(
        flier.suite.afcs.vertical_armed().path,
        Some(Vertical::Glideslope)
    );
    assert_eq!(lit(&flier), [Autopilot, Director, Approach]);
    // The key of the course takes the path away and leaves the course.
    press(&mut flier, Navigation);
    flier.fly(0.1);
    assert_eq!(lit(&flier), [Autopilot, Director, Navigation]);
}

/// Without any signal to navigate by, after the autopilot has flown one with `keys` pressed.
fn lost_from(start: fn() -> Flier, keys: &[AfcsKey]) -> Flier {
    let mut flier = start();
    press_all(&mut flier, keys);
    flier.fly(2.0);
    assert!(lit(&flier).contains(&Navigation));
    flier.fault = |sensed| {
        sensed.nav = [None, None];
        sensed.gps = None;
    };
    flier
}

/// 190-02472-00, "AFCS System Alerts": the light of a mode that has lost its data flashes, as
/// long as its name does. A station may come back, so its mode waits for it afterwards.
#[test]
fn the_lamp_of_a_mode_that_lost_its_data_flashes() {
    for (start, afterwards) in [
        (on_course as fn() -> Flier, &[Autopilot, Director][..]),
        (on_localizer, &[Autopilot, Director]),
        (on_radial, &[Autopilot, Director, Navigation]),
    ] {
        let mut flier = lost_from(start, &[Autopilot, Navigation]);
        let mut seen = Vec::new();
        for _ in 0..90 {
            flier.fly(0.1);
            seen.push(lit(&flier).contains(&Navigation));
        }
        let turns = seen.windows(2).filter(|two| two[0] != two[1]).count();
        assert!((16..=18).contains(&turns), "{turns}: {seen:?}");
        flier.fly(1.5);
        for _ in 0..10 {
            flier.fly(0.1);
            assert_eq!(lit(&flier), afterwards);
        }
    }
}

/// The same section: it stops when the crew presses the key of that mode or selects another.
#[test]
fn a_lamp_flashes_no_more_once_the_crew_has_answered() {
    for (key, expected) in [
        (Navigation, &[Autopilot, Director][..]),
        (Heading, &[Autopilot, Director, Heading]),
    ] {
        let mut flier = lost_from(on_localizer, &[Autopilot, Navigation]);
        flier.fly(2.0);
        press(&mut flier, key);
        for _ in 0..12 {
            flier.fly(0.1);
            assert_eq!(lit(&flier), expected, "{key:?}");
        }
    }
}

/// 190-02472-00, "AFCS Controls": it comes on with the autopilot and stays after it.
#[test]
fn the_lamp_of_the_yaw_damper_is_lit_only_where_one_is_fitted() {
    for (fitted, with, after) in [
        (
            true,
            &[Autopilot, Director, YawDamper][..],
            &[Director, YawDamper][..],
        ),
        (false, &[Autopilot, Director], &[Director]),
    ] {
        let mut flier = cruise();
        flier.suite.aircraft.autopilot.fitted.yaw_damper = fitted;
        flier.suite.afcs = Afcs::tested(&flier.suite.aircraft);
        flier.fly(0.1);
        press(&mut flier, Autopilot);
        flier.fly(0.1);
        assert_eq!(lit(&flier), with);
        press(&mut flier, Autopilot);
        flier.fly(0.1);
        assert_eq!(lit(&flier), after);
        press(&mut flier, YawDamper);
        flier.fly(0.1);
        assert_eq!(lit(&flier), [Director]);
    }
}

/// The descent waits armed while the altitude is held, and both keys tell of it.
#[test]
fn the_lamp_of_a_descent_that_is_armed_is_lit_beside_that_of_the_altitude() {
    let mut flier = table::descent(1_000.0);
    flier.fly(0.1);
    let armed: Vec<Vertical> = flier.suite.afcs.vertical_armed().modes().collect();
    assert!(armed.contains(&Vertical::Descent), "{armed:?}");
    let expected = [Autopilot, Director, Navigation, Altitude, Descent];
    assert_eq!(lit(&flier), expected);
    table::until_vertical(&mut flier, 900.0, Vertical::Descent);
    assert_eq!(flier.suite.afcs.vertical(), Some(Vertical::Descent));
    assert_eq!(lit(&flier), [Autopilot, Director, Navigation, Descent]);
}

/// 190-01115-01, section 24.10.4: the light on the controller alone dims them, and neither
/// the dimmer of the panel's lighting nor what the pilot has set up of the display.
#[test]
fn the_lamps_are_dimmed_by_the_light_in_the_cockpit_alone() {
    let mut flier = cruise();
    press(&mut flier, Director);
    let display = DisplaySetup {
        backlight_control: BacklightControl::Manual,
        backlight: 0.3,
        ..flier.suite.settings.display
    };
    flier.send(Command::Set(Setting::Display(display)));
    let mut seen = Vec::new();
    for lux in [Some(0.0), Some(30.0), Some(100_000.0), None] {
        flier.suite.sensed.cockpit_lux = lux;
        flier.suite.sensed.light_bus = None;
        let alone = flier.suite.mode_lamps().brightness(Director);
        flier.suite.sensed.light_bus = Some(0.5);
        let with_dimmer = flier.suite.mode_lamps().brightness(Director);
        assert!((alone - with_dimmer).abs() < f32::EPSILON, "{lux:?}");
        seen.push(alone);
    }
    let [dark, dusk, sun, unknown] = seen[..] else {
        panic!("{seen:?}");
    };
    assert!((dark - DIMMEST).abs() < 1e-6, "still seen: {dark}");
    assert!(dusk > dark && dusk < sun, "{seen:?}");
    assert!((sun - 1.0).abs() < 1e-6 && (unknown - 1.0).abs() < 1e-6);
}
