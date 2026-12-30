//! What lies around on the map: airways, waypoints and airspaces (sec. 8.1.2.2 to 8.1.2.4).

use avionics_base::navdata::RunwayEnd;
use sim_glass::{Canvas, GlassError, MapProjection, Rect};
use sim3x_chart::airports::{self, Runways};
use sim3x_chart::airspace::{self, Airspace, Laid, Pale};
use sim3x_chart::airways::{self, Airway};
use sim3x_chart::points::{self, IN_A_SCENE, Points, Strip};
use sim3x_chart::symbols::Ground;
use sim3x_chart::{Letters, Room};
use sim3x_navigator::{MapLooks, MapPageView};

use super::{MAP, OnMap, chart, corners, pan};

/// The radius of the compass rose round a VOR. In fig. 8-1 it does not go by the range.
const ROSE: f32 = 30.0;
/// The ground is that of the engine, with or without the colours of its heights.
const GROUND: Ground = Ground::Coloured;
/// The letters of the points as large as those of the display. That is assumed.
const LETTERS: Letters = Letters {
    ground: GROUND,
    airports: 1.0,
    others: 1.0,
};

/// How much room a letter on the ring round the aircraft takes, with that beside it.
const ON_RING: [f32; 2] = [9.0, 14.0];

/// What a database knows around a map, of which the unit has left out what it does not show.
pub struct Nearby<'a> {
    /// The waypoints.
    pub points: Points<'a>,
    /// The true course of the longest runway of an airport among them, where its symbol has a
    /// stroke for it.
    pub main_course: &'a dyn Fn(&str) -> Option<f64>,
    /// The ends of the runways whose centre lines are extended.
    pub extended: Vec<RunwayEnd<'a>>,
    /// The airspaces.
    pub airspaces: Vec<Airspace<'a>>,
    /// The airways.
    pub airways: Vec<Airway<'a>>,
}

impl Default for Nearby<'_> {
    fn default() -> Self {
        Self {
            points: Points::default(),
            main_course: &|_| None,
            extended: Vec::new(),
            airspaces: Vec::new(),
            airways: Vec::new(),
        }
    }
}

/// Draws a part of the map as a picture of its own: one holds only so much.
pub(super) type Layer<'l> =
    &'l mut dyn FnMut(&mut dyn FnMut(&mut Canvas<'_>)) -> Result<(), GlassError>;

/// Draws it, the airways beneath the waypoints and these beneath the airspaces (table 8-1).
pub(super) fn draw(
    layer: Layer<'_>,
    (page, looks): (&MapPageView, &MapLooks),
    map: &MapProjection,
    on_map: &OnMap<'_>,
) -> Result<(), GlassError> {
    let near = &on_map.near;
    let flown = on_map.points.iter().map(|(_, point)| *point);
    let points = (&near.points, &LETTERS);
    // Names that have a choice of places keep clear of what the unit letters over the map.
    let on_ring = chart::on_ring(page, looks, map).into_iter();
    let on_ring =
        on_ring.map(|(at, words)| Rect::centred(at, words.len() as f32 * ON_RING[0], ON_RING[1]));
    let taken = corners::taken(page).chain(on_ring);
    let room = &mut Room::before_names(map, flown.clone(), points, taken, None);
    let laid = airspaces(page, looks, map, near);
    // Where an airspace begins and ends matters more than the name of a waypoint in it.
    let limits = if page.shows.airspace_limits() {
        airspace::altitude_places(&laid, room)
    } else {
        Vec::new()
    };
    room.name_airports(map, std::iter::empty(), &LETTERS);
    layer(&mut |canvas| {
        canvas.clipped(MAP, |canvas| {
            let legs = near.airways.iter().copied();
            airways::airways(canvas, map, legs, (true, GROUND), room);
            let runways = Runways {
                extended: near.extended.clone(),
                ..Runways::default()
            };
            airports::extensions(canvas, map, &runways, MAP);
            let variation = |_| looks.variation_deg.unwrap_or_default();
            points::roses(canvas, map, near.points.navaids, variation, (ROSE, GROUND));
            if let Some(moved) = &page.pan {
                pan::beneath(canvas, moved, map);
            }
        });
    })?;
    let stroke = |ident: &str| Strip::Stroke((near.main_course)(ident));
    let planned = flown.map(|point| point.at);
    let placed = points::placed(map, &near.points, (&LETTERS, room), planned, stroke);
    for part in placed.chunks(IN_A_SCENE) {
        layer(&mut |canvas| {
            canvas.clipped(MAP, |canvas| {
                for point in part {
                    point.draw(canvas, GROUND);
                }
            });
        })?;
    }
    for part in airspace::in_scenes(&laid) {
        layer(&mut |canvas| {
            canvas.clipped(MAP, |canvas| {
                airspace::draw_airspaces(canvas, map, part, GROUND);
            });
        })?;
    }
    layer(&mut |canvas| {
        canvas.clipped(MAP, |canvas| {
            airspace::airspace_altitudes(canvas, &limits, GROUND);
        });
    })
}

/// The airspaces as they fall on the `map`, those gray that the aircraft is far above or below.
fn airspaces<'a>(
    page: &MapPageView,
    looks: &MapLooks,
    map: &MapProjection,
    near: &Nearby<'a>,
) -> Vec<Laid<'a>> {
    let own_ft = looks.height.map(|height| height.get());
    airspace::airspaces(map, near.airspaces.iter().copied(), |space| {
        let limits = [space.floor_ft, space.ceiling_ft];
        let is_far = own_ft.is_some_and(|own_ft| page.shows.is_far_away(limits, own_ft));
        is_far.then_some(Pale::Gray)
    })
}
