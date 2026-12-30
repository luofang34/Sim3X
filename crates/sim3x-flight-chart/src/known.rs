//! What the database knows of a point that its symbol shows.

use sim3x_avionics::navdata::{
    Airport, AirportMark, NavDb, NavPoint, NavaidMark, PointKind, Site, Surface, Usage,
};
use sim3x_chart::symbols::Known;

/// How far from a point its mark in the database can be, nautical miles.
const SAME_NM: f64 = 0.02;
/// More than stand at one place.
const TOGETHER: usize = 8;

/// The true course of the longest runway of `airport`.
#[must_use]
pub fn main_course(airport: &Airport) -> Option<f64> {
    let [end, _] = &airport.runways.first()?.ends;
    Some(end.course_deg)
}

/// What `db` knows of `point`.
#[must_use]
pub fn known(db: &dyn NavDb, point: &NavPoint) -> Known {
    let corners = [225.0, 45.0].map(|course| point.at.moved(course, SAME_NM));
    let same =
        |other: &NavPoint| other.ident == point.ident && other.at.distance_nm(point.at) < SAME_NM;
    match point.kind {
        PointKind::Airport => {
            let marks = db.airport_marks(corners, TOGETHER);
            let mark = marks.into_iter().find(|mark| same(&mark.point));
            let course = db.airport(&point.ident).as_ref().and_then(main_course);
            let mark = mark.unwrap_or_else(|| unknown(point));
            Known::Airport(Box::new(mark), course)
        }
        PointKind::Vor | PointKind::Ndb => {
            let marks = db.navaid_marks(corners, TOGETHER);
            let mark = marks.into_iter().find(|mark| same(&mark.point));
            Known::Navaid(mark.unwrap_or_else(|| NavaidMark::of(point.clone())).kind)
        }
        _ => Known::Place,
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
