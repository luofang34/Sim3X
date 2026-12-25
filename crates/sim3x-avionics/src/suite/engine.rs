//! What the engine monitor works out: power, the fuel computer and the hours.

mod first_start;
mod lean;

pub use lean::{CylinderPeak, LeanAssist};

use first_start::FirstStart;
use serde::{Deserialize, Serialize};

use super::settings::FuelUsedReset;
use crate::aircraft::{Aircraft, EngineLimits, TotalTime};
use crate::refusal::Refusal;
use crate::sensed::ENGINE_S;
use crate::sensed::{EngineSensors, Sensed};

/// Speed above which the engine is running, revolutions per minute.
pub(super) const RUNNING_RPM: f64 = 400.0;
/// The total time of an aircraft that goes by the oil pressure runs above this, pounds per
/// square inch.
const TOTAL_TIME_PSI: f64 = 5.0;
/// Fuel flow below which it says nothing about how long the fuel lasts, gallons per hour.
const LEAST_FLOW_GPH: f64 = 0.5;
/// Corrections of the fuel flow sensor that can be true of one.
const BELIEVABLE_FACTOR: core::ops::RangeInclusive<f64> = 0.5..=2.0;

/// The counts that miss some of what was burnt, because the flow was not measured. They mean
/// nothing until the crew sets them again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LostCounts {
    /// The fuel remaining.
    pub remaining: bool,
    /// The fuel used.
    pub used: bool,
}

/// What the monitor keeps while the power is off.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EngineLog {
    /// Fuel remaining by the fuel computer, gallons, once it has been set.
    pub fuel_remaining_gal: Option<f64>,
    /// Fuel used since the last reset, gallons.
    pub fuel_used_gal: f64,
    /// The counts of fuel that were lost.
    pub lost: LostCounts,
    /// Correction of the fuel flow sensor, one when none.
    pub flow_factor: f64,
    /// Hours the engine has turned.
    pub tach_h: f64,
    /// Hours the aircraft has been in use.
    pub total_h: f64,
}

impl EngineLog {
    /// Its values are such as a monitor writes: what kept it may have damaged it.
    pub(super) fn is_sound(&self) -> bool {
        let kept = [
            self.fuel_remaining_gal.unwrap_or_default(),
            self.fuel_used_gal,
            self.flow_factor,
            self.tach_h,
            self.total_h,
        ];
        kept.iter().all(|value| value.is_finite() && *value >= 0.0)
    }
}

/// The engine monitor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineMonitor {
    /// Power as a fraction of the rated power.
    pub power: Option<f64>,
    /// The count of the fuel computer, gallons, which means nothing until it has been
    /// [set](Self::fuel_set).
    pub(super) fuel_remaining_gal: f64,
    /// The fuel computer has been told what is in the tanks.
    pub fuel_set: bool,
    /// The count since the last reset, gallons.
    pub(super) fuel_used_gal: f64,
    /// The counts of fuel that were lost.
    lost: LostCounts,
    gap: FlowGap,
    /// The engine was running when its speed was last measured.
    runs: bool,
    /// Correction of the fuel flow sensor, one when none.
    pub flow_factor: f64,
    /// Lean assist, while it is on.
    pub lean: Option<LeanAssist>,
    /// Hours the engine has turned.
    pub tach_h: f64,
    /// Hours the aircraft has been in use.
    pub total_h: f64,
    first_start: FirstStart,
}

/// The time in which the flow of a running engine is not measured.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
struct FlowGap {
    /// The flow measured last, by the sensor, gallons per hour.
    last_gph: f64,
    /// Seconds since then.
    for_s: f64,
}

impl Default for EngineMonitor {
    fn default() -> Self {
        Self {
            power: None,
            fuel_remaining_gal: 0.0,
            fuel_set: false,
            fuel_used_gal: 0.0,
            lost: LostCounts::default(),
            gap: FlowGap::default(),
            runs: false,
            flow_factor: 1.0,
            lean: None,
            tach_h: 0.0,
            total_h: 0.0,
            first_start: FirstStart::default(),
        }
    }
}

