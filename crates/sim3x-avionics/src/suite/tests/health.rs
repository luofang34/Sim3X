//! The health of the sensors and the crew alerts of the engine.

use super::*;
use crate::sensed::EngineSensors;
use crate::suite::status::{AhrsInput, Reversion};

fn alerts(suite: &Suite) -> Vec<(&str, AlertLevel)> {
    let crew = suite.alerts.crew.iter();
    crew.map(|alert| (alert.text.as_str(), alert.level))
        .collect()
}

fn standby(sensed: &mut Sensed) {
    sensed.standby = Some(Standby {
        air: sensed.air,
        attitude: sensed.attitude,
        baro_inhg: None,
        bugs: None,
    });
}

#[test]
fn attitude_needs_satellites_or_air_data_with_a_magnetometer() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let lacking = |flier: &mut Flier, fault: fn(&mut Sensed)| {
        flier.fault = fault;
        flier.fly(0.1);
        let given = flier.suite.sensed.attitude.is_some();
        (given, flier.suite.status.lacking.clone())
    };
    let gone = lacking(&mut flier, |s| s.gps = None);
    assert_eq!(gone, (true, vec![AhrsInput::Gps]));
    let gone = lacking(&mut flier, |s| s.air = None);
    assert_eq!(gone, (true, vec![AhrsInput::AirData]));
    let gone = lacking(&mut flier, |s| {
        s.attitude.as_mut().unwrap().heading_deg = None;
    });
    assert_eq!(gone, (true, vec![AhrsInput::Magnetometer]));
    assert!(told(&flier.suite, "AHRS not receiving magnetometer data"));
    let gone = lacking(&mut flier, |s| {
        s.gps = None;
        s.air = None;
    });
    assert_eq!(gone, (false, vec![AhrsInput::Gps, AhrsInput::AirData]));
    assert!(told(&flier.suite, "AHRS not receiving GPS data"));
    assert!(told(&flier.suite, "AHRS not receiving air data"));
    let gone = lacking(&mut flier, |s| {
        s.gps = None;
        s.attitude.as_mut().unwrap().heading_deg = None;
    });
    assert_eq!(gone, (false, vec![AhrsInput::Gps, AhrsInput::Magnetometer]));
    assert_eq!(lacking(&mut flier, |_| {}), (true, Vec::new()));
    assert!(!told(&flier.suite, "AHRS not receiving"));
}

#[test]
fn a_reverted_sensor_is_told_as_failed_and_as_reverted() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.fault = |sensed| {
        standby(sensed);
        sensed.attitude = None;
        sensed.air = None;
    };
    flier.fly(0.1);
    let texts: Vec<_> = alerts(&flier.suite).iter().map(|(text, _)| *text).collect();
    for text in ["AHRS FAIL", "AHRS REVERT", "ADC FAIL", "ADC REVERT"] {
        assert!(texts.contains(&text), "{text} in {texts:?}");
    }
    assert!(flier.suite.sensed.air.is_some());
}

#[test]
fn a_silent_engine_interface_and_lost_probes_are_told() {
    use AlertLevel::{Caution, Warning};
    let mut flier = Flier::touring();
    let told = |flier: &mut Flier, fault: fn(&mut Sensed)| {
        flier.fault = fault;
        flier.fly(0.1);
        alerts(&flier.suite)
            .into_iter()
            .map(|(text, level)| (text.to_owned(), level))
            .collect::<Vec<_>>()
    };
    assert_eq!(told(&mut flier, |_| {}), []);
    // The gauge of a tank whose sensor is lost is crossed out, and the crew is told (190-02472-00,
    // the figure of "System Failure Annunciations").
    let tanks = ["FUEL QTY L", "FUEL QTY R"].map(|text| (text.to_owned(), Warning));
    let [left, right] = tanks.clone();
    assert_eq!(told(&mut flier, |s| s.engine.fuel_left_gal = None), [left]);
    assert_eq!(
        told(&mut flier, |s| s.engine.fuel_right_gal = None),
        [right]
    );
    assert_eq!(told(&mut flier, |_| {}), []);
    // One sensor that still answers comes through the interface.
    let alone = told(&mut flier, |s| {
        s.engine = EngineSensors {
            volts: Some(28.0),
            ..EngineSensors::default()
        };
    });
    assert_eq!(alone, tanks);
    let silent = told(&mut flier, |s| s.engine = EngineSensors::default());
    let [left, right] = tanks;
    assert_eq!(silent, [left, right, ("EIS FAIL".to_owned(), Caution)]);
    let probe = told(&mut flier, |s| s.air.as_mut().unwrap().aoa = None);
    assert_eq!(probe, [("AOA FAIL".to_owned(), Caution)]);
    // The standby gives air data in the place of the primary, but it has no probe.
    let reverted = told(&mut flier, |s| {
        standby(s);
        s.standby.as_mut().unwrap().air.as_mut().unwrap().aoa = None;
        s.air = None;
    });
    let mut texts: Vec<_> = reverted.iter().map(|(text, _)| text.as_str()).collect();
    texts.sort_unstable();
    assert_eq!(texts, ["ADC FAIL", "ADC REVERT", "AOA FAIL"]);
    assert_eq!(told(&mut flier, |_| {}), []);
}

