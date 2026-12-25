//! The fuel used and the fuel for the tank reminder, with the reset that needs no pilot.

use super::power_cycle;
use crate::aircraft::c172s;
use crate::command::{Command, Setting};
use crate::demo::Flier;
use crate::sensed::Sensed;
use crate::suite::Suite;
use crate::suite::engine::EngineCommand;
use crate::suite::settings::{EngineSetup, FuelUsedReset};

/// Gallons per hour in the air.
const FLOW_GPH: f64 = 12.0;

fn cruising(sensed: &mut Sensed) {
    sensed.engine.rpm = Some(2_400.0);
    sensed.engine.fuel_flow_gph = Some(FLOW_GPH);
}

fn standing(sensed: &mut Sensed, rpm: f64) {
    sensed.on_ground = true;
    sensed.engine.rpm = Some(rpm);
    sensed.engine.fuel_flow_gph = Some(rpm / 1_000.0);
    if let Some(fix) = &mut sensed.gps {
        fix.ground_speed_kt = 0.0;
    }
    if let Some(air) = &mut sensed.air {
        air.ias_kt = 0.0;
    }
}

fn parked(sensed: &mut Sensed) {
    standing(sensed, 0.0);
}

fn idling(sensed: &mut Sensed) {
    standing(sensed, 1_000.0);
}

fn set(flier: &mut Flier, fuel_used_reset: FuelUsedReset) {
    let setup = EngineSetup { fuel_used_reset };
    flier.send(Command::Set(Setting::Engine(setup)));
}

/// In the air for so long that one and a half gallons are used, with a reminder every two.
fn under_way(reset: FuelUsedReset) -> Flier {
    let mut flier = Flier::at(270.0, 20.0, 270.0);
    flier.fault = cruising;
    let mut alarms = flier.suite.settings.alarms;
    alarms.fuel_tank_gal = Some(2.0);
    flier.send(Command::Set(Setting::Alarms(alarms)));
    flier.send(Command::Engine(EngineCommand::FuelRemaining(40.0)));
    set(&mut flier, reset);
    flier.fly(450.0);
    assert!((used(&flier) - 1.5).abs() < 0.02, "{}", used(&flier));
    flier
}

fn cycle(flier: &mut Flier) {
    flier.suite = power_cycle(flier, &flier.world);
}

fn go_on(flier: &mut Flier, how: fn(&mut Sensed), seconds: f64) {
    flier.fault = how;
    flier.fly(seconds);
}

fn used(flier: &Flier) -> f64 {
    flier.suite.engine.fuel_used_gal
}

fn reminders(flier: &Flier) -> usize {
    let messages = flier.suite.alerts.messages.iter();
    messages.filter(|m| m.text == "Switch Fuel Tanks").count()
}

#[test]
fn the_fuel_used_begins_anew_as_the_engine_is_started_for_the_next_flight() {
    let mut flier = under_way(FuelUsedReset::Auto);
    go_on(&mut flier, parked, 30.0);
    let before = used(&flier);
    let remaining = flier.suite.engine.fuel_remaining().unwrap();
    let hours = flier.suite.engine.total_h;
    cycle(&mut flier);
    let setup = flier.suite.settings.engine;
    assert_eq!(setup.fuel_used_reset, FuelUsedReset::Auto);
    // The last flight can still be read, but the tanks begin anew with the power.
    go_on(&mut flier, parked, 5.0);
    assert!((used(&flier) - before).abs() < 1e-9);
    assert!(flier.suite.tanks.used_gal.abs() < 1e-9);
    go_on(&mut flier, idling, 1.0);
    assert!(used(&flier) < 0.001, "{}", used(&flier));
    let engine = &flier.suite.engine;
    assert!((engine.fuel_remaining().unwrap() - remaining).abs() < 0.001);
    assert!((engine.total_h - hours).abs() < 0.001);
    // The takeoff belongs to the same flight. The reminder takes the full two gallons.
    go_on(&mut flier, idling, 360.0);
    go_on(&mut flier, cruising, 540.0);
    assert!((used(&flier) - 1.9).abs() < 0.02, "{}", used(&flier));
    assert_eq!(reminders(&flier), 0);
    flier.fly(75.0);
    assert_eq!(reminders(&flier), 1);
}

