//! Flights in which everything works.

use std::sync::atomic::Ordering;

use sim3x_avionics::command::{Select, TunerId};
use sim3x_avionics::earth::wrap_180;
use sim3x_avionics::sensed::Yoke;
use sim3x_avionics::suite::afcs::{AfcsKey, Lateral, Vertical};

use super::*;

/// The servos test themselves for a while after the power comes on.
const TEST_S: f64 = 10.0;

fn heading(suite: &Suite) -> f64 {
    let attitude = suite.sensed.attitude.unwrap();
    attitude.heading_deg.unwrap()
}

#[test]
fn a_crew_at_a_tablet_turns_the_aircraft_and_levels_it_off() {
    let mut together = Together::new();
    let shown = together.until(12, |suite| suite.sensed.uptime_s > 9.0);
    assert!((shown.flight.altitude_ft.unwrap() - 3_000.0).abs() < 60.0);
    assert!(!shown.afcs.is_engaged());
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
        level
            && suite.afcs.vertical() == Some(Vertical::Altitude)
            && wrap_180(heading(suite) - 130.0).abs() < 1.5
    });
    assert!((settled.flight.altitude_ft.unwrap() - 3_400.0).abs() < 30.0);
    let aircraft = &together.flightgear.aircraft;
    assert!(
        (aircraft.altitude_ft - 3_400.0).abs() < 30.0,
        "{aircraft:?}"
    );
    assert!(aircraft.roll_deg.abs() < 5.0, "{aircraft:?}");
}

#[test]
fn the_pilot_has_the_controls_while_the_autopilot_is_off() {
    let mut together = Together::new();
    together.fly(TEST_S);
    assert_eq!(together.moved, 0);
    together.press(Command::Afcs(AfcsKey::Autopilot));
    together.until(5, |suite| suite.afcs.is_engaged());
    let held = Yoke {
        disconnect: true,
        trim: 0,
    };
    together.act(&[CrewAction::Hold(held)]);
    together.until(5, |suite| !suite.afcs.is_engaged());
    let moved = together.moved;
    assert!(moved > 0, "the autopilot had them");
    together.fly(1.0);
    assert_eq!(together.moved, moved);
    let trim = together
        .flightgear
        .tree
        .number("/controls/flight/elevator-trim");
    let nose_up = Yoke {
        disconnect: false,
        trim: 1,
    };
    together.act(&[CrewAction::Hold(nose_up)]);
    together.until(5, |suite| suite.sensed.servos.trim_switch);
    together.fly(1.0);
    let trimmed = together
        .flightgear
        .tree
        .number("/controls/flight/elevator-trim");
    assert!(
        trimmed.unwrap() < trim.unwrap() - 0.04,
        "{trim:?} {trimmed:?}"
    );
}

#[test]
fn the_radios_follow_the_panel_and_catch_up_with_what_they_missed() {
    let mut together = Together::new();
    let com = "/instrumentation/comm[0]/frequencies/selected-mhz";
    together.fly(FRAME_S);
    together.flightgear.take_settings_blocking();
    let at_first = together.flightgear.tree.number(com).unwrap();
    assert!((at_first - 124.35).abs() > 1e-6);
    together.press(Command::Radio(RadioCommand::Active(
        TunerId::Com(0),
        124_350,
    )));
    together.until(5, |suite| suite.radios.com[0].active_khz == 124_350);
    while together.flightgear.tree.number(com) != Some(124.35) {
        together.flightgear.take_settings_blocking();
    }
    // As after a start of FlightGear anew, or a line that was lost.
    together.flightgear.tree.set(com, 118.0);
    together.fly(2.0);
    while together.flightgear.tree.number(com) != Some(124.35) {
        together.flightgear.take_settings_blocking();
    }
}

#[test]
fn it_keeps_what_the_unit_knows_when_it_is_told_to_stop() {
    let folder = tempfile::tempdir().unwrap();
    let inputs = Inputs::on_any_port();
    let arguments = arguments(&folder, &inputs);
    let host = Host::open_blocking(&arguments).unwrap();
    let panel = host.panel_address();
    let stop = Arc::new(AtomicBool::new(false));
    let running = {
        let stop = Arc::clone(&stop);
        let run = move || host.run_blocking(&stop);
        std::thread::Builder::new()
            .name("flightgear host".to_owned())
            .spawn(run)
            .unwrap()
    };
    let mut station = calling(panel);
    let tune = CrewAction::Command(Command::Radio(RadioCommand::Active(
        TunerId::Com(0),
        124_350,
    )));
    let (began, mut said) = (Instant::now(), false);
    loop {
        assert!(began.elapsed() < PATIENCE, "{:?}", station.ended());
        if station.ended().is_some() {
            station = calling(panel);
            said = false;
        }
        let Some(shown) = station.latest_blocking(Duration::from_millis(40)) else {
            continue;
        };
        if shown.suite.radios.com[0].active_khz == 124_350 {
            break;
        }
        // It keeps its memory now and then, and has done so before it is first shown.
        said = said || station.send(&tune).is_ok();
    }
    stop.store(true, Ordering::SeqCst);
    running.join().unwrap().unwrap();
    let again = Host::open_blocking(&arguments).unwrap();
    assert_eq!(again.suite().radios.com[0].active_khz, 124_350);
}
