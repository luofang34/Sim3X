//! The other records of a navigation database that have text or lists.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use avionics_base::navdata as lent;
use serde::{Deserialize, Serialize};

use super::{
    Airport, AirportService, AirspaceClass, AirwayLevel, ApproachGuidance, Holds, NavPoint,
    ProcedureKind, ProcedureLeg, StationClass, SurfaceKind, TerminalChartKind,
};
use crate::earth::LatLon;

/// An airspace near the aircraft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Airspace {
    /// Its name.
    pub name: String,
    /// Its class.
    pub class: AirspaceClass,
    /// Floor above mean sea level, feet.
    pub floor_ft: f64,
    /// Ceiling above mean sea level, feet.
    pub ceiling_ft: f64,
    /// Its outline.
    pub outline: Vec<LatLon>,
    /// Who controls it, where the database says.
    pub agency: Option<String>,
}

impl Airspace {
    /// Its sides, each with its two ends.
    pub(crate) fn sides(&self) -> impl Iterator<Item = (LatLon, LatLon)> + '_ {
        sides(&self.outline)
    }

    /// Whether `at` is within its outline.
    #[must_use]
    pub fn is_over(&self, at: LatLon) -> bool {
        surrounds(&self.outline, at)
    }
}

fn sides(outline: &[LatLon]) -> impl Iterator<Item = (LatLon, LatLon)> + '_ {
    let ends = outline.iter().copied();
    ends.clone().zip(ends.cycle().skip(1))
}

/// Whether `at` is within the closed `outline`, by the crossings of a line going east.
#[must_use]
pub fn surrounds(outline: &[LatLon], at: LatLon) -> bool {
    sides(outline).fold(false, |inside, (a, b)| {
        let spans = (a.lat_deg > at.lat_deg) != (b.lat_deg > at.lat_deg);
        let crosses = spans && {
            let share = (at.lat_deg - a.lat_deg) / (b.lat_deg - a.lat_deg);
            at.lon_deg < a.lon_deg + share * (b.lon_deg - a.lon_deg)
        };
        inside != crosses
    })
}

/// A leg of an airway.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AirwayLeg {
    /// The airway, `V16`.
    pub route: String,
    /// The part of the sky it is in.
    pub level: AirwayLevel,
    /// Its two ends.
    pub ends: [NavPoint; 2],
    /// The lowest altitude to fly it at, feet above mean sea level, where one is published.
    pub minimum_ft: Option<f64>,
}

/// An airport's entry in a directory.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectoryEntry {
    /// The airport's name.
    pub name: String,
    /// The services known to be there. One that is not among them may be there too.
    pub services: Vec<AirportService>,
    /// What is said of it, each under its heading. A text may have several lines.
    pub facts: Vec<(String, String)>,
}

/// Which database is loaded and when it is current.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Edition {
    /// What is in it.
    pub holds: Holds,
    /// What the database covers.
    pub coverage: String,
    /// Its cycle, `2611`.
    pub cycle: String,
    /// First day it is effective, `29-OCT-2026`.
    pub effective: String,
    /// The moment it becomes so, seconds since 1970.
    pub effective_utc_s: Option<i64>,
    /// Day it expires.
    pub expires: String,
    /// The moment it does, seconds since 1970.
    pub expires_utc_s: Option<i64>,
}

impl Edition {
    /// The same edition, of a database that holds `holds`.
    #[must_use]
    pub fn holding(self, holds: Holds) -> Self {
        Self { holds, ..self }
    }

    /// Whether nobody can tell how long it is good, though it does not stay good for ever as
    /// the heights of the ground do.
    #[must_use]
    pub fn is_undated(&self) -> bool {
        self.expires_utc_s.is_none() && self.holds != Holds::Terrain
    }

    /// Whether it is out of date at `utc_s`.
    #[must_use]
    pub fn expired(&self, utc_s: f64) -> bool {
        self.expires_utc_s
            .is_some_and(|expires| utc_s >= expires as f64)
    }
}

/// A procedure in the database.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcedureHead {
    /// The database's own name for it, unique at its airport. That of a departure or an arrival
    /// for one runway is [made of both](PublishedRoute::key).
    pub key: String,
    /// What a pilot calls it: `ILS 04R`.
    pub title: String,
    /// What it is.
    pub kind: ProcedureKind,
    /// The runway it serves, if one.
    pub runway: Option<String>,
    /// The guidance of an approach's final segment.
    pub guidance: ApproachGuidance,
    /// Its other keys: a route that is flown alike for several runways stands once in the list,
    /// and has a key for each of them.
    pub also: Vec<String>,
    /// Its transitions, by name.
    pub transitions: Vec<String>,
}

/// A departure or an arrival, under the one name that it has for all its runways.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedRoute {
    /// What it is called.
    pub ident: String,
    /// What it is.
    pub kind: ProcedureKind,
    /// The runways that it has legs of its own for, as they are published: `RW25`, and `RW10B`
    /// for both runways 10. None where it is the same for all.
    pub runways: Vec<String>,
    /// Its transitions, by name.
    pub transitions: Vec<String>,
}

impl PublishedRoute {
    /// The [key](ProcedureHead::key) of the route `ident` for `runway`.
    #[must_use]
    pub fn key(ident: &str, runway: Option<&str>) -> String {
        runway.map_or_else(|| ident.to_owned(), |runway| format!("{ident}.{runway}"))
    }

