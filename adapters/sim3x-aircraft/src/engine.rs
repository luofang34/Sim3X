//! The engine monitor's probes.

use avionics_simulate::Electrics;
use sim_core::AirframeArticulation;
use sim3x_avionics::sensed::EngineSensors;

const PASCALS_PER_INHG: f64 = 3_386.389;
const POUNDS_PER_GALLON: f64 = 6.0;
/// The regulated pressure of the engine-driven fuel pump, and the speed it reaches it at.
const FUEL_PUMP_PSI: f64 = 25.0;
const FUEL_PUMP_RPM: f64 = 600.0;
/// The alternator carries the bus above this speed.
const ALTERNATOR_RPM: f64 = 900.0;
const ALTERNATOR_VOLTS: f64 = 28.0;
const BATTERY_VOLTS: f64 = 25.2;
/// What the avionics draw from the battery, and the alternator gives them and the battery.
const BATTERY_AMPS: f64 = -11.0;
const CHARGING_AMPS: f64 = 7.0;
/// How far each cylinder runs from the engine's mean, front right first: the rear pair
/// sit in warmer air and the mixture is not even among them.
const CHT_SPREAD_F: [f64; 4] = [-11.0, 7.0, 9.0, -5.0];
const EGT_SPREAD_F: [f64; 4] = [-9.0, 14.0, 6.0, -11.0];
/// Full travel of the flight model's trim turns the tab nose down.
const NOSE_UP: f64 = -1.0;

/// What the probes of `airframe`'s first engine and its two front tanks read, and the meters of
/// its `electrics`. Where it tells of no bus, one is made up from the speed of the engine. Of five
/// values the simulator says whether its aircraft has them, and gives a figure all the same.
pub(crate) fn sense(airframe: &AirframeArticulation, electrics: &Electrics) -> EngineSensors {
    let [engine, ..] = airframe.gauges.engines;
    let [left, right, ..] = airframe.gauges.fuel_tanks_lbs;
    let gallons = |pounds: f64| pounds / POUNDS_PER_GALLON;
    let there = engine.sources;
    let charging = engine.rpm >= ALTERNATOR_RPM;
    // A cold cylinder is as cold as its neighbours.
    let warmth = (engine.rpm / FUEL_PUMP_RPM).clamp(0.0, 1.0);
    let each = |mean: f64, spread: [f64; 4]| spread.map(|off| Some(mean + off * warmth));
    let [_, elevator_trim, _] = airframe.cockpit.trim_norm;
    let (volts, amps) = match electrics.main_bus {
        Some(volts) => (volts.0, electrics.into_battery.map(|amps| amps.0)),
        None if charging => (ALTERNATOR_VOLTS, Some(CHARGING_AMPS)),
        None => (BATTERY_VOLTS, Some(BATTERY_AMPS)),
    };
    EngineSensors {
        rpm: there.rpm.then_some(engine.rpm),
        manifold_inhg: Some(engine.manifold_pressure_pa / PASCALS_PER_INHG),
        fuel_flow_gph: there.flow.then_some(engine.fuel_flow_gph),
        fuel_psi: Some(FUEL_PUMP_PSI * warmth),
        oil_psi: there.pressure.then_some(engine.oil_pressure_psi),
        oil_f: there.temperature.then_some(engine.oil_temp_deg_f),
        cht_f: each(engine.cht_deg_f, CHT_SPREAD_F),
        egt_f: if there.egt {
            each(engine.egt_deg_f, EGT_SPREAD_F)
        } else {
            [None; 4]
        },
        fuel_left_gal: left.map(gallons),
        fuel_right_gal: right.map(gallons),
        volts: Some(volts),
        amps,
        flaps_deg: Some(airframe.flap_deg),
        pitch_trim: Some(NOSE_UP * elevator_trim),
    }
}
