//! The ground near a place taken as flat, where turns are worked out.
//!
//! Within 50 nautical miles of the origin a line that is straight on the plane leaves the
//! great circle by less than 0.01 nautical miles. Lines are drawn as great circles and arcs
//! afterwards, so that error never opens a gap.

use libm::{atan2, cos, sin, sqrt};

use crate::earth::{LatLon, wrap_180, wrap_360};

/// A place or a direction on the plane: `x` ahead along the plane's heading, `y` to the
/// right of it, nautical miles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Point {
    pub(super) x: f64,
    pub(super) y: f64,
}

impl Point {
    pub(super) const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// One long, `deg` to the right of ahead.
    pub(super) fn unit(deg: f64) -> Self {
        let angle = deg.to_radians();
        Self {
            x: cos(angle),
            y: sin(angle),
        }
    }

    pub(super) fn plus(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }

    pub(super) fn minus(self, other: Self) -> Self {
        self.plus(other.times(-1.0))
    }

    pub(super) fn times(self, by: f64) -> Self {
        Self {
            x: self.x * by,
            y: self.y * by,
        }
    }

    pub(super) fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }

    /// The same turned a quarter to the right.
    pub(super) const fn right(self) -> Self {
        Self {
            x: -self.y,
            y: self.x,
        }
    }

    pub(super) fn length(self) -> f64 {
        sqrt(self.dot(self))
    }

    /// Its direction, degrees to the right of ahead.
    pub(super) fn heading_deg(self) -> f64 {
        atan2(self.y, self.x).to_degrees()
    }
}

/// A plane that touches the Earth at `origin`, seen along the true course `ahead_deg`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Plane {
    origin: LatLon,
    ahead_deg: f64,
}

impl Plane {
    pub(super) const fn at(origin: LatLon, ahead_deg: f64) -> Self {
        Self { origin, ahead_deg }
    }

    /// Where a place of the Earth is on it.
    pub(super) fn point(&self, at: LatLon) -> Point {
        let bearing = self.origin.course_deg(at) - self.ahead_deg;
        Point::unit(bearing).times(self.origin.distance_nm(at))
    }

    /// The place of the Earth at `point`.
    pub(super) fn place(&self, point: Point) -> LatLon {
        let course = wrap_360(point.heading_deg() + self.ahead_deg);
        self.origin.moved(course, point.length())
    }

    /// How a true course at the place `at` points on it, degrees to the right of ahead: the
    /// meridians of two places are not parallel.
    pub(super) fn heading_deg(&self, at: LatLon, course_deg: f64) -> f64 {
        wrap_180(course_deg - self.ahead_deg - self.convergence_deg(at))
    }

    fn convergence_deg(&self, at: LatLon) -> f64 {
        if self.origin.distance_nm(at) < 1e-6 {
            return 0.0;
        }
        wrap_180(at.course_deg(self.origin) + 180.0 - self.origin.course_deg(at))
    }
}