    /// The name of the route and the runway that `key` is made of.
    #[must_use]
    pub fn parts(key: &str) -> (&str, Option<&str>) {
        key.split_once('.')
            .map_or((key, None), |(ident, runway)| (ident, Some(runway)))
    }

    /// The routes that `heads` have parts of.
    #[must_use]
    pub fn of_heads(heads: &[ProcedureHead]) -> Vec<Self> {
        let mut routes: Vec<Self> = Vec::new();
        let is_route = |head: &&ProcedureHead| head.kind != ProcedureKind::Approach;
        for head in heads.iter().filter(is_route) {
            let (ident, runway) = Self::parts(&head.key);
            let runway = runway.map(ToOwned::to_owned);
            let same = |route: &&mut Self| route.ident == ident && route.kind == head.kind;
            match routes.iter_mut().find(same) {
                Some(route) => route.runways.extend(runway),
                None => routes.push(Self {
                    ident: ident.to_owned(),
                    kind: head.kind,
                    runways: runway.into_iter().collect(),
                    transitions: head.transitions.clone(),
                }),
            }
        }
        routes
    }
}

/// By what a receiver finds an approach that satellites guide along, as its chart has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SatelliteChannel {
    /// The channel, five figures.
    pub number: u32,
    /// The name of the path: `W26A`.
    pub ident: String,
}

impl ProcedureHead {
    /// Whether what has been loaded under `key` is this procedure.
    #[must_use]
    pub fn is_called(&self, key: &str) -> bool {
        self.key == key || self.also.iter().any(|also| also == key)
    }

    /// The radio aid whose signal leads along the final course of this approach to `airport`,
    /// by name and with its frequency in kilohertz: the localizer, or the station among the
    /// points of its `legs`. None where the database does not tell which it is, and for a
    /// beacon, which no radio here receives.
    #[must_use]
    pub fn aid(&self, airport: &Airport, legs: &[ProcedureLeg]) -> Option<(String, u32)> {
        let head = lent::ProcedureHead {
            key: &self.key,
            title: &self.title,
            kind: self.kind,
            runway: self.runway.as_deref(),
            guidance: self.guidance,
            // The aid does not depend on where the approach is joined.
            transitions: &[],
        };
        airport.lend(|airport| {
            let aid = head.aid(airport, legs)?;
            Some((aid.to_string(), aid.khz()))
        })
    }
}

/// A range through which a flight service station answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Voice {
    /// The range's identifier.
    pub ident: String,
    /// Its frequency, kilohertz.
    pub khz: u32,
}

/// What is known of a navaid or of a radio site.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StationFacts {
    /// The city it stands by; empty when the database has none.
    pub city: String,
    /// Its class, where one is published.
    pub class: Option<StationClass>,
    /// The range it answers on, when its own frequency is only listened to.
    pub voice: Option<Voice>,
}

/// A part of an airport's ground.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfacePart {
    /// What it is.
    pub kind: SurfaceKind,
    /// Its name: the letters of a taxiway, `HS1` for a hot spot, or the runway a line
    /// holds short of. Empty when it has none.
    pub name: String,
    /// What pilots are told of it. Empty when there is nothing.
    pub note: String,
    /// The closed outlines of an area, those of its holes among them; or the points along
    /// a line; or one place.
    pub outlines: Vec<Vec<LatLon>>,
}

impl SurfacePart {
    /// Whether `at` is within it, if it is an area. A place in a hole lies inside two outlines.
    #[must_use]
    pub fn is_under(&self, at: LatLon) -> bool {
        let around = self.outlines.iter().filter(|line| surrounds(line, at));
        around.count() % 2 == 1
    }
}

/// How places on the earth fall on a chart that is drawn to scale.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartScale {
    /// The place the terms count from.
    pub centre: LatLon,
    /// How far across the page a place is, as a part of its width: the factors of 1, the
    /// degrees north and east of the centre, and north squared, north times east and east
    /// squared.
    pub across: [f64; 6],
    /// The same for how far down the page, as a part of its height.
    pub down: [f64; 6],
    /// The left, top, right and bottom edge of the plan view, as parts of the page.
    pub within: [f64; 4],
    /// The edges of the boxes in it that are not to scale.
    pub insets: Vec<[f64; 4]>,
}

impl ChartScale {
    fn lent(&self) -> lent::ChartScale<'_> {
        lent::ChartScale {
            centre: self.centre,
            across: self.across,
            down: self.down,
            within: self.within,
            insets: &self.insets,
        }
    }

    /// Where on the page `at` falls, as parts of its width and height: also outside what
    /// is to scale.
    #[must_use]
    pub fn project(&self, at: LatLon) -> [f64; 2] {
        self.lent().project(at)
    }

    /// Where on the page `at` is drawn, if it is within the plan view and in none of the
    /// boxes there.
    #[must_use]
    pub fn place(&self, at: LatLon) -> Option<[f64; 2]> {
        self.lent().place(at)
    }
}

/// A page of a terminal chart.
#[derive(Debug, Clone, PartialEq)]
pub struct TerminalChart {
    /// What it is called, `RNAV (GPS) RWY 09`.
    pub name: String,
    /// What it is of.
    pub kind: TerminalChartKind,
    /// The north-west and the south-east corner of the page on the sheet a display draws
    /// all pages from. They say nothing of where the airport is.
    pub corners: [LatLon; 2],
    /// Where places fall on the page, when it is drawn to scale.
    pub scale: Option<ChartScale>,
}
