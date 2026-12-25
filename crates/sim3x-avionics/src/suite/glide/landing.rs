//! The runway of an airport to land on, and what speaks for the airport.

use alloc::string::String;
use core::cmp::Ordering;
use libm::{cos, sin};
use serde::{Deserialize, Serialize};

use crate::earth::wrap_180;
use crate::navdata::{Airport, Runway, RunwayEnd, RunwayLights, RunwaySurface, Site, Surface};
use crate::sensed::Metar;
use crate::suite::flight::Wind;

/// Height over the airport that leaves room for a circuit, feet.
const AMPLE_FT: f64 = 1_000.0;
/// The least ceiling, feet, and visibility, statute miles, of marginal visual flight.
const MARGINAL_CEILING_FT: f64 = 1_000.0;
const MARGINAL_SM: f64 = 3.0;

/// The runway of an airport that a glide is to end on. Of some airports the database has no
/// more than its length.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LandingRunway {
    /// The designator of the end that lies into the wind.
    pub ident: Option<String>,
    /// The designators of both ends, `09-27`.
    pub ends: Option<String>,
    /// Length, feet.
    pub length_ft: f64,
    /// Width, feet.
    pub width_ft: Option<f64>,
    /// Whether it is paved.
    pub hard: Option<bool>,
}

/// Whether a field with this report can be found by looking out: neither the ceiling nor
/// the visibility is below those of marginal visual flight.
pub(super) fn is_seen(report: &Metar) -> bool {
    report.ceiling_ft.is_none_or(|ft| ft >= MARGINAL_CEILING_FT)
        && report.visibility_sm.is_none_or(|sm| sm >= MARGINAL_SM)
}

/// The wind on the ground, unless it blows from anywhere.
pub(super) fn reported_wind(report: &Metar) -> Option<Wind> {
    let toward = (report.wind_deg? + 180.0).to_radians();
    Some(Wind {
        toward_north_kt: report.wind_kt * cos(toward),
        toward_east_kt: report.wind_kt * sin(toward),
    })
}

/// The longest paved runway, or the longest of all where none is; none where an aeroplane
/// on wheels does not land.
pub(super) fn longest(airport: &Airport) -> Option<&Runway> {
    let runways = airport.runways.iter();
    let firm = runways
        .filter(|runway| airport.site == Site::Land && runway.surface != RunwaySurface::Water);
    firm.max_by(|a, b| {
        let paved = a.surface.is_hard().cmp(&b.surface.is_hard());
        paved.then(a.length_ft.total_cmp(&b.length_ft))
    })
}

/// The landing at an airport of whose runways the database has nothing but the greatest
/// length and perhaps the `surface`.
pub(super) fn unsurveyed(
    airport: &Airport,
    surface: Surface,
    above_ft: f64,
) -> Option<(Merit, LandingRunway)> {
    let on_wheels = airport.site == Site::Land && airport.runways.is_empty();
    let length_ft = airport.point.longest_runway_ft.filter(|_| on_wheels)?;
    let merit = Merit {
        surveyed: false,
        seen: true,
        lit: true,
        public: true,
        long: true,
        calm: true,
        ample: above_ft >= AMPLE_FT,
        hard: surface == Surface::Hard,
        length_ft,
        head_wind_kt: 0.0,
    };
    let runway = LandingRunway {
        ident: None,
        ends: None,
        length_ft,
        width_ft: None,
        // That no pavement is on record does not say that there is none.
        hard: (surface == Surface::Hard).then_some(true),
    };
    Some((merit, runway))
}

/// How much of `wind` blows against an aircraft that lands on `end`, knots.
pub(super) fn head_wind_kt(end: &RunwayEnd, wind: Option<Wind>) -> f64 {
    wind.map_or(0.0, |wind| {
        cos(wrap_180(end.course_deg - wind.from_deg()).to_radians()) * wind.speed_kt()
    })
}

/// `runway` toward the end that lies into the wind.
pub(super) fn into_wind(runway: &Runway, wind: Option<Wind>) -> LandingRunway {
    let [first, second] = &runway.ends;
    let end = if head_wind_kt(second, wind) > head_wind_kt(first, wind) {
        second
    } else {
        first
    };
    LandingRunway {
        ident: Some(end.ident.clone()),
        ends: Some(
            runway
                .ends
                .each_ref()
                .map(|end| end.ident.as_str())
                .join("-"),
        ),
        length_ft: runway.length_ft,
        width_ft: Some(runway.width_ft),
        hard: Some(runway.surface.is_hard()),
    }
}

/// What speaks for an airport, what counts most first. The guides name in this order the
/// weather, the height left and the length of the runway. For what puts an airport behind the
/// others they give no order, and of pavement they say only that the installation may demand
/// it; where these stand is a reading. What can be seen comes before the owner: without an
/// engine nothing guides the aircraft down through a cloud or to a dark runway, so a private
/// strip in sight beats a public field that is not.
#[derive(Debug, Clone, Copy)]
pub(super) struct Merit {
    /// The database has its runways. A field of which only a length is known is for where
    /// there is nothing else.
    pub(super) surveyed: bool,
    /// No report says that it lies in instrument weather.
    pub(super) seen: bool,
    /// The runway to land on has lights, or can be found without: by day, while the airport
    /// is `seen`. Lights of which the database knows no hours, or nothing, count as lights.
    pub(super) lit: bool,
    /// Not only its owner may use it.
    pub(super) public: bool,
    /// The runway to land on is no shorter than the aircraft is configured to want.
    pub(super) long: bool,
    /// Nor is a gust reported that is stronger.
    pub(super) calm: bool,
    /// The aircraft arrives with height for a circuit.
    pub(super) ample: bool,
    /// That runway is paved.
    pub(super) hard: bool,
    pub(super) length_ft: f64,
    /// How far it points into the wind, knots of head wind.
    pub(super) head_wind_kt: f64,
}

impl Merit {
    pub(super) fn of(runway: &Runway, above_ft: f64, wind: Option<Wind>) -> Self {
        let ends = runway.ends.iter().map(|end| head_wind_kt(end, wind));
        Self {
            surveyed: true,
            seen: true,
            lit: runway.lights != RunwayLights::None,
            public: true,
            long: true,
            calm: true,
            ample: above_ft >= AMPLE_FT,
            hard: runway.surface.is_hard(),
            length_ft: runway.length_ft,
            head_wind_kt: ends.fold(0.0, f64::max),
        }
    }

    /// Which of the two is the better for a landing without an engine.
    pub(super) fn against(&self, other: &Self) -> Ordering {
        let marks = |merit: &Self| {
            [
                merit.surveyed,
                merit.seen,
                merit.lit,
                merit.public,
                merit.long,
                merit.calm,
                merit.ample,
                merit.hard,
            ]
        };
        let by_marks = marks(self).cmp(&marks(other));
        by_marks.then(self.runway_against(other))
    }

    /// Which of the two the display points at: it weighs the height left, the pavement and
    /// the runway, in this order.
    pub(super) fn pointed_against(&self, other: &Self) -> Ordering {
        let marks = |merit: &Self| [merit.surveyed, merit.ample, merit.hard];
        let by_marks = marks(self).cmp(&marks(other));
        by_marks.then(self.runway_against(other))
    }

    /// The longer runway, or the one that lies better into the wind.
    fn runway_against(&self, other: &Self) -> Ordering {
        let by_length = self.length_ft.total_cmp(&other.length_ft);
        by_length.then(self.head_wind_kt.total_cmp(&other.head_wind_kt))
    }
}
