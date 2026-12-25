//! Departures, arrivals and approaches.

#[cfg(test)]
mod tests;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use super::{Airport, AirportFrequency, FrequencyUse, NavPoint, PointKind};
use crate::earth::LatLon;
use crate::legs::{Fix, Leg};

/// What a terminal procedure is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcedureKind {
    /// A standard instrument departure.
    Departure,
    /// A standard terminal arrival.
    Arrival,
    /// An instrument approach.
    Approach,
}

/// The guidance the final segment of an approach gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApproachGuidance {
    /// Lateral satellite guidance only.
    Lnav,
    /// Lateral satellite guidance with an advisory glidepath.
    LnavPlusV,
    /// Satellite guidance with an approved barometric or augmented glidepath.
    LnavVnav,
    /// Lateral satellite guidance as fine as a localizer's.
    Lp,
    /// The same with an advisory glidepath.
    LpPlusV,
    /// Localizer performance with vertical guidance.
    Lpv,
    /// An instrument landing system.
    Ils,
    /// A localizer without a glideslope.
    Localizer,
    /// A VHF omnidirectional range.
    Vor,
    /// A non-directional beacon.
    Ndb,
    /// No instrument guidance: a visual or unclassified procedure.
    Visual,
}

impl ApproachGuidance {
    /// Satellites give it a glidepath, an approved or an advisory one.
    #[must_use]
    pub const fn has_glidepath(self) -> bool {
        matches!(
            self,
            Self::Lpv | Self::LnavVnav | Self::LnavPlusV | Self::LpPlusV
        )
    }
}

/// A procedure in the database.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcedureHead {
    /// The database's own name for it, unique at its airport.
    pub key: String,
    /// What a pilot calls it: `ILS 04R`.
    pub title: String,
    /// What it is.
    pub kind: ProcedureKind,
    /// The runway it serves, if one.
    pub runway: Option<String>,
    /// The guidance of an approach's final segment.
    pub guidance: ApproachGuidance,
    /// Its transitions, by name.
    pub transitions: Vec<String>,
}

/// What a receiver builds the last path of an approach from that satellites guide as finely as
/// a localizer: the path point record of the database.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathPoint {
    /// The threshold the path leads over.
    pub threshold: LatLon,
    /// Its elevation above mean sea level, feet.
    pub elevation_ft: f64,
    /// A place behind it on the line of the final course.
    pub beyond: LatLon,
    /// Height the path crosses the threshold at, feet.
    pub crossing_ft: f64,
    /// Angle of the path, degrees; none where the approach has no vertical guidance.
    pub angle_deg: Option<f64>,
    /// How far beside the threshold the needle is at full scale, feet.
    pub half_width_ft: f64,
}

/// An altitude a procedure or the pilot puts on a waypoint, feet above mean sea level.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum AltitudeLimit {
    /// Cross at the altitude.
    At(f64),
    /// Cross at the altitude or above.
    AtOrAbove(f64),
    /// Cross at the altitude or below.
    AtOrBelow(f64),
    /// Cross between two altitudes, the lower first.
    Between(f64, f64),
}

impl AltitudeLimit {
    /// The one altitude it names; of two the lower.
    #[must_use]
    pub const fn named_ft(self) -> f64 {
        match self {
            Self::At(ft) | Self::AtOrAbove(ft) | Self::AtOrBelow(ft) | Self::Between(ft, _) => ft,
        }
    }
}

/// What is left of the `legs` of a procedure from the final approach fix to the missed
/// approach point: nothing, unless it is an approach.
#[must_use]
pub fn final_course(legs: Vec<ProcedureLeg>) -> Vec<ProcedureLeg> {
    let legs = legs.into_iter();
    legs.skip_while(|leg| leg.leg.role != FixRole::Final)
        .take_while(|leg| leg.leg.role != FixRole::Missed)
        .collect()
}

impl ProcedureHead {
    /// The radio aid whose signal leads along the final course of this approach to `airport`,
    /// by name and with its frequency in kilohertz: the localizer, or the station among the
    /// points of its `legs`. None where the database does not tell which it is, and for a
    /// beacon, which no radio here receives.
    #[must_use]
    pub fn aid(&self, airport: &Airport, legs: &[ProcedureLeg]) -> Option<(String, u32)> {
        match self.guidance {
            ApproachGuidance::Ils | ApproachGuidance::Localizer => {
                let aid = airport.approach_localizer(&self.title, self.runway.as_deref()?)?;
                Some((aid.service.clone(), aid.khz))
            }
            ApproachGuidance::Vor => {
                let mut stations = legs.iter().filter_map(|leg| leg.point.as_ref());
                let station = stations.find(|point| point.kind == PointKind::Vor)?;
                Some((format!("VOR {}", station.ident), station.khz?))
            }
            _ => None,
        }
    }
}

impl Airport {
    pub(crate) fn approach_localizer(
        &self,
        title: &str,
        runway: &str,
    ) -> Option<&AirportFrequency> {
        // A back course uses the localizer for the opposite end.
        let end = if title.starts_with("LOC BC") {
            self.other_end(runway)?
        } else {
            runway
        };
        self.localizer(end)
    }

    /// The localizer that leads to the runway `end`.
    fn localizer(&self, end: &str) -> Option<&AirportFrequency> {
        let aids = self.frequencies.iter();
        let mut aids = aids.filter(|aid| aid.usable == FrequencyUse::Navigate);
        aids.find(|aid| {
            let named = aid.service.rsplit_once(' ');
            named.is_some_and(|(_, of)| of == end)
        })
    }

    /// The end of the same runway opposite to `end`.
    fn other_end(&self, end: &str) -> Option<&str> {
        self.runways.iter().find_map(|runway| match &runway.ends {
            [one, other] if one.ident == end => Some(other.ident.as_str()),
            [other, one] if one.ident == end => Some(other.ident.as_str()),
            _ => None,
        })
    }
}

/// What a fix of a procedure is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FixRole {
    /// No particular role.
    #[default]
    Enroute,
    /// Initial approach fix.
    Initial,
    /// Final approach fix.
    Final,
    /// Missed approach point.
    MissedApproachPoint,
    /// Part of the missed approach.
    Missed,
}

/// A leg of a procedure.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcedureLeg {
    /// How it is flown, and what ends it.
    pub leg: Leg,
    /// What the database has of the point at its fix.
    pub point: Option<NavPoint>,
}

impl ProcedureLeg {
    /// Straight to `point` from the one before.
    #[must_use]
    pub fn to(point: NavPoint, role: FixRole) -> Self {
        let mut leg = Leg::track(Fix {
            ident: point.ident.clone(),
            at: point.at,
        });
        leg.role = role;
        Self {
            leg,
            point: Some(point),
        }
    }
}
