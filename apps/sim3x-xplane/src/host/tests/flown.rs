//! Flights in which everything works.

use super::*;

#[test]
fn a_crew_at_a_tablet_turns_the_aircraft_and_levels_it_off() {
    let mut together = Together::engaged();
    for command in [
        Command::Select(Select::Heading(130.0)),
        Command::Select(Select::Altitude(3_400.0)),
        Command::Afcs(AfcsKey::VerticalSpeed),
        Command::Afcs(AfcsKey::Wheel(7)),
    ] {
        together.press(command);
    }
    together.until(20, |suite| {
        suite.sensed.air.is_some_and(|air| air.vs_fpm > 550.0)
    });
    together.until(120, |suite| {
        let heading = suite.sensed.attitude.and_then(|is| is.heading_deg);
        suite.afcs.vertical() == Some(Vertical::Altitude)
            && heading.is_some_and(|heading| wrap_180(heading - 130.0).abs() < 1.5)
    });
    together.fly(20.0);
    let xplane = &together.xplane;
    assert!((xplane.altitude_ft - 3_400.0).abs() < 30.0, "{xplane:?}");
    // The heading that was selected is magnetic.
    assert!((xplane.heading_deg - 119.0).abs() < 1.5, "{xplane:?}");
    assert!(xplane.roll_deg.abs() < 2.0, "{xplane:?}");
}

#[test]
fn the_servos_are_off_as_soon_as_the_pilot_disconnects() {
    let mut together = Together::engaged();
    together.disconnect();
    assert_eq!(together.servos(), [0.0; 3]);
    let trim = together.xplane.get(TRIM);
    together.fly(2.0);
    assert_eq!(together.servos(), [0.0; 3]);
    assert_eq!(together.xplane.get(TRIM), trim);
}

#[test]
fn the_servos_are_off_in_a_pause_and_on_again_after_it() {
    let mut together = Together::engaged();
    for stands in ["sim/time/paused", "sim/time/is_in_replay"] {
        together.xplane.set(stands, 1.0);
        let began = Instant::now();
        while together.servos() != [0.0; 3] {
            assert!(began.elapsed() < PATIENCE, "{stands}");
            assert_eq!(together.turn(), Stepped::Alone, "{stands}");
        }
        assert!(together.suite().sensed.attitude.is_some());
        assert!(together.suite().afcs.is_engaged(), "{stands}");
        together.xplane.set(stands, 0.0);
        together.fly(1.0);
        assert_eq!(together.servos()[0], 1.0, "{stands}");
    }
}

#[test]
fn the_radios_and_the_altimeter_follow_the_panel_and_catch_up() {
    let mut together = Together::new();
    let com = "sim/cockpit2/radios/actuators/com1_frequency_hz_833";
    let altimeter = "sim/cockpit2/gauges/actuators/barometer_setting_in_hg_pilot";
    together.listen();
    together.press(Command::Radio(RadioCommand::Active(
        TunerId::Com(0),
        124_350,
    )));
    together.press(Command::Select(Select::Baro(30.12)));
    together.until(5, |suite| {
        suite.radios.com[0].active_khz == 124_350 && suite.selections.baro_inhg == 30.12
    });
    together.fly(FRAME_S);
    assert_eq!(together.xplane.get(com), 124_350.0);
    assert_eq!(together.xplane.get(altimeter), 30.12);
    // As when a datagram was lost, or another flight began.
    together.xplane.set(com, 118_000.0);
    together.fly(2.0);
    assert_eq!(together.xplane.get(com), 124_350.0);
}

#[test]
fn both_altimeters_have_one_setting_whichever_is_set() {
    let mut together = Together::new();
    together.listen();
    together.fly(1.0);
    together.press(Command::Select(Select::Baro(30.12)));
    together.fly(1.0);
    assert_eq!(together.xplane.get(SETTING_2), 30.12);
    assert!(together.suite().status.miscompares.is_empty());
    together.fly(3.0);
    // The knob of the standby altimeter in X-Plane's cockpit.
    together.xplane.set(SETTING_2, 29.80);
    together.fly(1.0);
    assert!((together.suite().selections.baro_inhg - 29.80).abs() < 1e-3);
    assert!(together.suite().status.miscompares.is_empty());
}
