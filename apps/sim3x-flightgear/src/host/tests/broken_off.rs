//! Flights that are interrupted.

use std::net::UdpSocket;

use sim3x_avionics::command::{Select, TunerId};
use sim3x_avionics::suite::afcs::AfcsKey;

use super::*;

/// Flies until the autopilot is engaged.
fn with_the_autopilot() -> Together {
    let mut together = Together::new();
    together.fly(10.0);
    together.press(Command::Afcs(AfcsKey::Autopilot));
    together.until(5, |suite| suite.afcs.is_engaged());
    together
}

fn alerts(suite: &Suite) -> Vec<&str> {
    let crew = suite.alerts.crew.iter();
    crew.map(|alert| alert.text.as_str()).collect()
}

#[test]
fn records_that_stop_flag_the_instruments_and_those_that_come_back_clear_them() {
    let mut together = with_the_autopilot();
    together.wait(0.75);
    let late = together.shown();
    assert!(
        late.sensed.attitude.is_some() && late.afcs.is_engaged(),
        "a hitch"
    );
    together.wait(0.5);
    let failing = together.shown();
    assert!(failing.sensed.attitude.is_none() && failing.sensed.air.is_none());
    assert!(
        failing.sensed.gps.is_some(),
        "it gives a place once a second"
    );
    assert!(!failing.afcs.is_engaged() && !together.flightgear.has_controls());
    assert!(failing.flight.altitude_ft.is_none());
    let told = alerts(&failing);
    assert!(
        told.contains(&"AHRS FAIL") && told.contains(&"ADC FAIL"),
        "{told:?}"
    );
    together.wait(1.0);
    let failed = together.shown();
    assert!(failed.sensed.gps.is_none() && failed.sensed.traffic.is_none());
    assert_eq!(failed.sensed.engine, Default::default());
    together.wait(30.0);
    let uptime_s = failed.sensed.uptime_s + 30.0;
    assert!((together.shown().sensed.uptime_s - uptime_s).abs() < 0.3);

    together.fly(0.2);
    let back = together.shown();
    assert!(back.sensed.attitude.is_some() && back.sensed.gps.is_some());
    assert!((back.flight.altitude_ft.unwrap() - 3_000.0).abs() < 100.0);
    let told = alerts(&back);
    assert!(
        !told.contains(&"AHRS FAIL") && !told.contains(&"ADC FAIL"),
        "{told:?}"
    );
    assert!(!back.afcs.is_engaged(), "only the pilot engages it");
    assert!(
        (back.sensed.uptime_s - uptime_s).abs() < 0.6,
        "it was on all the time"
    );
}

#[test]
fn records_of_another_version_are_no_sensors() {
    let mut together = Together::new();
    together.fly(1.0);
    let line = together
        .flightgear
        .line()
        .replacen("sim3x-1 ", "sim3x-2 ", 1);
    for _ in 0..12 {
        together.now += Duration::from_millis(250);
        together.flightgear.send_line(&line);
        assert_eq!(
            together.host.step_blocking(together.now).unwrap(),
            Stepped::Alone
        );
    }
    let shown = together.shown();
    assert!(shown.sensed.attitude.is_none() && shown.sensed.gps.is_none());
}

#[test]
fn a_second_flightgear_is_left_alone_while_the_first_flies() {
    let mut together = with_the_autopilot();
    let other = UdpSocket::bind("127.0.0.1:0").unwrap();
    let line = together.flightgear.line().replace("39.1", "51.1");
    let send = |to| other.send_to(line.as_bytes(), to).unwrap();
    send(together.host.records_address());
    // The next record of the first is behind it, and so the host has had both.
    together.frame();
    let suite = together.host.suite();
    assert!(suite.afcs.is_engaged() && suite.sensed.gps.unwrap().at.lat_deg < 51.0);
    together.wait(1.5);
    send(together.host.records_address());
    assert_eq!(together.step(), Stepped::Heard, "the first is gone");
    let at = together.host.suite().sensed.gps.unwrap().at;
    assert!(at.lat_deg > 51.0, "{at:?}");
}

#[test]
fn a_flightgear_started_again_finds_the_avionics_switched_on_anew() {
    let mut together = with_the_autopilot();
    let tune = RadioCommand::Active(TunerId::Com(0), 124_350);
    together.press(Command::Radio(tune));
    together.until(5, |suite| suite.radios.com[0].active_khz == 124_350);
    together.wait(5.0);
    together.start_flightgear();
    together.flightgear.aircraft.clock_s = 0.5;
    together.flightgear.aircraft.on_ground = true;
    together.fly(0.2);
    let shown = together.shown();
    assert!(shown.sensed.uptime_s < 0.5, "{}", shown.sensed.uptime_s);
    assert!(shown.sensed.on_ground && !shown.afcs.is_engaged());
    assert_eq!(shown.radios.com[0].active_khz, 124_350, "it remembers");
    let com = "/instrumentation/comm[0]/frequencies/selected-mhz";
    while together.flightgear.tree.number(com) != Some(124.35) {
        together.flightgear.take_settings_blocking();
    }
}

#[test]
fn a_pause_stops_the_avionics_and_not_the_crew() {
    let mut together = with_the_autopilot();
    together.read_card();
    let before = together.shown();
    for _ in 0..100 {
        together.flightgear.send();
        assert_eq!(
            together.step(),
            Stepped::Heard,
            "the controls are not moved"
        );
    }
    assert_eq!(together.shown(), before);
    together.press(Command::Select(Select::Heading(200.0)));
    assert_eq!(together.host.suite().selections.heading_deg, 200.0);
    together.frame();
    assert!(
        together.host.suite().afcs.is_engaged(),
        "it goes on where it was"
    );
}
