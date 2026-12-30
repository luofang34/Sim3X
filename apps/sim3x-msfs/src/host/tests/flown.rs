//! Flights in which everything works.

use sim3x_avionics::command::{RadioCommand, Select, TunerId};
use sim3x_avionics::earth::wrap_180;
use sim3x_avionics::sensed::Yoke;
use sim3x_avionics::suite::Reversion;
use sim3x_avionics::suite::afcs::{Lateral, Vertical};

use super::*;

#[test]
fn a_crew_at_a_tablet_turns_the_aircraft_and_levels_it_off() {
    let mut together = Together::new();
    let shown = together.until(12, |suite| suite.sensed.uptime_s > 9.0);
    assert!((shown.flight.altitude_ft.unwrap() - 3_000.0).abs() < 60.0);
    assert!(!shown.afcs.is_engaged() && together.msfs.set == 0);
    for command in [
        Command::Select(Select::Heading(130.0)),
        Command::Select(Select::Altitude(3_400.0)),
        Command::Afcs(AfcsKey::Autopilot),
        Command::Afcs(AfcsKey::Heading),
        Command::Afcs(AfcsKey::VerticalSpeed),
        Command::Afcs(AfcsKey::Wheel(7)),
    ] {
        together.press(command);
    }
    let turning = together.until(20, |suite| {
        let roll = suite.sensed.attitude.map(|attitude| attitude.roll_deg);
        suite.afcs.is_engaged() && roll.is_some_and(|roll| roll > 12.0)
    });
    assert_eq!(turning.afcs.lateral(), Some(Lateral::Heading));
    let climbing = together.until(20, |suite| {
        suite.sensed.air.is_some_and(|air| air.vs_fpm > 550.0)
    });
    assert_eq!(climbing.afcs.vertical(), Some(Vertical::VerticalSpeed));
    let settled = together.until(120, |suite| {
        let level = suite.sensed.air.is_some_and(|air| air.vs_fpm.abs() < 40.0);
        let heading = suite.sensed.attitude.and_then(|is| is.heading_deg);
        level
            && suite.afcs.vertical() == Some(Vertical::Altitude)
            && heading.is_some_and(|is| wrap_180(is - 130.0).abs() < 1.5)
    });
    assert!((settled.flight.altitude_ft.unwrap() - 3_400.0).abs() < 30.0);
    let aircraft = &together.msfs.aircraft;
    let off_ft = aircraft.altitude_ft - 3_400.0;
    assert!(off_ft.abs() < 30.0, "{aircraft:?}");
    assert!(aircraft.roll_deg.abs() < 5.0, "{aircraft:?}");
}

/// The simulator's pressure altitude jumps by several feet. Taken for a climb, a jump would begin
/// the capture of the altitude far too early and have the aircraft hurry there.
#[test]
fn a_slow_climb_is_not_hurried_by_a_jumping_altitude() {
    let mut together = Together::new();
    together.msfs.aircraft.jumps = true;
    together.until(12, |suite| suite.sensed.uptime_s > 9.0);
    for command in [
        Command::Select(Select::Altitude(3_250.0)),
        Command::Afcs(AfcsKey::Autopilot),
        Command::Afcs(AfcsKey::VerticalSpeed),
        Command::Afcs(AfcsKey::Wheel(2)),
    ] {
        together.press(command);
    }
    let (mut left_ft, mut fastest_fpm) = (None, 0.0_f64);
    together.until(5, |suite| suite.afcs.is_engaged());
    assert_eq!(
        together.host.suite().afcs.vertical(),
        Some(Vertical::VerticalSpeed)
    );
    for _ in 0..3_000 {
        together.frame();
        let aircraft = &together.msfs.aircraft;
        // So slow a climb is captured where the altitude is held already. A frame brings two
        // steps, and the second one can go on from the capture to the hold.
        let vertical = together.host.suite().afcs.vertical();
        if matches!(
            vertical,
            Some(Vertical::SelectedCapture | Vertical::Altitude)
        ) {
            left_ft.get_or_insert(3_250.0 - aircraft.altitude_ft);
        }
        if left_ft.is_some() {
            fastest_fpm = fastest_fpm.max(aircraft.climb_ft_s() * 60.0);
        }
    }
    assert!(left_ft.is_some_and(|left| left < 60.0), "{left_ft:?}");
    assert!(fastest_fpm < 350.0, "{fastest_fpm} feet per minute");
    let off_ft = together.msfs.aircraft.altitude_ft - 3_250.0;
    assert!(off_ft.abs() < 30.0, "{off_ft} feet off");
}

