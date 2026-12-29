//! The engine monitor: the fuel computer, the hours and lean assist.

use super::{heard, told};
use crate::aircraft::{TotalTime, c172s};
use crate::command::{Command, Setting};
use crate::demo::{Flier, STEP_S, steps_in};
use crate::navdata::EmptyNavDb;
use crate::refusal::Refusal;
use crate::sensed::{EngineSensors, Sensed};
use crate::suite::Suite;
use crate::suite::alerts::{AlertLevel, Sound};
use crate::suite::engine::EngineCommand;
use crate::suite::settings::AlarmSetup;
use crate::suite::tanks::TankTimer;

fn running(flow_gph: f64) -> Sensed {
    Sensed {
        engine: EngineSensors {
            rpm: Some(2_400.0),
            manifold_inhg: Some(24.0),
            fuel_flow_gph: Some(flow_gph),
            oil_psi: Some(60.0),
            ..EngineSensors::default()
        },
        ..Sensed::default()
    }
}

fn ask(suite: &mut Suite, command: EngineCommand) -> Result<(), Refusal> {
    suite.command(Command::Engine(command), &EmptyNavDb)
}

fn run(suite: &mut Suite, sensed: &Sensed, seconds: u32) {
    for _ in 0..seconds {
        suite.step(sensed.clone(), 1.0, &EmptyNavDb);
    }
}

#[test]
fn the_fuel_computer_counts_and_is_calibrated() {
    let mut suite = Suite::new(c172s("N12345"));
    ask(&mut suite, EngineCommand::FuelRemaining(35.0)).unwrap();
    let sensed = running(10.0);
    run(&mut suite, &sensed, 3_600);
    assert!((suite.engine.fuel_used_gal - 10.0).abs() < 0.01);
    assert!((suite.engine.fuel_remaining_gal - 25.0).abs() < 0.01);
    let hours = suite.engine.endurance_h(&sensed.engine).unwrap();
    assert!((hours - 2.5).abs() < 0.01);
    assert!((0.6..0.8).contains(&suite.engine.power.unwrap()));
    ask(&mut suite, EngineCommand::CalibrateFlow(11.0)).unwrap();
    let flow = suite.engine.flow_gph(&sensed.engine).unwrap();
    assert!((flow - 11.0).abs() < 0.01);
}

#[test]
fn the_flow_is_corrected_by_what_was_used_or_by_a_percentage() {
    let mut suite = Suite::new(c172s("N12345"));
    let sensed = running(35.0);
    run(&mut suite, &sensed, 3_600);
    // 33.5 gallons went into the tanks where the sensor counted 35.
    ask(&mut suite, EngineCommand::CalibrateFlow(33.5)).unwrap();
    assert!((suite.engine.flow_factor - 0.957).abs() < 0.001);
    ask(&mut suite, EngineCommand::AdjustFlow(0.1)).unwrap();
    assert!((suite.engine.fuel_estimated().unwrap() - 35.0).abs() < 0.01);
    assert!((suite.engine.fuel_used_gal - 38.5).abs() < 0.01);
    let flow = suite.engine.flow_gph(&sensed.engine).unwrap();
    assert!((flow - 38.5).abs() < 0.01);
}

#[test]
fn nothing_is_known_of_the_fuel_until_the_pilot_says_what_is_in_the_tanks() {
    let mut suite = Suite::new(c172s("N12345"));
    let sensed = running(10.0);
    run(&mut suite, &sensed, 60);
    assert_eq!(suite.engine.fuel_remaining(), None);
    assert_eq!(suite.engine.endurance_h(&sensed.engine), None);
    ask(&mut suite, EngineCommand::FuelRemaining(20.0)).unwrap();
    assert_eq!(suite.engine.fuel_remaining(), Some(20.0));
}