/// Something the pilot does to the engine monitor.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum EngineCommand {
    /// Sets the fuel remaining, gallons.
    FuelRemaining(f64),
    /// Sets the fuel used, gallons.
    FuelUsed(f64),
    /// Zeroes the fuel used.
    ResetUsed,
    /// The fuel really used was this, gallons: corrects the flow sensor.
    CalibrateFlow(f64),
    /// Corrects the flow sensor by this part of what it gives, zero for none.
    AdjustFlow(f64),
    /// Turns lean assist on or off.
    LeanAssist(bool),
}

/// Power from the published relation of a four-stroke engine: proportional to its speed
/// and, less a friction allowance, to the pressure it breathes.
fn power(limits: &EngineLimits, rpm: f64, manifold_inhg: f64) -> f64 {
    if rpm < RUNNING_RPM {
        return 0.0;
    }
    let breathing = ((manifold_inhg - 6.0) / (28.6 - 6.0)).max(0.0);
    (rpm / limits.rated_rpm * breathing).clamp(0.0, 1.2)
}

/// `value`, if it is a number at all.
fn number(value: f64) -> Result<f64, Refusal> {
    value
        .is_finite()
        .then_some(value)
        .ok_or(Refusal::ValueOutOfRange)
}

impl EngineMonitor {
    /// Goes on by `dt_s` with what `sensors` measured `age_s` ago. Gives the fuel that was
    /// burnt in it, gallons, as far as it is known.
    pub(super) fn step(
        &mut self,
        (sensors, age_s): (&EngineSensors, f64),
        aircraft: &Aircraft,
        airborne: bool,
        dt_s: f64,
    ) -> f64 {
        self.power = sensors
            .rpm
            .zip(sensors.manifold_inhg)
            .map(|(rpm, map)| power(&aircraft.engine, rpm, map));
        let hours = dt_s / 3_600.0;
        // Nobody stops the engine of an aircraft that is started up in the air.
        self.runs = sensors
            .rpm
            .map_or(self.runs || airborne, |rpm| rpm > RUNNING_RPM);
        let burnt = self.counted_gph(sensors, age_s, dt_s) * hours;
        self.fuel_used_gal += burnt;
        self.fuel_remaining_gal = (self.fuel_remaining_gal - burnt).max(0.0);
        if sensors.rpm.is_some_and(|rpm| rpm > 0.0) {
            self.tach_h += hours;
        }
        let in_use = match aircraft.total_time {
            TotalTime::None => false,
            TotalTime::OilPressure => sensors.oil_psi.is_some_and(|psi| psi > TOTAL_TIME_PSI),
            TotalTime::InFlight => airborne,
            TotalTime::EngineRunning => sensors.rpm.is_some_and(|rpm| rpm > RUNNING_RPM),
        };
        if in_use {
            self.total_h += hours;
        }
        if let Some(lean) = &mut self.lean {
            lean.follow(sensors);
        }
        burnt
    }

    /// The flow the fuel is counted with, gallons per hour. For a short gap it is the one
    /// measured last. A longer one leaves the counts behind what was burnt, by nobody knows
    /// how much.
    fn counted_gph(&mut self, sensors: &EngineSensors, age_s: f64, dt_s: f64) -> f64 {
        if let Some(last_gph) = sensors.fuel_flow_gph {
            self.gap = FlowGap {
                last_gph,
                for_s: 0.0,
            };
        } else if self.runs {
            self.gap.for_s = (self.gap.for_s + dt_s).max(age_s);
            if self.gap.for_s > ENGINE_S {
                self.lost.remaining |= self.fuel_set;
                self.lost.used = true;
                return 0.0;
            }
        } else {
            return 0.0;
        }
        self.gap.last_gph * self.flow_factor
    }

    /// Begins the fuel used anew with the first flight since the power came on, if `reset`
    /// says so.
    pub(super) fn begin_flight(&mut self, sensed: &Sensed, flying: bool, reset: FuelUsedReset) {
        let runs = sensed.engine.rpm.map(|rpm| rpm > RUNNING_RPM);
        let begins = self.first_start.is_now(runs, sensed.on_ground, flying);
        if begins && reset == FuelUsedReset::Auto {
            self.set_used(0.0);
        }
    }

    /// What is to be kept while the power is off.
    #[must_use]
    pub fn log(&self) -> EngineLog {
        EngineLog {
            fuel_remaining_gal: self.fuel_remaining(),
            fuel_used_gal: self.fuel_used_gal,
            lost: self.lost,
            flow_factor: self.flow_factor,
            tach_h: self.tach_h,
            total_h: self.total_h,
        }
    }

