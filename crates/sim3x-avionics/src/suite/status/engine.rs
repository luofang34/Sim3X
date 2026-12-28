//! The crew alerts of the engine's gauges.

use alloc::vec::Vec;

use crate::aircraft::{BandKind, EngineLimits, EngineValue, ExhaustProbes, Gauge};
use crate::sensed::EngineSensors;
use crate::suite::alerts::AlertLevel;
use crate::suite::engine::RUNNING_RPM;

/// The names of the alerts of a gauge below and above its limits.
type Names = [&'static str; 2];

/// A gauge's alert, if one of `readings` is in a yellow or a red range.
fn judge(
    gauge: &Gauge,
    names: Names,
    readings: impl IntoIterator<Item = Option<f64>>,
) -> Option<(&'static str, AlertLevel)> {
    let [low, high] = names;
    let normal = gauge
        .bands
        .iter()
        .find(|band| band.kind == BandKind::Normal);
    let judged = readings.into_iter().flatten().filter_map(|value| {
        let level = match gauge.judge(value) {
            BandKind::Warning => AlertLevel::Warning,
            BandKind::Caution => AlertLevel::Caution,
            BandKind::Normal | BandKind::Plain => return None,
        };
        let below = normal.is_some_and(|band| value < band.from);
        Some((if below { low } else { high }, level))
    });
    judged.max_by_key(|(_, level)| *level)
}

/// None of the engine's sensors is heard: what gathers their readings has failed.
pub(super) fn is_silent(engine: &EngineSensors) -> bool {
    let airframe = EngineSensors {
        flaps_deg: engine.flaps_deg,
        pitch_trim: engine.pitch_trim,
        ..EngineSensors::default()
    };
    *engine == airframe
}

/// The alerts of the gauges out of their limits. What an engine at rest does not give is no
/// cause for alarm, but for the values the aircraft is set up to alert to even then: oil and
/// fuel pressure, and the alternator's volts and amperes.
pub(super) fn causes(
    engine: &EngineSensors,
    limits: &EngineLimits,
) -> Vec<(&'static str, AlertLevel)> {
    let running = engine.rpm.is_some_and(|rpm| rpm > RUNNING_RPM);
    let run = |value, reading: Option<f64>| {
        [reading.filter(|_| running || limits.alerted_at_rest.contains(&value))]
    };
    let one = |name| [name, name];
    let exhaust = match limits.probes.exhaust() {
        ExhaustProbes::Cylinders(_) => ["LOW EGT", "HIGH EGT"],
        ExhaustProbes::TurbineInlet => ["LOW TIT", "HIGH TIT"],
    };
    let gauges = [
        judge(
            &limits.oil_pressure,
            one("OIL PRESS"),
            run(EngineValue::OilPressure, engine.oil_psi),
        ),
        judge(&limits.oil_temperature, one("OIL TEMP"), [engine.oil_f]),
        judge(
            &limits.fuel_pressure,
            one("FUEL PRESS"),
            run(EngineValue::FuelPressure, engine.fuel_psi),
        ),
        judge(&limits.rpm, ["LOW RPM", "HIGH RPM"], [engine.rpm]),
        limits.manifold.as_ref().and_then(|gauge| {
            judge(
                gauge,
                ["LOW MAN PRESS", "HIGH MAN PRESS"],
                run(EngineValue::ManifoldPressure, engine.manifold_inhg),
            )
        }),
        judge(&limits.cht, ["LOW CHT", "HIGH CHT"], engine.cht_f),
        judge(&limits.egt, exhaust, engine.egt_f),
        judge(
            &limits.fuel_flow,
            one("FUEL FLOW"),
            run(EngineValue::FuelFlow, engine.fuel_flow_gph),
        ),
        judge(
            &limits.volts,
            ["LOW VOLTS", "HIGH VOLTS"],
            run(EngineValue::Volts, engine.volts),
        ),
        judge(
            &limits.amps,
            one("AMPS"),
            run(EngineValue::Amps, engine.amps),
        ),
        judge(&limits.fuel, one("L FUEL LOW"), [engine.fuel_left_gal]),
        judge(&limits.fuel, one("R FUEL LOW"), [engine.fuel_right_gal]),
    ];
    gauges.into_iter().flatten().collect()
}