#[test]
fn an_incidence_probe_that_was_never_heard_has_failed_where_one_is_fitted() {
    let sensed = Sensed {
        air: Some(AirData::default()),
        attitude: Some(Attitude::default()),
        gps: Some(GpsFix::default()),
        ..Sensed::default()
    };
    let silent = ("EIS FAIL", AlertLevel::Caution);
    let failed = ("AOA FAIL", AlertLevel::Caution);
    for (fitted, told) in [(true, vec![silent, failed]), (false, vec![silent])] {
        let mut aircraft = c172s("N12345");
        aircraft.fitted.incidence_probe = fitted;
        let mut suite = Suite::new(aircraft);
        suite.step(sensed.clone(), STEP_S, &EmptyNavDb);
        assert_eq!(alerts(&suite), told);
    }
}

#[test]
fn what_only_one_side_gives_is_not_compared() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    assert!(flier.suite.status.uncompared.is_empty());
    flier.fault = standby;
    flier.fly(0.1);
    assert!(flier.suite.status.uncompared.is_empty());
    flier.fault = |sensed| {
        standby(sensed);
        sensed.air = None;
    };
    flier.fly(0.1);
    assert_eq!(flier.suite.status.uncompared, ["IAS", "ALT"]);
    // The standby itself has failed.
    flier.fault = |_| {};
    flier.fly(0.1);
    let all = ["ATT", "HDG", "IAS", "ALT"];
    assert_eq!(flier.suite.status.uncompared, all);
    assert!(flier.suite.status.miscompares.is_empty());
}

/// A simulator's aircraft may have no second airspeed indicator, and tell of it as zero.
fn standby_without_airspeed(sensed: &mut Sensed) {
    standby(sensed);
    let air = sensed.standby.as_mut().unwrap().air.as_mut();
    air.unwrap().ias_kt = 0.0;
}

#[test]
fn a_standby_that_never_read_an_airspeed_contradicts_none_and_stands_in_for_none() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.fault = standby_without_airspeed;
    flier.fly(0.1);
    assert!(flier.suite.status.miscompares.is_empty());
    assert_eq!(flier.suite.status.uncompared, ["IAS"], "not the altitude");
    flier.fault = |sensed| {
        standby_without_airspeed(sensed);
        sensed.air = None;
    };
    flier.fly(0.1);
    assert_eq!(flier.suite.sensed.air, None);
    assert_eq!(flier.suite.status.air, Reversion::Failed);
    // At rest there is nothing to miss.
    flier.fault = |sensed| {
        sensed.air.as_mut().unwrap().ias_kt = 0.0;
        standby(sensed);
    };
    flier.fly(0.1);
    assert!(flier.suite.status.uncompared.is_empty());
}

#[test]
fn an_airspeed_that_was_read_once_is_compared_with_a_blocked_tube_too() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    flier.fault = standby;
    flier.fly(0.1);
    assert!(flier.suite.status.miscompares.is_empty());
    let blocked: [fn(&mut Sensed); 2] = [
        standby_without_airspeed,
        // The tube holds what it had.
        |sensed: &mut Sensed| {
            standby(sensed);
            sensed.air.as_mut().unwrap().ias_kt = 35.7;
        },
    ];
    for fault in blocked {
        flier.fault = fault;
        flier.fly(0.1);
        assert_eq!(flier.suite.status.miscompares, ["IAS"]);
    }
}

#[test]
fn an_aligning_reference_has_not_failed() {
    let mut flier = Flier::touring();
    flier.fault = |sensed| sensed.aligning = Some(0.4);
    flier.fly(0.1);
    // The attitude indicator itself says that it is aligning.
    assert!(alerts(&flier.suite).is_empty());
    assert!(flier.suite.sensed.attitude.is_some());
    flier.fault = |sensed| {
        sensed.aligning = Some(0.4);
        sensed.attitude = None;
    };
    flier.fly(0.1);
    assert!(alerts(&flier.suite).is_empty());
    flier.fault = |_| {};
    flier.fly(0.1);
    assert!(alerts(&flier.suite).is_empty());
}

