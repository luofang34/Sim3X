//! Airspaces the aircraft is in, near or heading for.

#[cfg(test)]
mod tests;

use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::earth::LatLon;
use crate::navdata::{Airspace, AirspaceClass, NavDb};
use crate::sensed::GpsFix;

/// Within this distance an airspace is near, nautical miles.
const NEAR_NM: f64 = 2.0;
/// The track is looked along this far, minutes.
const AHEAD_MIN: f64 = 10.0;
/// Places looked at along the track.
const LOOKS: u8 = 40;
/// Times the stretch of track across an edge is halved, to find where it crosses.
const HALVINGS: u8 = 8;
/// The height above and below an airspace that counts as its own for the display, feet.
pub const MARGIN_FT: f64 = 200.0;

/// How near an airspace is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Nearness {
    /// Close by.
    Near,
    /// On the track.
    Ahead,
    /// Close by and on the track.
    NearAndAhead,
    /// The aircraft is in it.
    Inside,
}

impl Nearness {
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Near => "Airspace Near, Within 2 nm",
            Self::Ahead => "Airspace Ahead, Within 10 Minutes",
            Self::NearAndAhead => "Airspace Near and Ahead",
            Self::Inside => "Inside Airspace",
        }
    }

    /// The pilot is told again when it grows.
    pub(super) const fn urgency(self) -> u8 {
        match self {
            Self::Near => 0,
            Self::Ahead => 1,
            Self::NearAndAhead => 2,
            Self::Inside => 3,
        }
    }
}

/// How an airspace stands to the aircraft.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Standing {
    /// How near it is.
    pub nearness: Nearness,
    /// Seconds until it is entered, if the track leads into it.
    pub entry_s: Option<f64>,
}

impl Standing {
    /// What the crew is told first: what the aircraft is in, then what it enters soonest, then
    /// what is near.
    #[must_use]
    pub fn sooner(&self, other: &Self) -> Ordering {
        let after_s = |standing: &Self| match standing.nearness {
            Nearness::Inside => 0.0,
            _ => standing.entry_s.unwrap_or(f64::INFINITY),
        };
        after_s(self).total_cmp(&after_s(other))
    }
}

/// Position of an airspace's class among the alarm switches; none for the classes nearly
/// every flight passes through.
const fn switch(class: AirspaceClass) -> Option<usize> {
    Some(match class {
        AirspaceClass::B => 0,
        AirspaceClass::C => 1,
        AirspaceClass::D => 2,
        AirspaceClass::Restricted | AirspaceClass::Prohibited => 3,
        AirspaceClass::Military => 4,
        AirspaceClass::Warning
        | AirspaceClass::Alert
        | AirspaceClass::RadarService
        | AirspaceClass::ModeCVeil
        | AirspaceClass::Radar
        | AirspaceClass::TrafficZone
        | AirspaceClass::MilitaryZone
        | AirspaceClass::Identification
        | AirspaceClass::Other => 5,
        AirspaceClass::EuroAirway => 6,
        AirspaceClass::A | AirspaceClass::E => return None,
    })
}

/// The airspaces to tell the pilot about.
pub(super) fn near(
    fix: &GpsFix,
    altitude_ft: f64,
    switches: [bool; 7],
    db: &dyn NavDb,
) -> Vec<(String, Nearness)> {
    db.airspaces(fix.at, reach_nm(fix.ground_speed_kt))
        .into_iter()
        .filter(|space| {
            let place = switch(space.class).and_then(|place| switches.get(place));
            place.copied().unwrap_or(false)
        })
        .filter_map(|space| {
            let standing = standing(&space, fix, altitude_ft, MARGIN_FT)?;
            Some((space.name, standing.nearness))
        })
        .collect()
}

/// How far from an aircraft of this speed an airspace may begin of which it need know, nautical
/// miles.
#[must_use]
pub fn reach_nm(ground_speed_kt: f64) -> f64 {
    (ground_speed_kt * AHEAD_MIN / 60.0).max(NEAR_NM)
}

/// How `space` stands to an aircraft at `altitude_ft` that keeps its track, its speed and
/// its altitude; none when it need not know of it. An aircraft less than `margin_ft` above or below
/// it is told as one at its height is ("Setting Airspace Alerts", 190-02177-03 Rev. B), but it is
/// inside only between the limits themselves, and enters nothing over which it flies already.
#[must_use]
pub fn standing(
    space: &Airspace,
    fix: &GpsFix,
    altitude_ft: f64,
    margin_ft: f64,
) -> Option<Standing> {
    let close =
        altitude_ft > space.floor_ft - margin_ft && altitude_ft < space.ceiling_ft + margin_ft;
    if !close {
        return None;
    }
    let level = (space.floor_ft..=space.ceiling_ft).contains(&altitude_ft);
    let over = contains(&space.outline, fix.at);
    if over && level {
        return Some(Standing {
            nearness: Nearness::Inside,
            entry_s: None,
        });
    }
    let entry_s = entry_s(&space.outline, fix).filter(|_| !over);
    let near = over || distance_nm(&space.outline, fix.at) <= NEAR_NM;
    let nearness = match (near, entry_s.is_some()) {
        (true, true) => Nearness::NearAndAhead,
        (false, true) => Nearness::Ahead,
        (true, false) => Nearness::Near,
        (false, false) => return None,
    };
    Some(Standing { nearness, entry_s })
}

/// Seconds until the track enters `outline`, within the time looked ahead.
fn entry_s(outline: &[LatLon], fix: &GpsFix) -> Option<f64> {
    let ahead_s = AHEAD_MIN * 60.0;
    let within = |seconds: f64| {
        let nm = fix.ground_speed_kt * seconds / 3_600.0;
        contains(outline, fix.at.moved(fix.track_deg, nm))
    };
    let step_s = ahead_s / f64::from(LOOKS);
    let inside_s = (1..=LOOKS)
        .map(|look| f64::from(look) * step_s)
        .find(|seconds| within(*seconds))?;
    let [_, crossing_s] =
        (0..HALVINGS).fold([inside_s - step_s, inside_s], |[out, within_s], _| {
            let middle = f64::midpoint(out, within_s);
            if within(middle) {
                [out, middle]
            } else {
                [middle, within_s]
            }
        });
    Some(crossing_s)
}

fn edges(outline: &[LatLon]) -> impl Iterator<Item = (LatLon, LatLon)> + '_ {
    outline
        .iter()
        .copied()
        .zip(outline.iter().copied().cycle().skip(1))
}

/// Whether `at` is inside `outline`, by the crossings of a line going east.
fn contains(outline: &[LatLon], at: LatLon) -> bool {
    edges(outline).fold(false, |inside, (a, b)| {
        let spans = (a.lat_deg > at.lat_deg) != (b.lat_deg > at.lat_deg);
        let crosses = spans && {
            let share = (at.lat_deg - a.lat_deg) / (b.lat_deg - a.lat_deg);
            at.lon_deg < a.lon_deg + share * (b.lon_deg - a.lon_deg)
        };
        inside != crosses
    })
}

/// Distance from `at` to the edge of `outline`, nautical miles.
fn distance_nm(outline: &[LatLon], at: LatLon) -> f64 {
    edges(outline)
        .map(|(a, b)| {
            let length = a.distance_nm(b);
            let foot = at.about(a, a.course_deg(b));
            if length > 0.0 && (0.0..=length).contains(&foot.along_nm) {
                foot.across_nm.abs()
            } else {
                at.distance_nm(a).min(at.distance_nm(b))
            }
        })
        .fold(f64::INFINITY, f64::min)
}
