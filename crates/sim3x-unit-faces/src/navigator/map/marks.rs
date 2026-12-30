//! What lies around on the map: airways, waypoints and airspaces (sec. 8.1.2.2 to 8.1.2.4), and the
//! ground of the airports (sec. 8.7).

use avionics_base::earth::LatLon;
use avionics_base::navdata::{Runway, RunwayEnd, SurfaceKind};
use sim_glass::{Canvas, GlassError, MapProjection, Rect, Rgba8, Theme};
use sim3x_chart::airports::{self, Runways};
use sim3x_chart::airspace::{self, Airspace, Laid, Pale};
use sim3x_chart::airways::{self, Airway};
use sim3x_chart::overlays::{
    self, FuelRings, MetarDot, ObstacleMark, RadarCell, RestrictionArea, TrafficTarget,
};
use sim3x_chart::points::{self, IN_A_SCENE, Points, Strip};
use sim3x_chart::surface::{self, Looks, Part};
use sim3x_chart::symbols::Ground;
use sim3x_chart::{Letters, Room};
use sim3x_navigator::{MapLooks, MapPageView};

use super::{MAP, OnMap, chart, corners, edit, pan};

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

/// The marks on the ground of the airports: letters on dark blue plates, those of the buildings less
/// bright than those of the taxiways (fig. 8-50).
const MARKED: Looks = Looks {
    hot_spots: Some(Rgba8::rgba(196, 60, 200, 72)),
    plates: Some(Rgba8::rgb(36, 45, 94)),
    letters: [Theme::WHITE, Rgba8::rgb(160, 180, 224)],
};

/// What a database knows around a map, of which the unit has left out what it does not show.
pub struct Nearby<'a> {
    /// The waypoints.
    pub points: Points<'a>,
    /// The true course of the longest runway of an airport among them, where its symbol has a
    /// stroke for it.
    pub main_course: &'a dyn Fn(&str) -> Option<f64>,
    /// The ends of the runways whose centre lines are extended.
    pub extended: Vec<RunwayEnd<'a>>,
    /// The runways, where the map shows the ground of the airports.
    pub runways: Vec<Runway<'a>>,
    /// The rest of that ground.
    pub grounds: Vec<Part<'a, Vec<LatLon>>>,
    /// The airspaces.
    pub airspaces: Vec<Airspace<'a>>,
    /// The airways.
    pub airways: Vec<Airway<'a>>,
    /// Point obstacles when enabled.
    pub obstacles: Vec<ObstacleMark>,
    /// Traffic targets when enabled.
    pub traffic: Vec<TrafficTarget>,
    /// Surface METAR flight-category dots when enabled.
    pub metars: Vec<MetarDot>,
    /// Precipitation radar cells when enabled.
    pub radar: Vec<RadarCell>,
    /// Cloud-top forecast cells when enabled.
    pub cloud_tops: Vec<RadarCell>,
    /// Recent lightning strike positions when enabled.
    pub lightning: Vec<LatLon>,
    /// Temporary flight restriction polygons when enabled.
    pub restrictions: Vec<RestrictionArea>,
    /// Fuel endurance and optional reserve rings when enabled.
    pub fuel_rings: Option<FuelRings>,
}

impl Default for Nearby<'_> {
    fn default() -> Self {
        Self {
            points: Points::default(),
            main_course: &|_| None,
            extended: Vec::new(),
            runways: Vec::new(),
            grounds: Vec::new(),
            airspaces: Vec::new(),
            airways: Vec::new(),
            obstacles: Vec::new(),
            traffic: Vec::new(),
            metars: Vec::new(),
            radar: Vec::new(),
            cloud_tops: Vec::new(),
            lightning: Vec::new(),
            restrictions: Vec::new(),
            fuel_rings: None,
        }
    }
}

impl Nearby<'_> {
    /// Whether any taxiway on the ground has its letters.
    pub(super) fn has_taxiway_names(&self) -> bool {
        let mut grounds = self.grounds.iter();
        grounds.any(|part| part.kind == SurfaceKind::TaxiwayName)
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
    let runways = Runways {
        near: near.runways.clone(),
        extended: near.extended.clone(),
        numbered: true,
        range_nm: page.range.nautical_miles(),
    };
    let numbers = airports::number_places(&runways, map);
    let on_ring = chart::on_ring(page, looks, map).into_iter();
    let on_ring =
        on_ring.map(|(at, words)| Rect::centred(at, words.len() as f32 * ON_RING[0], ON_RING[1]));
    let taken = corners::taken(page).chain(on_ring).chain(numbers);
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
            if page.shows.rain() && page.shows.weather().cloud_tops && !near.cloud_tops.is_empty() {
                overlays::cloud_tops(canvas, map, &near.cloud_tops);
            }
            if page.shows.rain() && !near.radar.is_empty() {
                overlays::radar(canvas, map, &near.radar);
            }
            let legs = near.airways.iter().copied();
            airways::airways(canvas, map, legs, (true, GROUND), room);
            airports::diagrams(canvas, map, &runways, GROUND);
            airports::extensions(canvas, map, &runways, MAP);
            surface::surface(canvas, map, &near.grounds, &MARKED, room);
            let variation = |_| looks.variation_deg.unwrap_or_default();
            points::roses(canvas, map, near.points.navaids, variation, (ROSE, GROUND));
            if let Some(moved) = &page.pan {
                pan::beneath(canvas, moved, map);
            }
            if let Some(changed) = &page.edit {
                edit::beneath(canvas, changed, map);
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
            draw_overlays(canvas, page, map, near);
        });
    })
}

/// Draws optional radar, METAR, lightning, TFR, obstacle, fuel-ring, traffic, and legend overlays.
fn draw_overlays(
    canvas: &mut Canvas<'_>,
    page: &MapPageView,
    map: &MapProjection,
    near: &Nearby<'_>,
) {
    let shows = &page.shows;
    if shows.restrictions() && !near.restrictions.is_empty() {
        overlays::restrictions(canvas, map, &near.restrictions);
    }
    if shows.rain() && shows.weather().metar && !near.metars.is_empty() {
        overlays::metars(canvas, map, &near.metars);
    }
    if shows.rain() && shows.weather().lightning && !near.lightning.is_empty() {
        overlays::lightning(canvas, map, &near.lightning);
    }
    if shows.obstacles() && !near.obstacles.is_empty() {
        overlays::obstacles(canvas, map, &near.obstacles);
    }
    if shows.fuel_ring()
        && let Some(rings) = &near.fuel_rings
    {
        overlays::fuel_rings(canvas, map, rings);
    }
    if shows.traffic() && !near.traffic.is_empty() {
        overlays::traffic(canvas, map, &near.traffic);
    }
    overlays::legend(canvas, MAP, shows.terrain(), shows.topo_scale());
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