/// An engine that has burnt ten gallons an hour for half an hour, with 25 left and 5 used.
fn half_an_hour() -> Suite {
    let mut suite = Suite::new(c172s("N12345"));
    ask(&mut suite, EngineCommand::FuelRemaining(30.0)).unwrap();
    run(&mut suite, &running(10.0), 1_800);
    suite
}

/// What is left and what was used, gallons.
fn counts(suite: &Suite) -> [Option<f64>; 2] {
    let rounded = |gal: Option<f64>| gal.map(|gal| libm::round(gal * 1_000.0) / 1_000.0);
    [suite.engine.fuel_remaining(), suite.engine.fuel_used()].map(rounded)
}

/// The engine runs, and nobody measures its flow.
fn unmeasured() -> Sensed {
    let mut sensed = running(10.0);
    sensed.engine.fuel_flow_gph = None;
    sensed
}

#[test]
fn a_flow_that_is_missing_for_a_moment_is_counted_as_it_was() {
    let mut suite = half_an_hour();
    for _ in 0..180 {
        run(&mut suite, &unmeasured(), 2);
        run(&mut suite, &running(10.0), 2);
    }
    assert_eq!(counts(&suite), [Some(23.0), Some(7.0)]);
}

#[test]
fn nobody_knows_the_fuel_after_an_engine_ran_without_its_flow_until_the_crew_sets_it() {
    let mut suite = half_an_hour();
    run(&mut suite, &unmeasured(), 3);
    assert_eq!(counts(&suite), [None; 2]);
    let sensed = running(10.0);
    run(&mut suite, &sensed, 60);
    assert_eq!(counts(&suite), [None; 2], "some of it is missing");
    assert_eq!(suite.engine.endurance_h(&sensed.engine), None);
    let calibrated = ask(&mut suite, EngineCommand::CalibrateFlow(5.0));
    assert_eq!(
        calibrated,
        Err(Refusal::NoSuchItem),
        "by what was not counted"
    );
    // It is no computer that was never set, whose first amount the host gives.
    assert!(suite.engine.fuel_set);
    let mut after = Suite::new(c172s("N12345"));
    after.engine.restore(&suite.engine.log());
    assert_eq!(counts(&after), [None; 2]);
    assert!(after.engine.fuel_set);
    ask(&mut suite, EngineCommand::FuelRemaining(20.0)).unwrap();
    assert_eq!(counts(&suite), [Some(20.0), None]);
    ask(&mut suite, EngineCommand::ResetUsed).unwrap();
    assert_eq!(counts(&suite), [Some(20.0), Some(0.0)]);
}

#[test]
fn a_silent_engine_unit_loses_the_fuel_only_while_the_engine_may_run() {
    let kept = [Some(25.0), Some(5.0)];
    let silent = Sensed::default();
    // It was running when it was last heard.
    let mut suite = half_an_hour();
    run(&mut suite, &silent, 3);
    assert_eq!(counts(&suite), [None; 2]);
    // Readings that are thrown away were too old before.
    let mut suite = half_an_hour();
    let mut old = running(10.0);
    old.ages.engine_s = 2.5;
    run(&mut suite, &old, 1);
    assert_eq!(counts(&suite), [None; 2]);
    // It stands still.
    let mut suite = half_an_hour();
    let mut stopped = unmeasured();
    stopped.engine.rpm = Some(0.0);
    run(&mut suite, &stopped, 60);
    run(&mut suite, &silent, 60);
    assert_eq!(counts(&suite), kept);
    // Power has just come on.
    let mut after = Suite::new(c172s("N12345"));
    after.engine.restore(&half_an_hour().engine.log());
    run(&mut after, &silent, 60);
    assert_eq!(counts(&after), kept);
}

