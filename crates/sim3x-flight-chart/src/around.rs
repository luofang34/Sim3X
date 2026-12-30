//! What a database knows around a map, lent as it is drawn.

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{self, Around, NavPoint};
use sim3x_chart::airports::{Runway, RunwayEnd};
use sim3x_chart::airspace::Airspace;
use sim3x_chart::airways::Airway;
use sim3x_chart::points::Points;
use sim3x_chart::surface::Part;

/// The points `around`, with those `stored` by the crew.
#[must_use]
pub fn points_around<'a, S>(around: &'a Around<S>, stored: &'a [NavPoint]) -> Points<'a> {
    Points {
        airports: &around.marks,
        navaids: &around.navaids,
        fixes: &around.fixes,
        stored,
    }
}

/// The legs of the airways `around`.
pub fn airways<S>(around: &Around<S>) -> impl Iterator<Item = Airway<'_>> {
    around.airways.iter().map(|leg| Airway {
        route: &leg.route,
        level: leg.level,
        ends: leg.ends.each_ref().map(|end| end.at),
    })
}

/// The ground of the airports `around`, where it is known.
pub fn grounds<S>(around: &Around<S>) -> impl Iterator<Item = Part<'_, Vec<LatLon>>> {
    around.surface.iter().map(|part| Part {
        kind: part.kind,
        name: &part.name,
        outlines: &part.outlines,
    })
}

/// The runways of the airports `around` that are known whole.
pub fn runways<S>(around: &Around<S>) -> impl Iterator<Item = Runway<'_>> {
    let runways = around.airports.iter().flat_map(|it| &it.runways);
    runways.map(navdata::Runway::lent)
}

/// The airspaces `around`.
pub fn airspaces<S>(around: &Around<S>) -> impl Iterator<Item = Airspace<'_>> {
    around.airspaces.iter().map(airspace)
}

/// `space`, lent as it is drawn.
#[must_use]
pub fn airspace(space: &navdata::Airspace) -> Airspace<'_> {
    Airspace {
        class: space.class,
        floor_ft: space.floor_ft,
        ceiling_ft: space.ceiling_ft,
        outline: &space.outline,
    }
}

/// The ends of the runways of this `airport`, if it is one of those `around` that are known whole.
pub fn runway_ends<'a, S>(
    around: &'a Around<S>,
    airport: Option<&NavPoint>,
) -> impl Iterator<Item = RunwayEnd<'a>> {
    let mut known = around.airports.iter();
    let found = known.find(|known| airport.is_some_and(|it| it.ident == known.point.ident));
    let runways = found.into_iter().flat_map(|airport| &airport.runways);
    runways.flat_map(|runway| runway.lent().ends)
}
