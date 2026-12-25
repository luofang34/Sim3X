//! What ends a leg on the way, other than a fix, an altitude or the crew.

use crate::earth::{LatLon, wrap_180, wrap_360};

use super::corner::Shape;
use super::{End, Leg, Path, Side};

/// A line that is not met ahead but lies no farther off than this where the leg begins, or
/// where it has turned to its course, is met there, nautical miles.
const BESIDE_NM: f64 = 0.3;
/// So far inside a distance it is met only once more ahead, nautical miles: six feet.
const INSIDE_NM: f64 = 1e-3;

/// Something a leg ends at, wherever it comes to it.
pub(super) enum Goal<'a> {
    /// The line of the next leg.
    Line { next: &'a Leg, line: Shape },
    /// A distance from a station, which can count on the way out only.
    Distance {
        station: LatLon,
        nm: f64,
        outbound: bool,
    },
    /// A bearing from a station.
    Radial { station: LatLon, deg: f64 },
}

impl<'a> Goal<'a> {
    /// That of `leg` before `next`. A line has to be the same wherever it is come to from.
    pub(super) fn of(leg: &Leg, next: Option<&'a Leg>) -> Option<Self> {
        match *leg.end() {
            // It goes out along that line, and only its way back meets it.
            End::NextLeg if matches!(leg.path(), Path::Reversal { .. }) => None,
            End::NextLeg => Self::line_of(next?),
            End::Distance {
                station,
                nm,
                outbound,
            } => Some(Self::Distance {
                station,
                nm,
                outbound,
            }),
            End::Radial { station, deg } => Some(Self::Radial { station, deg }),
            _ => None,
        }
    }

    /// The line of `next`, where it is the same wherever it is come to from.
    pub(super) fn line_of(next: &'a Leg) -> Option<Self> {
        let line = Shape::alone(next)?;
        Some(Self::Line { next, line })
    }

    /// Nautical miles left from abeam of `at` of what can be met.
    pub(super) fn room_nm(&self, at: LatLon) -> f64 {
        match self {
            Self::Line { next, line } => next
                .ends_at()
                .map_or(f64::INFINITY, |fix| line.between_nm(at, fix.at)),
            Self::Distance { .. } => f64::INFINITY,
            // The bearing goes one way from its station.
            Self::Radial { station, deg } => {
                let off = wrap_180(station.course_deg(at) - deg);
                90.0 - off.abs()
            }
        }
    }

    /// How far ahead of `at` on a true course it is met first, nautical miles.
    pub(super) fn ahead_nm(&self, at: LatLon, course_deg: f64) -> Option<f64> {
        let shape = match *self {
            Self::Line { line, .. } => line,
            Self::Distance { station, nm, .. } => Shape::Arc {
                centre: station,
                radius_nm: nm,
                turn: Side::Right,
            },
            Self::Radial { station, deg } => Shape::Line {
                through: station,
                course_deg: deg,
            },
        };
        let first_nm = shape.met_nm(at, course_deg)?;
        let way_nm = if self.comes_in(at) {
            let inside_nm = first_nm + INSIDE_NM;
            inside_nm + shape.met_nm(at.moved(course_deg, inside_nm), course_deg)?
        } else {
            first_nm
        };
        (self.room_nm(at.moved(course_deg, way_nm)) >= 0.0).then_some(way_nm)
    }

    /// Whether it lies between `from` and `at`.
    pub(super) fn is_crossed(&self, from: LatLon, at: LatLon) -> bool {
        if let Self::Distance { station, .. } = self
            && self.comes_in(from)
        {
            let round_deg = wrap_180(station.course_deg(at) - station.course_deg(from));
            return self.is_beyond(at) && round_deg.abs() > 90.0;
        }
        self.is_beyond(from) != self.is_beyond(at) && self.room_nm(at) >= 0.0
    }

    /// Whether `at` is outside a distance that counts on the way out only.
    fn comes_in(&self, at: LatLon) -> bool {
        matches!(self, Self::Distance { outbound: true, .. }) && self.is_beyond(at)
    }

    fn is_beyond(&self, at: LatLon) -> bool {
        match self {
            Self::Line { line, .. } => line.across_nm(at) >= 0.0,
            Self::Distance { station, nm, .. } => station.distance_nm(at) >= *nm,
            Self::Radial { station, deg } => wrap_180(station.course_deg(at) - deg) >= 0.0,
        }
    }

    /// Whether a leg that does not meet it ahead of `at` is over where it begins: beside the
    /// line, or already past the distance or the bearing.
    pub(super) fn is_behind(&self, at: LatLon, course_deg: f64) -> bool {
        match self {
            Self::Line { line, .. } => {
                line.across_nm(at).abs() < BESIDE_NM && self.room_nm(at) >= 0.0
            }
            _ => self.ahead_nm(at, wrap_360(course_deg + 180.0)).is_some(),
        }
    }
}