    /// Goes on from what was kept.
    pub fn restore(&mut self, log: &EngineLog) {
        self.fuel_remaining_gal = log.fuel_remaining_gal.unwrap_or(0.0);
        self.fuel_set = log.fuel_remaining_gal.is_some() || log.lost.remaining;
        self.lost = log.lost;
        self.fuel_used_gal = log.fuel_used_gal;
        self.flow_factor = log.flow_factor;
        self.tach_h = log.tach_h;
        self.total_h = log.total_h;
    }

    /// Fuel remaining by the fuel computer, gallons, once it has been set. When its count is
    /// lost it has to be set again.
    #[must_use]
    pub fn fuel_remaining(&self) -> Option<f64> {
        let known = self.fuel_set && !self.lost.remaining;
        known.then_some(self.fuel_remaining_gal)
    }

    /// Fuel used since the last reset, gallons, unless its count is lost.
    #[must_use]
    pub fn fuel_used(&self) -> Option<f64> {
        (!self.lost.used).then_some(self.fuel_used_gal)
    }

    /// Fuel flow after the pilot's calibration, gallons per hour.
    #[must_use]
    pub fn flow_gph(&self, sensors: &EngineSensors) -> Option<f64> {
        sensors.fuel_flow_gph.map(|flow| flow * self.flow_factor)
    }

    /// Fuel flow as the first cylinder peaked, gallons per hour.
    #[must_use]
    pub fn flow_at_peak_gph(&self) -> Option<f64> {
        let flow = self.lean.as_ref()?.flow_at_peak_gph()?;
        Some(flow * self.flow_factor)
    }

    /// Fuel used by the flow sensor without its correction, gallons, unless its count is lost.
    #[must_use]
    pub fn fuel_estimated(&self) -> Option<f64> {
        Some(self.fuel_used()? / self.flow_factor)
    }

    /// Time the fuel lasts at the present flow, hours.
    #[must_use]
    pub fn endurance_h(&self, sensors: &EngineSensors) -> Option<f64> {
        let flow = self
            .flow_gph(sensors)
            .filter(|flow| *flow > LEAST_FLOW_GPH)?;
        Some(self.fuel_remaining()? / flow)
    }

    /// Distance the fuel lasts for in still air at `tas_kt`, nautical miles.
    #[must_use]
    pub fn still_air_range_nm(&self, sensors: &EngineSensors, tas_kt: f64) -> Option<f64> {
        Some(self.endurance_h(sensors)? * tas_kt)
    }

    fn set_fuel(&mut self, gal: f64) {
        self.fuel_remaining_gal = gal;
        self.fuel_set = true;
        self.lost.remaining = false;
    }

    fn set_used(&mut self, gal: f64) {
        self.fuel_used_gal = gal;
        self.lost.used = false;
    }

    /// Corrects the flow sensor, and the fuel used as if it had been so from the start.
    fn correct_flow(&mut self, factor: f64) -> Result<(), Refusal> {
        if !BELIEVABLE_FACTOR.contains(&factor) {
            return Err(Refusal::ValueOutOfRange);
        }
        self.fuel_used_gal *= factor / self.flow_factor;
        self.flow_factor = factor;
        Ok(())
    }

    pub(super) fn command(
        &mut self,
        command: EngineCommand,
        aircraft: &Aircraft,
    ) -> Result<(), Refusal> {
        match command {
            EngineCommand::FuelRemaining(gal) => {
                self.set_fuel(number(gal)?.clamp(0.0, aircraft.fuel_capacity_gal));
            }
            EngineCommand::FuelUsed(gal) => self.set_used(number(gal)?.max(0.0)),
            EngineCommand::ResetUsed => self.set_used(0.0),
            EngineCommand::CalibrateFlow(actual) => {
                let estimated = self.fuel_estimated().ok_or(Refusal::NoSuchItem)?;
                return self.correct_flow(number(actual)? / estimated);
            }
            EngineCommand::AdjustFlow(part) => return self.correct_flow(1.0 + number(part)?),
            EngineCommand::LeanAssist(on) => {
                let probes = aircraft.engine.probes.exhausts();
                if on && probes == 0 {
                    return Err(Refusal::NotInstalled);
                }
                self.lean = on.then(|| LeanAssist::of(probes));
            }
        }
        Ok(())
    }
}
