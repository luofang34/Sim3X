//! The turn from one line onto the next: an arc that touches both.

use libm::sqrt;

use crate::earth::{LatLon, wrap_180, wrap_360};

use super::plane::{Plane, Point};
use super::{Segment, Side};

/// Two courses closer than this need no turn, degrees.
const STRAIGHT_DEG: f64 = 0.5;
/// A line met farther ahead than this is not met, nautical miles.
const FARTHEST_NM: f64 = 200.0;

/// A line without ends, which a leg follows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Shape {
    /// Straight through a place on a true course.
    Line { through: LatLon, course_deg: f64 },
    /// Round a centre.
    Arc {
        centre: LatLon,
        radius_nm: f64,
        turn: Side,
    },
}

impl Shape {
    /// Its true course abeam of `at`, degrees.
    pub(super) fn course_deg(&self, at: LatLon) -> f64 {
        match *self {
            Self::Line {
                through,
                course_deg,
            } => {
                let along = at.about(through, course_deg).along_nm;
                Segment::Line {
                    from: through,
                    course_deg,
                    length_nm: 0.0,
                }
                .course_at(along)
            }
            Self::Arc { centre, turn, .. } => wrap_360(centre.course_deg(at) + turn.sign() * 90.0),
        }
    }

    /// How far `at` is to its right, nautical miles.
    pub(super) fn across_nm(&self, at: LatLon) -> f64 {
        match *self {
            Self::Line {
                through,
                course_deg,
            } => at.about(through, course_deg).across_nm,
            Self::Arc {
                centre,
                radius_nm,
                turn,
            } => turn.sign() * (radius_nm - centre.distance_nm(at)),
        }
    }

    /// The place on it `way_nm` farther along than abeam of `at`.
    pub(super) fn ahead(&self, at: LatLon, way_nm: f64) -> LatLon {
        match *self {
            Self::Line {
                through,
                course_deg,
            } => {
                let along = at.about(through, course_deg).along_nm;
                through.moved(course_deg, along + way_nm)
            }
            Self::Arc {
                centre,
                radius_nm,
                turn,
            } => {
                let round = turn.sign() * (way_nm / radius_nm).to_degrees();
                centre.moved(wrap_360(centre.course_deg(at) + round), radius_nm)
            }
        }
    }

    /// How far ahead of `at` on a true course it is met first, nautical miles. None where
    /// it is not.
    pub(super) fn met_nm(&self, at: LatLon, course_deg: f64) -> Option<f64> {
        let plane = Plane::at(at, course_deg);
        let ahead = Flat::Line {
            from: Point::ZERO,
            along: Point::unit(0.0),
        };
        let found = ahead
            .crossings(Flat::of(self, &plane))?
            .map(|point| point.x);
        let first = found.into_iter().filter(|way| *way > 0.0);
        first
            .min_by(f64::total_cmp)
            .filter(|way| *way < FARTHEST_NM)
    }

    /// Nautical miles along it from abeam of `at` to abeam of `to`; on an arc never
    /// negative, for it goes round.
    pub(super) fn between_nm(&self, at: LatLon, to: LatLon) -> f64 {
        match *self {
            Self::Line {
                through,
                course_deg,
            } => to.about(through, course_deg).along_nm - at.about(through, course_deg).along_nm,
            Self::Arc {
                centre,
                radius_nm,
                turn,
            } => {
                let round = turn.sign() * (centre.course_deg(to) - centre.course_deg(at));
                wrap_360(round).to_radians() * radius_nm
            }
        }
    }
}

/// The turn between two shapes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Corner {
    /// The centre of the turn.
    pub(super) centre: LatLon,
    /// Its radius, nautical miles.
    pub(super) radius_nm: f64,
    /// The way it bends.
    pub(super) turn: Side,
    /// How far, degrees.
    pub(super) sweep_deg: f64,
    /// Where it leaves the first line.
    pub(super) begin: LatLon,
    /// From `begin` to the corner along the first line, nautical miles.
    pub(super) lead_nm: f64,
    /// From the corner to `end` along the second line, nautical miles.
    pub(super) follow_nm: f64,
}

/// A shape on the plane.
#[derive(Clone, Copy)]
enum Flat {
    Line {
        from: Point,
        along: Point,
    },
    Circle {
        centre: Point,
        radius: f64,
        turn: f64,
    },
}

impl Flat {
    fn of(shape: &Shape, plane: &Plane) -> Self {
        match *shape {
            Shape::Line {
                through,
                course_deg,
            } => Self::Line {
                from: plane.point(through),
                along: Point::unit(plane.heading_deg(through, course_deg)),
            },
            Shape::Arc {
                centre,
                radius_nm,
                turn,
            } => Self::Circle {
                centre: plane.point(centre),
                radius: radius_nm,
                turn: turn.sign(),
            },
        }
    }

    /// The same line `by` to its right.
    fn beside(self, by: f64) -> Option<Self> {
        match self {
            Self::Line { from, along } => Some(Self::Line {
                from: from.plus(along.right().times(by)),
                along,
            }),
            Self::Circle {
                centre,
                radius,
                turn,
            } => {
                let radius = radius - turn * by;
                (radius > 0.0).then_some(Self::Circle {
                    centre,
                    radius,
                    turn,
                })
            }
        }
    }