#[test]
fn the_controls_go_back_to_the_pilot_and_stay_there() {
    let mut together = Together::with_the_autopilot();
    together.fly(20.0);
    let trim_deg = together.is("ELEVATOR TRIM POSITION");
    assert!(trim_deg > 0.5, "the trim motor holds it level: {trim_deg}");
    let held = Yoke {
        disconnect: true,
        trim: 0,
    };
    together.act(&[CrewAction::Hold(held)]);
    together.until(5, |suite| !suite.afcs.is_engaged());
    together.attend_until(|msfs| msfs.variables["AILERON POSITION"] == 0.0);
    assert_eq!(together.is("ELEVATOR POSITION"), 0.0, "a yoke let go of");
    let left_deg = together.is("ELEVATOR TRIM POSITION");
    assert!((left_deg - trim_deg).abs() < 1.0, "the trim stays");
    let set = together.msfs.set;
    let pilots = [("AILERON POSITION", 0.05), ("ELEVATOR POSITION", 0.1)];
    let pilots = pilots.map(|(name, at)| (name.to_owned(), at));
    together.msfs.variables.extend(pilots);
    together.fly(1.0);
    assert_eq!(together.msfs.set, set, "nothing moves them any more");
}

#[test]
fn the_disconnect_on_the_yoke_works_without_a_panel() {
    let mut together = Together::with_the_autopilot();
    together.msfs.press("AUTOPILOT_OFF");
    together.fly(0.2);
    assert!(!together.host.suite().afcs.is_engaged());
    together.attend_until(|msfs| msfs.variables["AILERON POSITION"] == 0.0);
    let set = together.msfs.set;
    together.fly(2.0);
    assert_eq!(together.msfs.set, set, "nothing moves them any more");
    assert!(!together.host.suite().sensed.servos.disconnect_held);
    assert!(together.host.suite().afcs.disconnected().is_some());
    // The key silences the alert first, and engages when it is pushed once more.
    together.press(Command::Afcs(AfcsKey::Autopilot));
    let silent = together.until(2, |suite| suite.afcs.disconnected().is_none());
    assert!(!silent.afcs.is_engaged());
    together.press(Command::Afcs(AfcsKey::Autopilot));
    together.until(5, |suite| suite.afcs.is_engaged());
}

/// The simulator sends the event of a button again and again while it is held.
#[test]
fn a_disconnect_that_is_held_is_one_press_and_the_next_silences_the_alert() {
    let mut together = Together::with_the_autopilot();
    for _ in 0..30 {
        together.msfs.press("AUTOPILOT_OFF");
        together.frame();
    }
    let afcs = &together.host.suite().afcs;
    assert!(
        !afcs.is_engaged() && afcs.disconnected().is_some(),
        "one press"
    );
    together.fly(1.2);
    let suite = together.host.suite();
    assert!(!suite.sensed.servos.disconnect_held && suite.afcs.disconnected().is_some());
    together.msfs.press("AUTOPILOT_OFF");
    together.fly(0.2);
    assert_eq!(together.host.suite().afcs.disconnected(), None);
}

/// A keyboard may take most of a second until it repeats a key for the first time.
#[test]
fn a_late_repeat_of_the_disconnect_silences_nothing_and_a_second_press_does() {
    let mut together = Together::with_the_autopilot();
    for (after_s, alerts) in [(0.8, true), (1.2, false)] {
        together.msfs.press("AUTOPILOT_OFF");
        together.fly(after_s);
        let suite = together.host.suite();
        assert!(!suite.afcs.is_engaged() && suite.afcs.disconnected().is_some());
        assert!(!suite.sensed.servos.disconnect_held, "the servos are free");
        together.msfs.press("AUTOPILOT_OFF");
        together.fly(0.2);
        let alert = together.host.suite().afcs.disconnected();
        assert_eq!(alert.is_some(), alerts, "{after_s} s later: {alert:?}");
    }
}