#[test]
fn fuel_and_hours_go_on_after_the_power_was_off() {
    let mut before = Suite::new(c172s("N12345"));
    ask(&mut before, EngineCommand::FuelRemaining(30.0)).unwrap();
    ask(&mut before, EngineCommand::AdjustFlow(-0.05)).unwrap();
    run(&mut before, &running(10.0), 1_800);
    let kept = postcard::to_allocvec(&before.engine.log()).unwrap();

    let mut after = Suite::new(c172s("N12345"));
    after.engine.restore(&postcard::from_bytes(&kept).unwrap());
    run(&mut after, &running(10.0), 1_800);
    let engine = &after.engine;
    assert!((engine.fuel_remaining().unwrap() - 20.5).abs() < 0.01);
    assert!((engine.fuel_used_gal - 9.5).abs() < 0.01);
    assert!((engine.tach_h - 1.0).abs() < 0.001 && (engine.total_h - 1.0).abs() < 0.001);
}

#[test]
fn engine_hours_need_a_speed_and_total_hours_oil_pressure() {
    let mut suite = Suite::new(c172s("N12345"));
    let mut sensed = running(10.0);
    sensed.engine.rpm = None;
    run(&mut suite, &sensed, 360);
    assert_eq!(suite.engine.tach_h, 0.0);
    assert!((suite.engine.total_h - 0.1).abs() < 0.001);
    sensed.engine = EngineSensors {
        rpm: Some(150.0),
        oil_psi: Some(0.0),
        ..EngineSensors::default()
    };
    run(&mut suite, &sensed, 360);
    assert!((suite.engine.tach_h - 0.1).abs() < 0.001);
    assert!((suite.engine.total_h - 0.1).abs() < 0.001);
}

#[test]
fn the_installation_chooses_while_what_the_total_time_runs() {
    let runs = |total_time, rpm: f64, oil_psi: f64, airborne: bool| {
        let mut suite = Suite::new(c172s("N12345"));
        suite.aircraft.total_time = total_time;
        let sensors = EngineSensors {
            rpm: Some(rpm),
            oil_psi: Some(oil_psi),
            ..EngineSensors::default()
        };
        let aircraft = &suite.aircraft;
        suite.engine.step((&sensors, 0.0), aircraft, airborne, 1.0);
        suite.engine.total_h > 0.0
    };
    // The propeller stands, but the engine still has pressure; it turns without any; and the
    // aircraft glides without the engine.
    let while_only = |total_time| {
        [
            runs(total_time, 0.0, 5.1, false),
            runs(total_time, 700.0, 5.0, false),
            runs(total_time, 0.0, 0.0, true),
        ]
    };
    assert_eq!(while_only(TotalTime::OilPressure), [true, false, false]);
    assert_eq!(while_only(TotalTime::EngineRunning), [false, true, false]);
    assert_eq!(while_only(TotalTime::InFlight), [false, false, true]);
    assert!(!runs(TotalTime::None, 2_400.0, 60.0, true));
}

#[test]
fn the_still_air_range_is_the_true_airspeed_for_as_long_as_the_fuel_lasts() {
    let mut suite = Suite::new(c172s("N12345"));
    ask(&mut suite, EngineCommand::FuelRemaining(20.0)).unwrap();
    let engine = running(10.0).engine;
    let range = suite.engine.still_air_range_nm(&engine, 120.0).unwrap();
    assert!((range - 240.0).abs() < 0.01);
}

/// Leans the mixture from `from` to `to` gallons per hour, each cylinder's temperature
/// rising to its own peak as the fuel flow falls.
fn lean(suite: &mut Suite, (from, to): (f64, f64)) -> EngineSensors {
    let peaks = [9.6, 9.0, 8.5, 8.8];
    let mut engine = EngineSensors::default();
    let steps = steps_in(25.0);
    for step in 0..=steps {
        let flow = from + (to - from) * f64::from(step) / f64::from(steps);
        engine = EngineSensors {
            fuel_flow_gph: Some(flow),
            egt_f: peaks.map(|peak: f64| Some(1_480.0 - (flow - peak).abs() * 45.0)),
            ..EngineSensors::default()
        };
        let sensed = Sensed {
            engine,
            ..Sensed::default()
        };
        suite.step(sensed, STEP_S, &EmptyNavDb);
    }
    engine
}

