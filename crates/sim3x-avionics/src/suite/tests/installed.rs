//! What whoever installs the display sets up of it, before the pilot has touched it.

use alloc::vec::Vec;

use crate::aircraft::{Aircraft, BandKind, EngineValue, StripPart, c172s, n642sp};
use crate::demo::Flier;
use crate::suite::alerts::AlertLevel;

/// The alerts of `flier` with how urgent they are.
fn alerts(flier: &Flier) -> Vec<(&str, AlertLevel)> {
    let crew = flier.suite.alerts.crew.iter();
    crew.map(|alert| (alert.text.as_str(), alert.level))
        .collect()
}

#[test]
fn the_gauges_of_n642sp_mean_what_is_fitted_to_them() {
    use BandKind::{Caution, Normal, Plain, Warning};
    let engine = n642sp().engine;
    let judged = |gauge: Option<&crate::aircraft::Gauge>, values: &[f64]| -> Vec<BandKind> {
        let gauge = gauge.unwrap();
        values.iter().map(|value| gauge.judge(*value)).collect()
    };
    let speeds = judged(
        engine.gauge(EngineValue::Rpm),
        &[900.0, 2_300.0, 2_700.0, 2_710.0, 2_900.0],
    );
    assert_eq!(speeds, [Plain, Normal, Normal, Warning, Warning]);
    let oil = judged(
        engine.gauge(EngineValue::OilTemperature),
        &[70.0, 180.0, 247.0],
    );
    assert_eq!(oil, [Plain, Normal, Warning]);
    let volts = judged(
        engine.gauge(EngineValue::Volts),
        &[19.0, 21.0, 24.1, 28.0, 28.2, 30.0, 33.0],
    );
    let expected = [Warning, Caution, Normal, Normal, Plain, Caution, Caution];
    assert_eq!(volts, expected);
    assert_eq!(engine.gauge(EngineValue::ManifoldPressure), None);
}

#[test]
fn what_the_engine_does_not_measure_is_neither_told_nor_reckoned_with() {
    let mut flier = Flier::touring_in(c172s("N12345"));
    flier.fly(1.0);
    assert!(flier.suite.engine.power.is_some());
    let mut flier = Flier::touring_in(n642sp());
    flier.fly(1.0);
    assert_eq!(flier.suite.sensed.engine.manifold_inhg, None);
    assert_eq!(flier.suite.engine.power, None);
    assert_eq!(alerts(&flier), []);
}

#[test]
fn n642sp_differs_from_its_type_in_its_setup_alone() {
    let (type_, tail) = (c172s("N642SP"), n642sp());
    let flags = |aircraft: &Aircraft| -> Vec<(char, f64)> {
        let flags = aircraft.flags.iter();
        flags.map(|flag| (flag.letter, flag.kt)).collect()
    };
    let four = [('A', 105.0), ('Y', 74.0), ('G', 68.0), ('X', 62.0)];
    assert_eq!(flags(&tail), four);
    assert!(type_.fitted.incidence_probe && !tail.fitted.incidence_probe);
    assert!(tail.strip.is_wide() && !type_.strip.is_wide());
    assert!(!tail.strip.0.contains(&StripPart::Bar(EngineValue::FuelPressure)));
    assert_eq!((type_.speeds, type_.autopilot), (tail.speeds, tail.autopilot));
    assert_eq!((type_.mass, type_.checklists), (tail.mass, tail.checklists));
}
