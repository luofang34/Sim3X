//! Engines whose temperatures are measured in fewer places, or before a turbine.

use alloc::string::String;
use alloc::vec::Vec;

use crate::aircraft::{EngineProbes, ExhaustProbes};
use crate::command::Command;
use crate::demo::Flier;
use crate::refusal::Refusal;
use crate::sensed::failures::{AirDataFailure, Failure};
use crate::sensed::{AirData, Sensed};
use crate::suite::alerts::AlertLevel;
use crate::suite::engine::EngineCommand;

use super::{told, under_way};

fn measured(heads: u8, exhaust: ExhaustProbes) -> Flier {
    let probes = EngineProbes::new(heads, exhaust).unwrap();
    under_way(|aircraft| aircraft.engine.probes = probes)
}

/// The temperatures in the log.
fn logged(flier: &Flier) -> Vec<String> {
    let cells = flier.suite.log_row().cells.into_iter();
    let names = cells.map(|cell| cell.name);
    let temperatures = names.filter(|name| ["CHT", "EGT", "TIT"].iter().any(|t| name.contains(t)));
    temperatures.collect()
}

/// How many probes of the temperatures can fail.
fn can_fail(flier: &Flier) -> usize {
    let probes = Failure::all().iter().filter(|listed| {
        let of_these = ["probe-cht", "probe-egt"]
            .iter()
            .any(|n| listed.name.starts_with(n));
        of_these && listed.failure.is_aboard(&flier.suite.aircraft)
    });
    probes.count()
}

fn exhaust(sensed: &mut Sensed, egt_f: [f64; 4]) {
    sensed.engine.egt_f = egt_f.map(Some);
}

#[test]
fn only_what_is_measured_is_told_of() {
    let mut flier = measured(3, ExhaustProbes::Cylinders(2));
    assert_eq!(logged(&flier), ["CHT1", "CHT2", "CHT3", "EGT1", "EGT2"]);
    assert_eq!(can_fail(&flier), 5);
    flier.fault = |sensed| exhaust(sensed, [1_400.0, 1_400.0, 1_700.0, 1_700.0]);
    flier.fly(0.1);
    let engine = &flier.suite.sensed.engine;
    assert_eq!(engine.egt_f, [Some(1_400.0), Some(1_400.0), None, None]);
    assert!(engine.cht_f[2].is_some() && engine.cht_f[3].is_none());
}

#[test]
fn a_turbine_has_one_temperature_before_it() {
    let mut flier = measured(4, ExhaustProbes::TurbineInlet);
    assert_eq!(logged(&flier), ["CHT1", "CHT2", "CHT3", "CHT4", "TIT"]);
    assert_eq!(can_fail(&flier), 5);
    let gauge = &mut flier.suite.aircraft.engine.egt;
    gauge.bands[0].to = 1_500.0;
    let mut hot = gauge.bands[0];
    (hot.from, hot.to) = (1_500.0, 1_600.0);
    hot.kind = crate::aircraft::BandKind::Warning;
    gauge.bands.push(hot);
    flier.fault = |sensed| exhaust(sensed, [1_550.0; 4]);
    flier.fly(3.0);
    assert_eq!(told(&flier, "TIT").len(), 1);
    assert_eq!(told(&flier, "EGT"), []);
}

#[test]
fn the_last_to_peak_is_the_last_that_is_measured() {
    let mut flier = measured(2, ExhaustProbes::Cylinders(2));
    let lean = Command::Engine(EngineCommand::LeanAssist(true));
    flier.send(lean.clone());
    flier.fly(0.2);
    flier.fault = |sensed| exhaust(sensed, [1_440.0, 1_470.0, 1_470.0, 1_470.0]);
    flier.fly(0.2);
    flier.fault = |sensed| exhaust(sensed, [1_440.0, 1_450.0, 1_450.0, 1_450.0]);
    flier.fly(0.2);
    let found = |flier: &Flier| {
        let lean = flier.suite.engine.lean.as_ref().unwrap();
        (lean.first(), lean.last())
    };
    assert_eq!(found(&flier), (Some(1), None));
    flier.fault = |sensed| exhaust(sensed, [1_420.0, 1_430.0, 1_430.0, 1_430.0]);
    flier.fly(0.2);
    assert_eq!(found(&flier), (Some(1), Some(0)));
    let mut without = measured(4, ExhaustProbes::Cylinders(0));
    assert_eq!(without.ask(lean), Err(Refusal::NotInstalled));
}

/// A simulator may tell of one all the same.
#[test]
fn an_angle_of_attack_is_known_only_to_a_probe() {
    for fitted in [true, false] {
        let mut flier = under_way(|aircraft| aircraft.fitted.incidence_probe = fitted);
        let sensed = &flier.suite.sensed;
        let of = |air: Option<AirData>| air.and_then(|air| air.aoa).is_some();
        let standby = sensed.standby.and_then(|standby| standby.air);
        assert_eq!([of(sensed.air), of(standby)], [fitted; 2]);
        let cells = flier.suite.log_row().cells;
        let logged = cells
            .iter()
            .any(|cell| cell.name.contains("Angle of attack"));
        assert_eq!(logged, fitted);
        let failure = Failure::AirData(AirDataFailure::AngleOfAttack);
        assert_eq!(failure.is_aboard(&flier.suite.aircraft), fitted);
        assert_eq!(told(&flier, "AOA"), []);
        flier.failures.fail(failure);
        flier.fly(0.1);
        let failed = [("AOA FAIL".into(), AlertLevel::Caution)];
        assert_eq!(told(&flier, "AOA"), &failed[..usize::from(fitted)]);
    }
}
