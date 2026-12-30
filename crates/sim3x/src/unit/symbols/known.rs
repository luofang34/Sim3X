//! The symbol of a point that the database is asked about.

use sim_glass::{Canvas, Point};

use sim3x_avionics::navdata::{NavDb, NavPoint};
use sim3x_chart::points::Placing;
use sim3x_chart::symbols;

use super::Ground;

/// Draws what the database knows of `point`, `half` its size, with north up.
pub(crate) fn known(
    c: &mut Canvas<'_>,
    db: &dyn NavDb,
    place: (Point, f32),
    point: &NavPoint,
    ground: Ground,
) {
    known_turned(c, db, (place, 0.0), point, ground);
}

/// The same on a map on which true north lies as the place says.
pub(crate) fn known_turned(
    c: &mut Canvas<'_>,
    db: &dyn NavDb,
    place: Placing,
    point: &NavPoint,
    ground: Ground,
) {
    let known = sim3x_flight_chart::known(db, point);
    symbols::known(c, place, point, &known, ground);
}
