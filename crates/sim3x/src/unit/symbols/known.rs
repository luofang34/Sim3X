//! The symbol of a point that the database is asked about.

use sim_glass::{Canvas, Point};

use sim3x_avionics::navdata::{
    Airport, AirportMark, NavDb, NavPoint, NavaidMark, PointKind, Site, Surface, Usage,
};

use super::{Ground, airport, navaid, place, stroke};

/// The true course of the longest runway of `airport`.
pub(crate) fn main_course(airport: &Airport) -> Option<f64> {
    let [end, _] = &airport.runways.first()?.ends;
    Some(end.course_deg)
}

/// How far from a point its mark in the database can be, nautical miles.
const SAME_NM: f64 = 0.02;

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

/// The same on a map on which true north is `north_rad` clockwise from up.
pub(crate) fn known_turned(
    c: &mut Canvas<'_>,
    db: &dyn NavDb,
    ((at, half), north_rad): ((Point, f32), f32),
    point: &NavPoint,
    ground: Ground,
) {
    /// More than stand at one place.
    const TOGETHER: usize = 8;
    let corners = [225.0, 45.0].map(|course| point.at.moved(course, SAME_NM));
    let same =
        |other: &NavPoint| other.ident == point.ident && other.at.distance_nm(point.at) < SAME_NM;
    match point.kind {
        PointKind::Airport => {
            let marks = db.airport_marks(corners, TOGETHER);
            let mark = marks.into_iter().find(|mark| same(&mark.point));
            let mark = mark.unwrap_or_else(|| unknown(point));
            let course = db.airport(&point.ident).as_ref().and_then(main_course);
            airport(c, (at, half), &mark, stroke(course, north_rad), ground);
        }
        PointKind::Vor | PointKind::Ndb => {
            let marks = db.navaid_marks(corners, TOGETHER);
            let mark = marks.into_iter().find(|mark| same(&mark.point));
            let kind = mark.unwrap_or_else(|| NavaidMark::of(point.clone())).kind;
            navaid(c, at, half * 0.8, kind, ground);
        }
        _ => place(c, at, half * 0.8, point, ground),
    }
}

/// The mark of an airport of which only its point is known.
fn unknown(point: &NavPoint) -> AirportMark {
    AirportMark {
        point: point.clone(),
        site: Site::Land,
        surface: Surface::Unknown,
        serviced: false,
        usage: Usage::Unknown,
        instrument: None,
    }
}
