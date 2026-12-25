//! The pieces a flown line is made of: great circles and arcs about a place.

use serde::{Deserialize, Serialize};

use crate::earth::{LatLon, wrap_180, wrap_360};

use super::Side;

/// A piece of the line over the ground.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Segment {
    /// Straight: a great circle.
    Line {
        /// Where it begins.
        from: LatLon,
        /// True course there, degrees.
        course_deg: f64,
        /// Nautical miles.
        length_nm: f64,
    },
    /// Round a centre.
    Arc {
        /// The centre.
        centre: LatLon,
        /// Nautical miles.
        radius_nm: f64,
        /// The way it bends.
        turn: Side,
        /// True bearing of its beginning from the centre, degrees.
        from_deg: f64,
        /// How far round it goes, degrees.
        sweep_deg: f64,
    },
}

/// Where something is about a segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Located {
    /// Nautical miles from the beginning along the segment; negative before it.
    pub along_nm: f64,
    /// Nautical miles off the segment, positive to its right.
    pub across_nm: f64,
    /// True course of the segment abeam, degrees.
    pub course_deg: f64,
    /// Radius of its bend, positive to the right; none where it is straight.
    pub radius_nm: Option<f64>,
}

impl Segment {
    /// Nautical miles from its beginning to its end.
    #[must_use]
    pub fn length_nm(&self) -> f64 {
        match *self {
            Self::Line { length_nm, .. } => length_nm,
            Self::Arc {
                radius_nm,
                sweep_deg,
                ..
            } => radius_nm * sweep_deg.to_radians(),
        }
    }

    /// Radius of its bend, nautical miles, positive to the right. None where it is straight.
    #[must_use]
    pub fn radius_nm(&self) -> Option<f64> {
        match *self {
            Self::Line { .. } => None,
            Self::Arc {
                radius_nm, turn, ..
            } => Some(turn.sign() * radius_nm),
        }
    }

    /// The place `along_nm` from its beginning.
    #[must_use]
    pub fn place(&self, along_nm: f64) -> LatLon {
        match *self {
            Self::Line {
                from, course_deg, ..
            } => from.moved(course_deg, along_nm),
            Self::Arc {
                centre,
                radius_nm,
                turn,
                from_deg,
                ..
            } => {
                let round = (along_nm / radius_nm).to_degrees();
                centre.moved(wrap_360(from_deg + turn.sign() * round), radius_nm)
            }
        }
    }

    /// Where it begins.
    #[must_use]
    pub fn start(&self) -> LatLon {
        self.place(0.0)
    }

    /// Where it ends.
    #[must_use]
    pub fn end(&self) -> LatLon {
        self.place(self.length_nm())
    }

    /// True course where it ends, degrees.
    #[must_use]
    pub fn end_course_deg(&self) -> f64 {
        self.course_at(self.length_nm())
    }

    /// True course `along_nm` from its beginning, degrees.
    #[must_use]
    pub fn course_at(&self, along_nm: f64) -> f64 {
        match *self {
            Self::Line {
                from, course_deg, ..
            } => {
                let place = from.moved(course_deg, along_nm);
                if from.distance_nm(place) < 1e-6 {
                    course_deg
                } else if along_nm < 0.0 {
                    place.course_deg(from)
                } else {
                    wrap_360(place.course_deg(from) + 180.0)
                }
            }
            Self::Arc { centre, turn, .. } => {
                let inward = self.place(along_nm).course_deg(centre);
                wrap_360(inward - turn.sign() * 90.0)
            }
        }
    }

    /// The part of it up to `along_nm` from its beginning.
    #[must_use]
    pub(super) fn shortened(&self, along_nm: f64) -> Self {
        let mut part = *self;
        match &mut part {
            Self::Line { length_nm, .. } => *length_nm = along_nm,
            Self::Arc {
                radius_nm,
                sweep_deg,
                ..
            } => *sweep_deg = (along_nm / *radius_nm).to_degrees(),
        }
        part
    }

    /// Where `at` is about it.
    #[must_use]
    pub fn locate(&self, at: LatLon) -> Located {
        match *self {
            Self::Line {
                from, course_deg, ..
            } => {
                let place = at.about(from, course_deg);
                Located {
                    along_nm: place.along_nm,
                    across_nm: place.across_nm,
                    course_deg: self.course_at(place.along_nm),
                    radius_nm: None,
                }
            }
            Self::Arc {
                centre,
                radius_nm,
                turn,
                from_deg,
                sweep_deg,
            } => {
                let round = wrap_360(turn.sign() * (centre.course_deg(at) - from_deg));
                // What lies outside the arc is behind it or before it, whichever is nearer.
                let round = if round > (sweep_deg + 360.0) / 2.0 {
                    round - 360.0
                } else {
                    round
                };
                let inward = at.course_deg(centre);
                Located {
                    along_nm: radius_nm * round.to_radians(),
                    across_nm: turn.sign() * (radius_nm - centre.distance_nm(at)),
                    course_deg: wrap_360(inward - turn.sign() * 90.0),
                    radius_nm: self.radius_nm(),
                }
            }
        }
    }

    /// How far the course turns from its beginning to its end, degrees, positive to the
    /// right.
    #[must_use]
    pub fn turned_deg(&self) -> f64 {
        match *self {
            Self::Line { .. } => wrap_180(self.end_course_deg() - self.course_at(0.0)),
            Self::Arc {
                turn, sweep_deg, ..
            } => turn.sign() * sweep_deg,
        }
    }
}
