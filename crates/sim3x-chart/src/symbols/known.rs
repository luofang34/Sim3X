//! The symbol of a point of which its caller has asked a database.

use sim_glass::Canvas;

use avionics_base::navdata::{AirportMark, NavPoint, NavaidKind};

use crate::points::Placing;

use super::points::{Ground, airport, navaid, place, stroke};

/// What the symbol of a point shows of it, beside what the point says itself.
#[derive(Debug, Clone, PartialEq)]
pub enum Known {
    /// It is this airport. With it comes the true course of its longest runway, if that is known.
    Airport(Box<AirportMark>, Option<f64>),
    /// It is a navaid of this kind.
    Navaid(NavaidKind),
    /// It is any other place.
    Place,
}

/// Draws the symbol of `point`, of which that much is `known`.
pub fn known(
    c: &mut Canvas<'_>,
    ((at, half), north_rad): Placing,
    point: &NavPoint,
    known: &Known,
    ground: Ground,
) {
    match known {
        Known::Airport(mark, course) => {
            airport(c, (at, half), mark, stroke(*course, north_rad), ground);
        }
        Known::Navaid(kind) => navaid(c, at, half * 0.8, *kind, ground),
        Known::Place => place(c, at, half * 0.8, point, ground),
    }
}
