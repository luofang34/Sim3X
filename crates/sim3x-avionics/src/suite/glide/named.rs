//! An airport the crew names instead of the best one.

use crate::navdata::NavPoint;

use super::{Glide, Known, LandingRunway, Performance, Reach, Start};

impl Glide {
    /// The runway to land on at `airport`, if a glide from `start` gets there at the `measured`
    /// ratio and at the configured one: an airport within reach of the better one alone would
    /// be lost again as soon as it is flown to.
    pub(in crate::suite) fn runway_at(
        airport: &NavPoint,
        start: Start,
        known: Known<'_>,
        measured: f64,
    ) -> Option<LandingRunway> {
        let glides = Performance {
            ratio: measured.min(known.glides.ratio),
            ..known.glides
        };
        let reach = Reach::of(start, Known { glides, ..known });
        let (_, _, runway) = reach.landing(airport.clone())?;
        Some(runway)
    }
}
