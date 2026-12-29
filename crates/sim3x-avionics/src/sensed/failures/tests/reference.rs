//! What the attitude and heading reference gives when it was never calibrated, and what
//! becomes of the heading near iron.

use super::*;
use crate::demo::{STEP_S, steps_in};
use crate::sensed::{Attitude, Fault, FaultKind, Sensed, Unit};
use crate::suite::Reversion;

fn given(flier: &Flier) -> Option<Attitude> {
    flier.suite.sensed.attitude
}

/// The heading and whether it is doubtful.
fn heading(flier: &Flier) -> (Option<f64>, bool) {
    let attitude = given(flier).unwrap();
    (attitude.heading_deg, attitude.heading_doubtful)
}

fn on_wheels(sensed: &mut Sensed, ground_speed_kt: f64) {
    sensed.on_ground = true;
    sensed.gps.as_mut().unwrap().ground_speed_kt = ground_speed_kt;
}

fn stands(sensed: &mut Sensed) {
    on_wheels(sensed, 0.5);
}

fn switch(flier: &mut Flier, name: &str, on: bool) {
    assert!(flier.failures.switch(name, on), "{name}");
    flier.fly(0.2);
}

#[test]
fn a_reference_never_calibrated_gives_neither_attitude_nor_heading() {
    let fault = Fault {
        unit: Unit::Adahrs,
        kind: FaultKind::NotCalibrated,
    };
    for (standby, reversion) in [(false, Reversion::Failed), (true, Reversion::Standby)] {
        let mut flier = healthy();
        flier.standby = standby;
        switch(&mut flier, "attitude-not-calibrated", true);
        let suite = &flier.suite;
        assert_eq!(given(&flier).is_some(), standby);
        assert_eq!(suite.status.attitude, reversion);
        assert!(!suite.status.aligning, "it does not look for its level");
        assert!(suite.sensed.faults.contains(&fault));
        // The air data of the same unit need no calibration of its attitude.
        assert_eq!(suite.status.air, Reversion::Primary);
        switch(&mut flier, "attitude-not-calibrated", false);
        assert_eq!(flier.suite.status.attitude, Reversion::Primary);
    }
}

/// The heading, and whether it is doubtful, once the aircraft moves as `fault` has it.
fn rolling(flier: &mut Flier, fault: fn(&mut Sensed)) -> (Option<f64>, bool) {
    flier.fault = fault;
    flier.fly(0.1);
    heading(flier)
}

/// Iron near the magnetometer turns the needle of an aircraft that does not turn: the
/// heading it stands on is kept as long as it stands.
#[test]
fn an_anomaly_holds_the_heading_of_a_standing_aircraft() {
    let mut flier = healthy();
    flier.fault = stands;
    flier.fly(0.2);
    let stood_on = flier.heading();
    assert_eq!(heading(&flier), (Some(stood_on), false));
    switch(&mut flier, "magnetometer-disturbed", true);
    for _ in 0..5 {
        flier.heading_true += 4.0;
        flier.fly(0.1);
        assert_eq!(heading(&flier), (Some(stood_on), true));
    }
    switch(&mut flier, "magnetometer-disturbed", false);
    assert_eq!(heading(&flier), (Some(flier.heading()), false));
}

#[test]
fn an_anomaly_takes_the_heading_of_an_aircraft_that_is_shaken_where_it_stands() {
    let mut flier = healthy();
    flier.fault = stands;
    flier.fly(0.2);
    let stood_on = flier.heading();
    switch(&mut flier, "magnetometer-disturbed", true);
    flier.heading_true += 8.0;
    // Somebody leans on a wing and stays there.
    let leaned_on = rolling(&mut flier, |sensed| {
        stands(sensed);
        sensed.attitude.as_mut().unwrap().roll_deg += 1.5;
    });
    assert_eq!(leaned_on, (None, false));
    // It has not been turned, so it still stands on the heading it had.
    flier.fly(3.0);
    assert_eq!(heading(&flier), (Some(stood_on), true));
}

