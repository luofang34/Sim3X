//! An airport, its runways and its frequencies.

use alloc::string::String;
use alloc::vec::Vec;
use core::ptr;

use avionics_base::navdata as lent;
use serde::{Deserialize, Serialize};

use super::{
    AirportCriteria, AirportMark, FrequencyUse, FuelKind, NavPoint, RunwayLights, RunwaySurface,
    Site, TimeZone, Traffic, Usage,
};
use crate::earth::LatLon;

/// What a frequency of an airport is for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AirportFrequency {
    /// The service: `Tower`, `Ground`, `ATIS` and so on, or a landing aid with its runway,
    /// `ILS 09`.
    pub service: String,
    /// The frequency, kilohertz.
    pub khz: u32,
    /// What a pilot can do on it.
    pub usable: FrequencyUse,
    /// The service works for part of the day.
    pub part_time: bool,
    /// What else is published: its call sign, its sector, its hours, remarks.
    pub notes: Vec<String>,
}

/// One end of a runway.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunwayEnd {
    /// The designator, `09L`.
    pub ident: String,
    /// The landing threshold.
    pub threshold: LatLon,
    /// True landing course, degrees.
    pub course_deg: f64,
    /// Threshold elevation above mean sea level, feet.
    pub elevation_ft: f64,
    /// Displaced threshold, feet.
    pub displaced_ft: f64,
    /// Which way the traffic pattern to it turns, where the database says.
    pub traffic: Option<Traffic>,
}

/// A runway.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Runway {
    /// Length, feet.
    pub length_ft: f64,
    /// Width, feet.
    pub width_ft: f64,
    /// What it is made of.
    pub surface: RunwaySurface,
    /// Its edge lights.
    pub lights: RunwayLights,
    /// The two ends.
    pub ends: [RunwayEnd; 2],
}

/// Everything the database has on an airport.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Airport {
    /// The airport as a point.
    pub point: NavPoint,
    /// The city it serves.
    pub city: String,
    /// Who may use it.
    pub usage: Usage,
    /// What lands there.
    pub site: Site,
    /// Whether fuel is sold there, where the database says.
    pub fuel: Option<bool>,
    /// The kinds of fuel, where the database tells them.
    pub fuels: Vec<FuelKind>,
    /// Its runways, longest first.
    pub runways: Vec<Runway>,
    /// Its frequencies, those of its landing aids last.
    pub frequencies: Vec<AirportFrequency>,
    /// The time its clocks show, where the database says.
    pub time_zone: Option<TimeZone>,
}

impl AirportFrequency {
    /// Asks the core about it. What is asked must not outlast the question.
    fn lend<R>(&self, ask: impl FnOnce(&lent::AirportFrequency<'_>) -> R) -> R {
        let notes: Vec<&str> = self.notes.iter().map(String::as_str).collect();
        ask(&self.with(&notes))
    }

    /// The same, lent, with `notes` for its own.
    fn with<'a>(&'a self, notes: &'a [&'a str]) -> lent::AirportFrequency<'a> {
        lent::AirportFrequency {
            service: &self.service,
            khz: self.khz,
            usable: self.usable,
            part_time: self.part_time,
            notes,
        }
    }

    /// Whether it is a broadcast that a machine reads out all the time.
    #[must_use]
    pub fn is_automatic(&self) -> bool {
        self.with(&[]).is_automatic()
    }

    /// Whether a tower adds to it what the crew needs to land.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        self.with(&[]).is_terminal()
    }

    /// Whether traffic without a tower talks on it.
    #[must_use]
    pub fn is_common(&self) -> bool {
        self.lend(|frequency| frequency.is_common())
    }
}

impl RunwayEnd {
    /// The same, lent.
    #[must_use]
    pub fn lent(&self) -> lent::RunwayEnd<'_> {
        lent::RunwayEnd {
            ident: &self.ident,
            threshold: self.threshold,
            course_deg: self.course_deg,
            elevation_ft: self.elevation_ft,
            displaced_ft: self.displaced_ft,
            traffic: self.traffic,
        }
    }
}

impl Runway {
    /// The same, lent with its ends.
    #[must_use]
    pub fn lent(&self) -> lent::Runway<'_> {
        lent::Runway {
            length_ft: self.length_ft,
            width_ft: self.width_ft,
            surface: self.surface,
            lights: self.lights,
            ends: self.ends.each_ref().map(RunwayEnd::lent),
        }
    }
}

impl Airport {
    /// Asks the core about it. What is asked must not outlast the question.
    pub(super) fn lend<R>(&self, ask: impl FnOnce(&lent::Airport<'_>) -> R) -> R {
        let runways: Vec<lent::Runway<'_>> = self.runways.iter().map(Runway::lent).collect();
        let notes: Vec<Vec<&str>> = self
            .frequencies
            .iter()
            .map(|frequency| frequency.notes.iter().map(String::as_str).collect())
            .collect();
        let frequencies: Vec<lent::AirportFrequency<'_>> = self
            .frequencies
            .iter()
            .zip(&notes)
            .map(|(frequency, notes)| frequency.with(notes))
            .collect();
        ask(&lent::Airport {
            point: self.point.clone(),
            city: &self.city,
            usage: self.usage,
            site: self.site,
            fuel: self.fuel,
            fuels: &self.fuels,
            runways: &runways,
            frequencies: &frequencies,
            time_zone: self.time_zone,
        })
    }

    /// The frequency of its own that the core chooses.
    fn chosen(
        &self,
        choose: impl for<'a> FnOnce(&lent::Airport<'a>) -> Option<&'a lent::AirportFrequency<'a>>,
    ) -> Option<&AirportFrequency> {
        let place = self.lend(|airport| {
            let chosen = choose(airport)?;
            let mut all = airport.frequencies.iter();
            all.position(|frequency| ptr::eq(frequency, chosen))
        });
        self.frequencies.get(place?)
    }

    /// What a pilot calls the airport on: its tower, else its common frequency, of which one
    /// that is no station's own comes last.
    #[must_use]
    pub fn called(&self) -> Option<&AirportFrequency> {
        self.chosen(|airport| airport.called())
    }

    /// The localizer that the approach called `title` to the end `runway` is flown on.
    #[must_use]
    pub fn approach_localizer(&self, title: &str, runway: &str) -> Option<&AirportFrequency> {
        self.chosen(|airport| airport.approach_localizer(title, runway))
    }

    /// Whether `criteria` admit it.
    #[must_use]
    pub fn is_wanted_by(&self, criteria: &AirportCriteria) -> bool {
        self.lend(|airport| criteria.admit(airport))
    }

    /// How a chart marks it. `instrument`: whether it has an instrument approach, none where
    /// its procedures cannot be asked for.
    #[must_use]
    pub fn mark(&self, instrument: Option<bool>) -> AirportMark {
        self.lend(|airport| AirportMark::of(airport, instrument))
    }
}