#[test]
fn the_trim_switch_on_the_yoke_disconnects_and_moves_the_trim_once() {
    let mut together = Together::with_the_autopilot();
    together.msfs.press("ELEV_TRIM_UP");
    together.fly(0.2);
    assert!(!together.host.suite().afcs.is_engaged());
    together.attend_until(|msfs| msfs.variables["AILERON POSITION"] == 0.0);
    let trim_deg = together.is("ELEVATOR TRIM POSITION");
    for _ in 0..50 {
        together.msfs.press("ELEV_TRIM_DN");
        together.frame();
    }
    assert!(together.host.suite().sensed.servos.trim_switch);
    let moved_deg = together.is("ELEVATOR TRIM POSITION") - trim_deg;
    assert!((moved_deg + 0.5).abs() < 1e-9, "{moved_deg} degrees");
}

#[test]
fn the_go_around_button_of_the_aircraft_works_without_a_panel() {
    let mut together = Together::with_the_autopilot();
    together.msfs.press("AUTO_THROTTLE_TO_GA");
    together.fly(0.2);
    let afcs = &together.host.suite().afcs;
    let modes = (afcs.lateral(), afcs.vertical());
    assert_eq!(modes, (Some(Lateral::GoAround), Some(Vertical::GoAround)));
    assert!(afcs.is_engaged(), "this aircraft's autopilot flies it");
    // One press is one, however long it counts as held.
    together.press(Command::Afcs(AfcsKey::Heading));
    together.fly(1.0);
    assert_eq!(together.host.suite().afcs.lateral(), Some(Lateral::Heading));
}

#[test]
fn the_simulators_own_autopilot_does_not_fly_on_with_ours() {
    let mut together = Together::new();
    let master = "AUTOPILOT MASTER".to_owned();
    together.msfs.variables.insert(master, 1.0);
    together.fly(10.0);
    assert_eq!(together.is("AUTOPILOT MASTER"), 1.0, "it flies alone");
    together.press(Command::Afcs(AfcsKey::Autopilot));
    together.until(5, |suite| suite.afcs.is_engaged());
    together.fly(0.2);
    assert_eq!(together.is("AUTOPILOT MASTER"), 0.0);
    assert!(together.host.suite().afcs.is_engaged());
}

#[test]
fn the_radios_and_the_altimeter_follow_the_panel() {
    let mut together = Together::new();
    let tune = RadioCommand::Active(TunerId::Com(0), 124_350);
    together.press(Command::Radio(tune));
    together.press(Command::Select(Select::Baro(29.80)));
    together.until(5, |suite| suite.radios.com[0].active_khz == 124_350);
    together.fly(0.2);
    together.attend_until(|msfs| {
        let baro_inhg = msfs.variables.get("KOHLSMAN SETTING HG:1");
        msfs.variables.get("COM ACTIVE FREQUENCY:1") == Some(&124_350.0)
            && baro_inhg.is_some_and(|is| (is - 29.80).abs() < 0.003)
    });
    together.fly(0.2);
    let keys = together.msfs.keys.len();
    together.fly(3.0);
    let more = &together.msfs.keys[keys..];
    assert!(more.is_empty(), "what is set is left alone: {more:?}");
}

#[test]
fn ice_in_the_tube_is_told_by_the_standby_which_stands_in_without_the_other() {
    let mut together = Together::new();
    together.fly(12.0);
    let status = &together.host.suite().status;
    assert!(status.miscompares.is_empty(), "{:?}", status.miscompares);
    assert!(status.uncompared.is_empty(), "{:?}", status.uncompared);
    together.msfs.aircraft.iced_kt = 30.0;
    together.fly(1.0);
    assert_eq!(together.host.suite().status.miscompares, ["IAS"]);
    together.msfs.lacks = Some("AIRSPEED INDICATED");
    together.fly(1.0);
    let suite = together.host.suite();
    assert_eq!(suite.status.air, Reversion::Standby);
    let ias_kt = suite.sensed.air.map(|air| air.ias_kt);
    assert!(
        ias_kt.is_some_and(|ias| (ias - 100.0).abs() < 2.0),
        "{ias_kt:?}"
    );
}
