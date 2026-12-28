//! N642SP, a Cessna 172S: where its display is set up otherwise than the type's.
//!
//! The ends of the scales of the speed, the oil temperature and the volts, and with them the
//! limits on these scales, are set here and not taken from its papers.

use alloc::vec;

use super::c172s::gauge;
use super::{Aircraft, BandKind, EngineStrip, EngineValue, StartupExtent, StripPart, c172s};
use crate::suite::settings::{DataBarSetup, DataField, FlightField, PlaceField, PlanField};

use BandKind::{Caution, Normal, Plain, Warning};

/// One round gauge, a scale for each tank, and the temperatures of the cylinders in one box.
fn strip() -> EngineStrip {
    EngineStrip(vec![
        StripPart::Dial(EngineValue::Rpm),
        StripPart::Bar(EngineValue::FuelFlow),
        StripPart::Bar(EngineValue::OilPressure),
        StripPart::Bar(EngineValue::OilTemperature),
        StripPart::TanksApart,
        StripPart::Bar(EngineValue::Volts),
        StripPart::Bar(EngineValue::Amps),
        StripPart::Cylinders,
    ])
}

/// The seven fields of its bar, and the ground speed for a pilot who asks for all eight.
///
/// The second communication radio and the audio panel stand on the bar too and leave room for
/// the first three; the others follow as the pilot asks for more.
fn data_bar() -> DataBarSetup {
    DataBarSetup {
        fields: vec![
            DataField::Plan(PlanField::Waypoint),
            DataField::Plan(PlanField::Bearing),
            DataField::Flight(FlightField::Track),
            DataField::Plan(PlanField::Distance),
            DataField::Plan(PlanField::TimeEnroute),
            DataField::Flight(FlightField::Track),
            DataField::Place(PlaceField::SafeAltitude),
            DataField::Flight(FlightField::GroundSpeed),
        ],
        ..DataBarSetup::default()
    }
}

/// N642SP.
#[must_use]
pub fn n642sp() -> Aircraft {
    let mut aircraft = c172s("N642SP");
    let engine = &mut aircraft.engine;
    engine.manifold = None;
    // The red begins where the green ends and the scale right after it, so it is but a mark.
    let rpm = [
        (0.0, 2_100.0, Plain),
        (2_100.0, 2_700.0, Normal),
        (2_700.0, 2_750.0, Warning),
    ];
    engine.rpm = gauge(0.0, 2_750.0, &rpm);
    let oil = [
        (40.0, 100.0, Plain),
        (100.0, 245.0, Normal),
        (245.0, 250.0, Warning),
    ];
    engine.oil_temperature = gauge(40.0, 250.0, &oil);
    // Too much is what it is for the type; the green ends before it.
    let volts = [
        (10.5, 20.0, Warning),
        (20.0, 22.0, Caution),
        (22.0, 28.0, Normal),
        (28.0, 29.5, Plain),
        (29.5, 30.5, Caution),
    ];
    engine.volts = gauge(10.5, 30.5, &volts);
    engine.alerted_at_rest = vec![EngineValue::OilPressure, EngineValue::Amps];
    // It has no speed for a short field flagged.
    aircraft.flags.retain(|flag| flag.letter != 'R');
    aircraft.strip = strip();
    aircraft.startup = StartupExtent::Half;
    aircraft.data_bar = data_bar();
    aircraft.fitted.incidence_probe = false;
    aircraft.fitted.baro_reminder = true;
    aircraft
}
