//! What the strip beside the flight instruments shows of the engine, as whoever installs the
//! display sets it up.

use alloc::vec;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

/// A value of the engine that a gauge of its own can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EngineValue {
    /// Manifold pressure.
    ManifoldPressure,
    /// Speed.
    Rpm,
    /// Fuel flow.
    FuelFlow,
    /// Fuel pressure.
    FuelPressure,
    /// Oil pressure.
    OilPressure,
    /// Oil temperature.
    OilTemperature,
    /// The hottest cylinder head.
    HeadTemperature,
    /// The hottest exhaust.
    ExhaustTemperature,
    /// Bus voltage.
    Volts,
    /// What flows into the battery.
    Amps,
}

/// A part of the strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StripPart {
    /// A round gauge.
    Dial(EngineValue),
    /// A level scale beneath the name and the figure.
    Bar(EngineValue),
    /// The name and the figure alone.
    Text(EngineValue),
    /// One scale that both tanks point at.
    TanksTogether,
    /// A scale for each tank, side by side. It takes a wider strip.
    TanksApart,
    /// The temperatures of all the cylinders in one box: a column for each exhaust, and a bar
    /// across it for the head.
    Cylinders,
}

/// The strip: its parts from the top down.
///
/// The aircraft names no more than there is room for: seven bars beneath two dials, or as much
/// in other forms. What it does not measure keeps its place empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineStrip(pub Vec<StripPart>);

impl EngineStrip {
    /// Whether it is the wider one of the two there are.
    #[must_use]
    pub fn is_wide(&self) -> bool {
        self.0.contains(&StripPart::TanksApart)
    }
}

impl Default for EngineStrip {
    /// Every value on a gauge of its own, as the maker of the display delivers it.
    fn default() -> Self {
        use EngineValue::{
            ExhaustTemperature, FuelFlow, HeadTemperature, ManifoldPressure, OilPressure,
            OilTemperature, Rpm, Volts,
        };
        Self(vec![
            StripPart::Dial(ManifoldPressure),
            StripPart::Dial(Rpm),
            StripPart::Bar(FuelFlow),
            StripPart::Bar(OilPressure),
            StripPart::Bar(OilTemperature),
            StripPart::Bar(HeadTemperature),
            StripPart::Bar(ExhaustTemperature),
            StripPart::TanksTogether,
            StripPart::Bar(Volts),
        ])
    }
}