/// An engine shakes what it is bolted to a little, all the time.
#[test]
fn a_running_engine_does_not_take_the_heading_of_a_standing_aircraft() {
    let mut flier = healthy();
    flier.fault = |sensed| {
        stands(sensed);
        let tick = (sensed.uptime_s * 20.0) as u32;
        let to_and_fro = if tick.is_multiple_of(2) { 0.05 } else { -0.05 };
        let attitude = sensed.attitude.as_mut().unwrap();
        attitude.pitch_deg += to_and_fro;
        attitude.roll_deg -= to_and_fro;
    };
    flier.fly(1.0);
    let stood_on = flier.heading();
    switch(&mut flier, "magnetometer-disturbed", true);
    for _ in 0..steps_in(10.0) {
        flier.fly(STEP_S);
        assert_eq!(heading(&flier), (Some(stood_on), true));
    }
}

/// Nobody knows how far it was turned, so what is measured then is held.
#[test]
fn an_anomaly_takes_the_heading_of_an_aircraft_while_it_is_turned_where_it_stands() {
    let mut flier = healthy();
    flier.fault = stands;
    switch(&mut flier, "magnetometer-disturbed", true);
    flier.heading_true += 30.0;
    let turned = rolling(&mut flier, |sensed| {
        stands(sensed);
        sensed.attitude.as_mut().unwrap().turn_rate_dps = -1.5;
    });
    assert_eq!(turned, (None, false));
    let measured = flier.heading();
    assert_eq!(rolling(&mut flier, stands), (Some(measured), true));
    flier.heading_true += 5.0;
    assert_eq!(rolling(&mut flier, stands), (Some(measured), true));
}

/// Whoever stops near iron keeps what the satellites have helped to find.
#[test]
fn an_aircraft_that_comes_to_a_stop_near_iron_keeps_the_heading_it_rolled_on() {
    let mut flier = healthy();
    flier.fault = |sensed| on_wheels(sensed, 12.0);
    switch(&mut flier, "magnetometer-disturbed", true);
    let rolled_on = heading(&flier);
    assert_eq!(rolled_on, (Some(flier.heading()), true));
    flier.fault = stands;
    flier.heading_true += 6.0;
    flier.fly(1.0);
    assert_eq!(heading(&flier), rolled_on);
}

/// On the way straight on the ground the track of the satellites helps the heading, whatever
/// the magnetometer says.
#[test]
fn a_rolling_aircraft_keeps_a_doubtful_heading_while_the_satellites_help() {
    let mut flier = healthy();
    flier.fault = stands;
    switch(&mut flier, "magnetometer-disturbed", true);
    for along in [
        |sensed: &mut Sensed| on_wheels(sensed, 12.0),
        |sensed: &mut Sensed| {
            on_wheels(sensed, 12.0);
            sensed.attitude.as_mut().unwrap().turn_rate_dps = 2.0;
        },
    ] {
        flier.heading_true += 7.0;
        let rolls = rolling(&mut flier, along);
        assert_eq!(rolls, (Some(flier.heading()), true));
    }
}

#[test]
fn a_rolling_aircraft_has_no_heading_in_a_turn_or_without_the_satellites() {
    for fault in [
        |sensed: &mut Sensed| {
            on_wheels(sensed, 12.0);
            sensed.attitude.as_mut().unwrap().turn_rate_dps = 3.0;
        },
        |sensed: &mut Sensed| {
            on_wheels(sensed, 12.0);
            sensed.gps.as_mut().unwrap().integrity_lost = true;
        },
        // It was rolling when they were last heard.
        |sensed: &mut Sensed| {
            sensed.on_ground = true;
            sensed.gps = None;
        },
    ] {
        let mut flier = healthy();
        flier.fault = |sensed| on_wheels(sensed, 12.0);
        switch(&mut flier, "magnetometer-disturbed", true);
        assert_eq!(rolling(&mut flier, fault), (None, false));
    }
}

#[test]
fn an_anomaly_in_flight_leaves_a_doubtful_heading() {
    let mut flier = healthy();
    flier.standby = false;
    switch(&mut flier, "magnetometer-disturbed", true);
    assert_eq!(heading(&flier), (Some(flier.heading()), true));
    assert!(flier.suite.status.lacking.is_empty());
}
