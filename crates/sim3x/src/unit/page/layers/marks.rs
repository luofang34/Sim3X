//! The points of a map, the plan and the runways, as the crew has them set up.

use sim_glass::{Canvas, Faces, GlassError, MapProjection, Rect};

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{NavDb, NavPoint, PointKind, Runway};
use sim3x_chart::airports::{self, Runways};
use sim3x_chart::points::{self, IN_A_SCENE, Points, Strip};
use sim3x_chart::route::ActiveLeg;
use sim3x_chart::{Letters, Room};
use sim3x_flight_chart as flight;
use sim3x_flight_chart::Wanted as _;

use super::super::super::View;
use super::super::super::detail::Shows;
use super::super::super::painter::{Painter, SCREEN};
use super::super::super::symbols::{self, Ground};
use super::super::chart_frame::scale_nm;
use super::super::terrain;

fn letters(shows: &Shows) -> Letters {
    Letters {
        ground: shows.ground(),
        airports: shows.text(PointKind::Airport).factor(),
        others: shows.text(PointKind::Fix).factor(),
    }
}

/// The points round the map, with the `stored` ones of the crew.
fn round<'a>(view: &View<'a>, stored: &'a [NavPoint]) -> Points<'a> {
    let around = &view.cache.around;
    Points {
        airports: &around.marks,
        navaids: &around.navaids,
        fixes: &around.fixes,
        stored,
    }
}

/// The airport the flight leads to, or the nearest.
fn led_to<'a>(view: &View<'a>) -> Option<&'a str> {
    let planned = view.suite.fms.plan.points();
    let direct = view.suite.fms.leg.iter().filter_map(|leg| leg.to.point());
    let mut airports = planned.chain(direct).filter(|point| point.is_airport());
    let nearest = view.suite.nearest_airport.as_ref();
    let point = airports.next_back().or(nearest)?;
    Some(&point.ident)
}

/// The runways near, where the map is close enough. Those of the airport the flight leads to
/// have their centre lines extended.
fn runways<'a>(view: &View<'a>, map: &MapProjection) -> Runways<'a> {
    let shows = Shows::on(view, map);
    let airports = view.cache.around.airports.iter();
    let near = airports.clone().filter(|_| shows.pavement());
    let near = near.flat_map(|airport| &airport.runways);
    let ident = led_to(view).filter(|_| shows.runway_extensions());
    let airport = ident.and_then(|ident| airports.clone().find(|a| a.point.ident == ident));
    let extended = airport.into_iter().flat_map(|airport| &airport.runways);
    Runways {
        near: near.map(Runway::lent).collect(),
        extended: extended.flat_map(|runway| runway.lent().ends).collect(),
        numbered: shows.runway_numbers(),
        range_nm: scale_nm(map),
    }
}

/// The runways of the airports near, to scale, where the map is close enough.
pub(crate) fn diagrams(c: &mut Canvas<'_>, view: &View<'_>, map: &MapProjection) {
    airports::diagrams(c, map, &runways(view, map), Shows::on(view, map).ground());
}

/// The extended centre lines of the runways of the airport the flight leads to, each with
/// its number.
pub(crate) fn extensions(c: &mut Canvas<'_>, view: &View<'_>, map: &MapProjection) {
    airports::extensions(c, map, &runways(view, map), SCREEN);
}

/// What the points on `map` and the names of its airports leave.
pub(crate) fn room(view: &View<'_>, map: &MapProjection) -> Room {
    room_beside(view, map, None)
}

/// The same where the map lies beneath a box that covers a part of it: symbols may stand
/// there, but no lettering. The names of the plan are measured in letters of the faces.
pub(crate) fn room_beside(
    view: &View<'_>,
    map: &MapProjection,
    covered: Option<(Rect, &Faces)>,
) -> Room {
    let mut room = room_before_names(view, map, covered);
    name_airports(&mut room, view, map);
    room
}