/// The alerts of an engine that gives `change`d values in cruise.
fn cruising(change: fn(&mut EngineSensors)) -> Vec<(&'static str, AlertLevel)> {
    let mut engine = EngineSensors {
        rpm: Some(2_400.0),
        manifold_inhg: Some(23.0),
        fuel_flow_gph: Some(9.0),
        fuel_psi: Some(22.0),
        oil_psi: Some(70.0),
        oil_f: Some(190.0),
        cht_f: [Some(380.0); 4],
        egt_f: [Some(1_350.0); 4],
        fuel_left_gal: Some(20.0),
        fuel_right_gal: Some(20.0),
        volts: Some(28.0),
        amps: Some(10.0),
        ..EngineSensors::default()
    };
    change(&mut engine);
    let limits = c172s("N12345").engine;
    crate::suite::status::Status::default()
        .causes(
            &Sensed {
                engine,
                ..Sensed::default()
            },
            &limits,
            true,
        )
        .into_iter()
        .filter(|(text, _)| !text.contains("AHRS") && !text.contains("ADC"))
        .collect()
}

#[test]
fn every_engine_value_out_of_its_limits_has_an_alert() {
    use AlertLevel::{Caution, Warning};
    assert_eq!(cruising(|_| {}), []);
    assert_eq!(
        cruising(|e| e.oil_psi = Some(30.0)),
        [("OIL PRESS", Caution)]
    );
    assert_eq!(
        cruising(|e| e.oil_psi = Some(10.0)),
        [("OIL PRESS", Warning)]
    );
    assert_eq!(cruising(|e| e.oil_f = Some(250.0)), [("OIL TEMP", Warning)]);
    assert_eq!(cruising(|e| e.rpm = Some(2_800.0)), [("HIGH RPM", Warning)]);
    assert_eq!(
        cruising(|e| e.cht_f[2] = Some(450.0)),
        [("HIGH CHT", Caution)]
    );
    assert_eq!(
        cruising(|e| e.cht_f[1] = Some(500.0)),
        [("HIGH CHT", Warning)]
    );
    assert_eq!(
        cruising(|e| e.fuel_psi = Some(8.0)),
        [("FUEL PRESS", Warning)]
    );
    assert_eq!(cruising(|e| e.volts = Some(26.0)), [("LOW VOLTS", Caution)]);
    assert_eq!(cruising(|e| e.volts = Some(23.0)), [("LOW VOLTS", Warning)]);
    assert_eq!(
        cruising(|e| e.volts = Some(33.0)),
        [("HIGH VOLTS", Warning)]
    );
    assert_eq!(cruising(|e| e.amps = Some(-20.0)), [("AMPS", Caution)]);
    let low = cruising(|e| e.fuel_left_gal = Some(3.0));
    assert_eq!(low, [("L FUEL LOW", Caution)]);
    let empty = cruising(|e| e.fuel_right_gal = Some(0.5));
    assert_eq!(empty, [("R FUEL LOW", Warning)]);
}

#[test]
fn an_engine_at_rest_alarms_about_no_pressure() {
    let resting = cruising(|e| {
        e.rpm = Some(0.0);
        e.oil_psi = Some(0.0);
        e.fuel_psi = Some(0.0);
        e.volts = Some(24.0);
        e.amps = Some(-8.0);
    });
    assert_eq!(resting, []);
}

#[test]
fn a_caution_that_becomes_a_warning_is_acknowledged_again() {
    let mut flier = Flier::touring();
    flier.fault = |s| s.engine.oil_psi = Some(30.0);
    flier.fly(0.2);
    flier.send(Command::Alert(AlertCommand::Acknowledge));
    let oil = |flier: &Flier| {
        let mut crew = flier.suite.alerts.crew.iter();
        crew.find(|a| a.text == "OIL PRESS").cloned()
    };
    assert!(oil(&flier).unwrap().acknowledged);
    flier.fault = |s| s.engine.oil_psi = Some(10.0);
    flier.fly(0.2);
    let alert = oil(&flier).unwrap();
    assert_eq!(alert.level, AlertLevel::Warning);
    assert!(!alert.acknowledged);
    // Going back to a caution is nothing new.
    flier.send(Command::Alert(AlertCommand::Acknowledge));
    flier.fault = |s| s.engine.oil_psi = Some(30.0);
    flier.fly(0.2);
    let alert = oil(&flier).unwrap();
    assert_eq!(
        (alert.level, alert.acknowledged),
        (AlertLevel::Caution, true)
    );
    flier.fault = |s| s.engine.oil_psi = Some(70.0);
    flier.fly(0.2);
    assert!(oil(&flier).is_none());
}
