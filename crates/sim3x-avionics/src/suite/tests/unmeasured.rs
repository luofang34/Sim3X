//! What nothing measures has no value: no figure stands in for it.

use crate::command::{Command, Select};
use crate::demo::{Flier, STEP_S};
use crate::sensed::{Sensed, Standby};
use crate::suite::afcs::{AfcsKey, Lateral, Vertical};

fn no_temperature(sensed: &mut Sensed) {
    sensed.air.as_mut().unwrap().oat_c = None;
}

/// The air data unit has failed, and the standby has no probe for the temperature.
fn on_standby(sensed: &mut Sensed) {
    no_temperature(sensed);
    sensed.standby = Some(Standby {
        air: sensed.air.take(),
        ..Standby::default()
    });
}

#[test]
fn without_a_temperature_there_is_no_true_airspeed_and_no_wind() {
    for fault in [no_temperature, on_standby] {
        let mut flier = Flier::at(270.0, 20.0, 90.0);
        flier.wind = [10.0, -15.0];
        flier.fly(20.0);
        let flight = flier.suite.flight;
        assert!(flight.tas_kt.is_some() && flight.wind.is_some());
        flier.fault = fault;
        flier.fly(0.1);
        let flight = flier.suite.flight;
        assert!(flier.suite.sensed.air.is_some());
        assert_eq!((flight.tas_kt, flight.wind), (None, None));
        flier.fault = |_| {};
        flier.fly(0.1);
        assert!(flier.suite.flight.tas_kt.is_some());
    }
}

#[test]
fn the_autopilot_flies_on_without_a_temperature() {
    for fault in [no_temperature, on_standby] {
        let mut flier = Flier::at(270.0, 40.0, 90.0);
        for key in [AfcsKey::Autopilot, AfcsKey::Heading, AfcsKey::Altitude] {
            flier.send(Command::Afcs(key));
        }
        flier.fault = fault;
        let (heading, height_ft) = (flier.heading() + 60.0, flier.altitude_ft);
        flier.send(Command::Select(Select::Heading(heading)));
        flier.fly(60.0);
        let afcs = &flier.suite.afcs;
        assert!(afcs.is_engaged());
        assert_eq!(afcs.lateral(), Some(Lateral::Heading));
        assert_eq!(afcs.vertical(), Some(Vertical::Altitude));
        assert!(
            (flier.heading() - heading).abs() < 2.0,
            "{}",
            flier.heading()
        );
        let off_ft = flier.altitude_ft - height_ft;
        assert!(off_ft.abs() < 60.0, "{off_ft}");
    }
}

#[test]
fn the_wind_is_known_from_twenty_knots_through_the_air() {
    for (tas_kt, known) in [(19.0, false), (21.5, true)] {
        let mut flier = Flier::at(270.0, 20.0, 90.0);
        flier.tas_kt = tas_kt;
        flier.fly(STEP_S);
        let flight = flier.suite.flight;
        assert_eq!(flight.wind.is_some(), known, "{:?}", flight.tas_kt);
    }
}