/// What the points on `map` leave, their identifiers with them, outside of what is `covered`.
/// The names of the plan have found their places.
pub(crate) fn room_before_names(
    view: &View<'_>,
    map: &MapProjection,
    covered: Option<(Rect, &Faces)>,
) -> Room {
    let shows = Shows::on(view, map);
    let obstacles = view.cache.around.obstacles.iter();
    let obstacles = obstacles.filter(|_| shows.obstacles()).map(|obstacle| {
        let at = map.project(obstacle.at.lat_deg, obstacle.at.lon_deg);
        terrain::obstacle_plate(at, obstacle)
    });
    let numbers = airports::number_places(&runways(view, map), map);
    // A stored waypoint keeps its place where the map is too wide to show it.
    let points = round(view, &view.suite.fms.user_points);
    let flown = flight::points(&view.suite.fms).map(|(_, point)| point);
    let plates = obstacles.chain(numbers);
    Room::before_names(map, flown, (&points, &letters(&shows)), plates, covered)
}

/// Gives the other identifiers that are covered and the names of the airports their places.
pub(crate) fn name_airports(room: &mut Room, view: &View<'_>, map: &MapProjection) {
    let shows = Shows::on(view, map);
    let marks = view.cache.around.marks.iter();
    let named = marks.filter(|mark| shows.airport_name(mark));
    room.name_airports(map, named, &letters(&shows));
}

/// The points of a map, in as many scenes as they need.
pub(crate) fn points(
    p: &mut Painter<'_>,
    view: &View<'_>,
    map: &MapProjection,
    room: &Room,
) -> Result<(), GlassError> {
    let shows = Shows::on(view, map);
    let (ground, clip) = (shows.ground(), map.rect);
    let around = &view.cache.around;
    p.scene(|ui| {
        ui.clip(clip, |ui| {
            let variation = |at: LatLon| view.db.variation_deg(at);
            points::roses(ui.canvas, map, &around.navaids, variation, ground);
        });
    })?;
    let stored: &[NavPoint] = if shows.place(PointKind::User) {
        &view.suite.fms.user_points
    } else {
        &[]
    };
    let strip = |ident: &str| {
        let airport = around.airports.iter().find(|a| a.point.ident == ident);
        let paved = airport.is_some_and(|airport| !airport.runways.is_empty());
        if shows.pavement() && paved {
            Strip::Drawn
        } else {
            Strip::Stroke(around.main_course(ident))
        }
    };
    let changed = view.state.draft.iter();
    let changed = changed.flat_map(|draft| draft.plan.points());
    let planned = flight::points(&view.suite.fms).map(|(_, planned)| planned);
    let planned = planned.chain(changed).map(|planned| planned.at);
    let lettered = (&letters(&shows), room);
    let stand = points::placed(map, &round(view, stored), lettered, planned, strip);
    for part in stand.chunks(IN_A_SCENE) {
        p.scene(|ui| {
            ui.clip(clip, |ui| {
                for point in part {
                    point.draw(ui.canvas, ground);
                }
            });
        })?;
    }
    Ok(())
}

/// The flight plan with the names of its points, which are lettered where `room` has a place.
pub(crate) fn plan(c: &mut Canvas<'_>, view: &View<'_>, map: &MapProjection, room: &Room) {
    let ground = Shows::on(view, map).ground();
    let lines = view.suite.plan_lines();
    let flown = flight::points(&view.suite.fms);
    points::plan(
        c,
        map,
        (&flight::legs(&lines), ActiveLeg::CORED),
        flown,
        room,
        |c, place, point| {
            symbols::known_turned(c, view.db, place, point, ground);
        },
    );
}

/// The symbol of a point of a plan on `map`, with its name on a plate.
pub(crate) fn planned(
    c: &mut Canvas<'_>,
    db: &dyn NavDb,
    (map, point): (&MapProjection, &NavPoint),
    active: bool,
    ground: Ground,
) {
    points::planned(c, map, point, active, |c, place, point| {
        symbols::known_turned(c, db, place, point, ground);
    });
}