#[test]
fn lean_assist_finds_the_first_and_last_peak() {
    let mut suite = Suite::new(c172s("N12345"));
    ask(&mut suite, EngineCommand::LeanAssist(true)).unwrap();
    lean(&mut suite, (13.0, 9.2));
    let assist = suite.engine.lean.as_ref().unwrap();
    assert_eq!((assist.first(), assist.last()), (Some(0), None));
    lean(&mut suite, (9.2, 7.5));
    let assist = suite.engine.lean.as_ref().unwrap();
    assert_eq!((assist.first(), assist.last()), (Some(0), Some(2)));
    let at_peak = suite.engine.flow_at_peak_gph().unwrap();
    assert!((at_peak - 9.6).abs() < 0.25, "{at_peak}");
}

#[test]
fn a_peak_needs_fifteen_degrees_of_rise_and_seven_of_fall() {
    // The temperatures of one cylinder in turn, and whether a peak is found at the last.
    let rows: [(&str, &[f64], Option<f64>); 5] = [
        ("14 up", &[1_300.0, 1_314.0, 1_300.0], None),
        ("15 up and 6 down", &[1_300.0, 1_315.0, 1_309.0], None),
        (
            "15 up and 7 down",
            &[1_300.0, 1_315.0, 1_308.0],
            Some(1_315.0),
        ),
        (
            "down first, and 15 up from there",
            &[1_310.0, 1_300.0, 1_315.0, 1_308.0],
            Some(1_315.0),
        ),
        ("only down", &[1_400.0, 1_350.0, 1_300.0], None),
    ];
    for (what, temperatures, wanted) in rows {
        let mut suite = Suite::new(c172s("N12345"));
        ask(&mut suite, EngineCommand::LeanAssist(true)).unwrap();
        for egt in temperatures {
            let mut sensed = running(10.0);
            sensed.engine.egt_f = [Some(*egt), None, None, None];
            run(&mut suite, &sensed, 1);
        }
        let assist = suite.engine.lean.as_ref().unwrap();
        assert_eq!(assist.cylinders[0].peak_f, wanted, "{what}");
        assert_eq!(assist.first().is_some(), wanted.is_some(), "{what}");
    }
}

#[test]
fn a_peak_stays_as_the_mixture_is_enriched_and_the_delta_tells_how_far_it_is() {
    let mut suite = Suite::new(c172s("N12345"));
    ask(&mut suite, EngineCommand::LeanAssist(true)).unwrap();
    lean(&mut suite, (13.0, 7.5));
    let engine = lean(&mut suite, (7.5, 9.9));
    let assist = suite.engine.lean.clone().unwrap();
    let peak = assist.cylinders[2].peak_f.unwrap();
    assert!((peak - 1_480.0).abs() < 1.0, "{peak}");
    let above = assist.above_peak_f(&engine);
    assert!((above[2].unwrap() + 63.0).abs() < 1.0, "{above:?}");
    let (nearest, far) = assist.nearest_peak(&engine).unwrap();
    assert_eq!(nearest, 0);
    assert!((far + 13.5).abs() < 1.0, "{far}");

    // Hotter than the peak that was found shows as above it; far hotter, it was false.
    let mut sensed = Sensed {
        engine,
        ..Sensed::default()
    };
    sensed.engine.egt_f[2] = Some(peak + 20.0);
    run(&mut suite, &sensed, 1);
    let assist = suite.engine.lean.as_ref().unwrap();
    let above = assist.above_peak_f(&sensed.engine);
    assert!((above[2].unwrap() - 20.0).abs() < 0.01, "{above:?}");
    sensed.engine.egt_f[2] = Some(peak + 101.0);
    run(&mut suite, &sensed, 1);
    let assist = suite.engine.lean.as_ref().unwrap();
    assert_eq!((assist.cylinders[2].peak_f, assist.last()), (None, None));
}