#[test]
fn it_begins_anew_once_for_every_time_the_power_comes_on() {
    let mut flier = under_way(FuelUsedReset::Auto);
    go_on(&mut flier, parked, 30.0);
    cycle(&mut flier);
    for how in [parked, idling] {
        go_on(&mut flier, how, 5.0);
    }
    assert!(used(&flier) < 0.01, "{}", used(&flier));
    // A second flight with the power on all the time.
    go_on(&mut flier, cruising, 450.0);
    for how in [parked, idling, cruising] {
        go_on(&mut flier, how, 30.0);
    }
    assert!(used(&flier) > 1.5, "{}", used(&flier));
}

/// The master switch of the avionics comes after the engine's.
#[test]
fn with_the_engine_running_already_it_begins_anew_as_the_aircraft_takes_off() {
    let mut flier = under_way(FuelUsedReset::Auto);
    go_on(&mut flier, idling, 30.0);
    cycle(&mut flier);
    go_on(&mut flier, idling, 30.0);
    assert!(used(&flier) > 1.5);
    go_on(&mut flier, cruising, 3.0);
    assert!(used(&flier) < 0.02, "{}", used(&flier));
}

#[test]
fn a_power_failure_in_the_air_is_not_the_start_of_a_flight() {
    let mut flier = under_way(FuelUsedReset::Auto);
    cycle(&mut flier);
    assert!(flier.suite.tanks.used_gal.abs() < 1e-9);
    flier.fly(30.0);
    // Neither is an engine that is started again there, nor the landing.
    go_on(&mut flier, |sensed| sensed.engine.rpm = Some(0.0), 5.0);
    go_on(&mut flier, cruising, 5.0);
    go_on(&mut flier, idling, 60.0);
    assert!(used(&flier) > 1.5, "{}", used(&flier));
    // The next takeoff is.
    go_on(&mut flier, cruising, 3.0);
    assert!(used(&flier) < 0.02, "{}", used(&flier));
}

#[test]
fn the_pilot_alone_resets_it_unless_it_is_set_up_otherwise() {
    let new = Flier::at(270.0, 20.0, 270.0).suite.settings.engine;
    assert_eq!(new.fuel_used_reset, FuelUsedReset::Manual);
    let mut flier = under_way(FuelUsedReset::Manual);
    go_on(&mut flier, parked, 30.0);
    cycle(&mut flier);
    let counted = flier.suite.tanks.used_gal;
    assert!((counted - 1.5).abs() < 0.02, "{counted}");
    for how in [parked, idling, cruising] {
        go_on(&mut flier, how, 5.0);
    }
    assert!(used(&flier) > 1.5);
    // Changed in flight, it is for the next time.
    set(&mut flier, FuelUsedReset::Auto);
    flier.fly(5.0);
    assert!(used(&flier) > 1.5);
    flier.send(Command::Engine(EngineCommand::ResetUsed));
    assert!(used(&flier) < 0.001);
}

/// A count that misses some of what was burnt is given up, also over the time without power.
#[test]
fn a_lost_count_of_the_fuel_used_is_there_again_with_the_next_flight() {
    let mut flier = under_way(FuelUsedReset::Auto);
    let unmeasured = |sensed: &mut Sensed| {
        cruising(sensed);
        sensed.engine.fuel_flow_gph = None;
    };
    go_on(&mut flier, unmeasured, 60.0);
    go_on(&mut flier, parked, 30.0);
    cycle(&mut flier);
    go_on(&mut flier, parked, 5.0);
    assert_eq!(flier.suite.engine.fuel_used(), None);
    go_on(&mut flier, idling, 1.0);
    let used = flier.suite.engine.fuel_used();
    assert!(used.is_some_and(|gal| gal < 0.001), "{used:?}");
}

#[test]
fn a_unit_that_has_lost_its_settings_resets_nothing_by_itself() {
    let mut flier = under_way(FuelUsedReset::Auto);
    go_on(&mut flier, parked, 30.0);
    let mut memory = flier.suite.memory();
    memory.settings = None;
    flier.suite = Suite::remembering(c172s("N12345"), memory);
    let setup = flier.suite.settings.engine;
    assert_eq!(setup.fuel_used_reset, FuelUsedReset::Manual);
    let counted = flier.suite.tanks.used_gal;
    assert!((counted - 1.5).abs() < 0.02, "{counted}");
    for how in [parked, idling, cruising] {
        go_on(&mut flier, how, 5.0);
    }
    assert!(used(&flier) > 1.5, "{}", used(&flier));
}