    /// The place on it closest to `point`.
    fn abeam(self, point: Point) -> Point {
        match self {
            Self::Line { from, along } => from.plus(along.times(point.minus(from).dot(along))),
            Self::Circle { centre, radius, .. } => {
                let out = point.minus(centre);
                let length = out.length().max(1e-9);
                centre.plus(out.times(radius / length))
            }
        }
    }

    /// Its direction where it is closest to `point`.
    fn heading_deg(self, point: Point) -> f64 {
        match self {
            Self::Line { along, .. } => along.heading_deg(),
            Self::Circle { centre, turn, .. } => {
                point.minus(centre).right().times(turn).heading_deg()
            }
        }
    }

    /// How far along it is from `a` to `b`, the short way.
    fn between(self, a: Point, b: Point) -> f64 {
        match self {
            Self::Line { along, .. } => b.minus(a).dot(along),
            Self::Circle {
                centre,
                radius,
                turn,
            } => {
                let round = b.minus(centre).heading_deg() - a.minus(centre).heading_deg();
                turn * wrap_180(round).to_radians() * radius
            }
        }
    }

    /// Where it meets `other`, closest to the origin of the plane.
    fn meets(self, other: Self) -> Option<Point> {
        let [first, second] = self.crossings(other)?;
        Some(if second.length() < first.length() {
            second
        } else {
            first
        })
    }

    /// The two places where it meets `other`; twice the same between straight lines.
    fn crossings(self, other: Self) -> Option<[Point; 2]> {
        Some(match (self, other) {
            (Self::Line { from, along }, Self::Line { from: to, along: b }) => {
                let across = along.right().dot(b);
                if across.abs() < 1e-6 {
                    return None;
                }
                let way = to.minus(from).dot(b.right()) / along.dot(b.right());
                [from.plus(along.times(way)); 2]
            }
            (Self::Line { from, along }, Self::Circle { centre, radius, .. })
            | (Self::Circle { centre, radius, .. }, Self::Line { from, along }) => {
                let foot = from.plus(along.times(centre.minus(from).dot(along)));
                let off = foot.minus(centre).length();
                let half = root(radius * radius - off * off)?;
                [foot.plus(along.times(half)), foot.minus(along.times(half))]
            }
            (
                Self::Circle {
                    centre: a,
                    radius: ra,
                    ..
                },
                Self::Circle {
                    centre: b,
                    radius: rb,
                    ..
                },
            ) => {
                let line = b.minus(a);
                let apart = line.length();
                if apart < 1e-6 {
                    return None;
                }
                let along = line.times(1.0 / apart);
                let way = (ra * ra - rb * rb + apart * apart) / (2.0 * apart);
                let half = root(ra * ra - way * way)?;
                let foot = a.plus(along.times(way));
                [
                    foot.plus(along.right().times(half)),
                    foot.minus(along.right().times(half)),
                ]
            }
        })
    }
}

/// The square root; none of a negative number, but for what rounding makes of zero.
fn root(square: f64) -> Option<f64> {
    (square > -1e-9).then(|| sqrt(square.max(0.0)))
}

/// Degrees the course turns from `into` to `out` where they meet near `at`, right positive.
pub(super) fn bend_deg(at: LatLon, into: &Shape, out: &Shape) -> f64 {
    let plane = Plane::at(at, 0.0);
    let (into, out) = (Flat::of(into, &plane), Flat::of(out, &plane));
    wrap_180(out.heading_deg(Point::ZERO) - into.heading_deg(Point::ZERO))
}

/// The turn of `radius_nm` from `into` onto `out`, which meet near `at`. None where they go
/// the same way or where no such turn touches both ahead of the corner.
pub(super) fn corner(at: LatLon, into: &Shape, out: &Shape, radius_nm: f64) -> Option<Corner> {
    let bend = bend_deg(at, into, out);
    if bend.abs() < STRAIGHT_DEG {
        return None;
    }
    let plane = Plane::at(at, 0.0);
    let (into, out) = (Flat::of(into, &plane), Flat::of(out, &plane));
    let turn = Side::of(bend);
    let aside = turn.sign() * radius_nm;
    let centre = into.beside(aside)?.meets(out.beside(aside)?)?;
    let (begin, end) = (into.abeam(centre), out.abeam(centre));
    let sweep_deg = turn.sign() * wrap_180(out.heading_deg(end) - into.heading_deg(begin));
    let lead_nm = into.between(begin, into.abeam(Point::ZERO));
    let follow_nm = out.between(out.abeam(Point::ZERO), end);
    // Beside a bent line the circle that touches both can lie behind the corner.
    if sweep_deg <= 0.0 || lead_nm < 0.0 || follow_nm < 0.0 {
        return None;
    }
    Some(Corner {
        centre: plane.place(centre),
        radius_nm,
        turn,
        sweep_deg,
        begin: plane.place(begin),
        lead_nm,
        follow_nm,
    })
}