fn reminders(flier: &Flier) -> usize {
    let messages = flier.suite.alerts.messages.iter();
    messages.filter(|m| m.text == "Switch Fuel Tanks").count()
}

#[test]
fn the_tanks_are_to_be_changed_at_every_interval() {
    let mut flier = Flier::at(270.0, 20.0, 270.0);
    let mut alarms = flier.suite.settings.alarms;
    assert!(!told(&flier.suite, "Switch Fuel Tanks"));
    alarms.fuel_tank_min = Some(5);
    flier.send(Command::Set(Setting::Alarms(alarms)));
    flier.fly(290.0);
    assert_eq!(reminders(&flier), 0);
    assert!((flier.suite.tanks.elapsed_s - 290.0).abs() < 5.0);
    flier.fly(20.0);
    assert_eq!(reminders(&flier), 1);
    // The timer tells the time since the reminder.
    assert!(flier.suite.tanks.elapsed_s < 20.0);
    flier.fly(300.0);
    assert_eq!(reminders(&flier), 2);
}

#[test]
fn the_tanks_are_to_be_changed_after_so_much_fuel() {
    let mut flier = Flier::at(270.0, 20.0, 270.0);
    flier.fault = |sensed| {
        sensed.engine.rpm = Some(2_400.0);
        sensed.engine.fuel_flow_gph = Some(12.0);
    };
    let mut alarms = flier.suite.settings.alarms;
    alarms.fuel_tank_min = None;
    alarms.fuel_tank_gal = Some(1.0);
    flier.send(Command::Set(Setting::Alarms(alarms)));
    flier.fly(290.0);
    assert_eq!(reminders(&flier), 0);
    flier.fly(15.0);
    assert_eq!(reminders(&flier), 1);
}

#[test]
fn the_fuel_burnt_from_a_tank_is_remembered_from_trip_to_trip() {
    let alarms = AlarmSetup {
        fuel_tank_min: Some(30),
        fuel_tank_gal: Some(2.0),
        ..AlarmSetup::default()
    };
    let mut tanks = TankTimer::default();
    assert!(!tanks.step(true, (1.0, 0.0), &alarms));
    assert!(!tanks.step(true, (600.0, 1.5), &alarms));
    let kept = postcard::to_allocvec(&tanks).unwrap();
    let mut tanks: TankTimer = postcard::from_bytes(&kept).unwrap();
    assert!(!tanks.step(false, (60.0, 0.0), &alarms));
    assert!(!tanks.step(true, (1.0, 0.0), &alarms));
    assert_eq!(tanks.elapsed_s, 0.0, "a trip has its own time");
    assert!(tanks.step(true, (1.0, 0.6), &alarms));
    assert_eq!(tanks.used_gal, 0.0);
}

#[test]
fn a_value_that_turns_red_is_heard_and_a_yellow_one_is_not() {
    let mut flier = Flier::at(270.0, 20.0, 270.0);
    // The pressure of an engine that stands still is nobody's concern.
    flier.fault = |sensed| sensed.engine = running(9.0).engine;
    flier.fly(2.0);
    assert!(flier.suite.alerts.crew.is_empty());
    let alerted = |flier: &Flier, level: AlertLevel| {
        let crew = &flier.suite.alerts.crew;
        crew.iter()
            .any(|alert| alert.text == "OIL PRESS" && alert.level == level)
    };
    flier.fault = |sensed| {
        sensed.engine = running(9.0).engine;
        sensed.engine.oil_psi = Some(30.0);
    };
    flier.fly(5.0);
    assert!(alerted(&flier, AlertLevel::Caution));
    assert_eq!(heard(&flier.suite, Sound::Warning), 0);
    flier.fault = |sensed| {
        sensed.engine = running(9.0).engine;
        sensed.engine.oil_psi = Some(12.0);
    };
    flier.fly(5.0);
    assert!(alerted(&flier, AlertLevel::Warning));
    assert_eq!(heard(&flier.suite, Sound::Warning), 1);
}
