//! The map from above.

use std::collections::BTreeMap;

use sim_glass::{
    MapContent, MapDetail, MapProjection, MapView, Point, Rect, Rgba8, TopDownView, UnitFrame, pt,
};
use sim_glass_maps::ground_colours;
use sim3x_avionics::Command;
use sim3x_avionics::command::Setting;
use sim3x_avionics::demo::{FIELD, Flier, World, point};
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{Obstacle, PointKind};
use sim3x_avionics::sensed::{Sensed, Traffic};
use sim3x_avionics::suite::fms::{PlanCommand, PlanEdit, Stroke};
use sim3x_avionics::suite::hazards::Threat;
use sim3x_avionics::suite::settings::{ColourMode, DisplaySetup, MapSetup, MapType, Shown};

use super::{Display, NEAR_PX, Picture, Printed, shaded};

/// The buttons and signs along the head of a map, pixels.
pub(super) const HEAD_PX: f32 = 104.0;
/// What covers the ground of a map near the aircraft's height and above it.
const NEAR_AND_ABOVE: [Rgba8; 2] = [Rgba8::rgb(232, 204, 0), Rgba8::rgb(238, 28, 28)];
/// What lies over ground whose height is not known.
const UNKNOWN: Rgba8 = Rgba8::rgba(80, 32, 96, 200);
/// How far from its place the parts of a thing with its letters are, and how far from the
/// middle of a line its edges.
const THING_PX: f32 = 38.0;
const LEG_PX: f32 = 8.0;
/// What the legs are called here.
const ROUTE: &str = "the route";
/// The same for a leg, for the light core of the one being flown lies beneath two pixels of
/// magenta more.
pub(super) const CORE_PX: i32 = 5;
/// Pixels of one thing that may be lost: at the tips of arrowheads and of letters the body
/// begins farther within the edge.
pub(super) const TIPS: usize = 8;
/// Where the aircraft flies, from the airport of the country, and how high: low over a plateau,
/// so that its map shows what is on the ground too.
const AWAY: (f64, f64) = (90.0, 40.0);
const HIGH_FT: f64 = 3_000.0;
const PLATEAU_FT: f64 = 2_500.0;

/// The points of the plan, one of each kind, by their direction and distance from the
/// aircraft. All stand clear of the window of the traffic, whose frame is no part of them.
const PLAN: [(&str, PointKind, f64, f64); 5] = [
    ("SAND", PointKind::Fix, 250.0, 11.0),
    ("OAK", PointKind::Vor, 215.0, 6.3),
    ("VPBAY", PointKind::VisualPoint, 125.0, 11.0),
    ("CAMP", PointKind::User, 70.0, 10.0),
    ("KNEW", PointKind::Airport, 15.0, 8.0),
];
/// Obstacles by direction, distance, top and height, feet: two of no concern, two not far
/// below the aircraft and one at its height, low and tall, with lights and without.
const MASTS: [(&str, f64, f64, f64, f64); 5] = [
    ("low mast", 290.0, 11.0, 700.0, 400.0),
    ("tall mast", 310.0, 7.0, 1_500.0, 1_200.0),
    ("low yellow mast", 165.0, 13.0, 2_500.0, 600.0),
    ("tall yellow mast", 150.0, 16.0, 2_600.0, 1_700.0),
    ("red mast", 95.0, 11.8, 3_100.0, 1_900.0),
];
/// Traffic by direction, distance, height above the aircraft and speed.
const TRAFFIC: [(&str, f64, f64, f64, f64); 5] = [
    ("ALERT", 358.0, 3.2, 200.0, 500.0),
    ("NEAR", 230.0, 4.0, 700.0, 90.0),
    ("OTHER", 270.0, 6.0, -1_900.0, 90.0),
    ("GROUND", 165.0, 3.0, -480.0, 20.0),
    ("CAR", 120.0, 5.0, -480.0, 20.0),
];

/// A sign must not change its look while it moves, so the traffic is seen in as many places
/// within one pixel. From one to the next it goes this way by so many nautical miles, which
/// is a tenth of a pixel across and down.
const STEPS: usize = 10;
const STEP: (f64, f64) = (135.0, 0.00683);

/// What shows less on some ground in the guide's own colours.
const LESS: [(&str, Printed); 5] = [
    (
        "red mast",
        Printed {
            colours: [[237, 32, 36], [2, 39, 44]],
            page: 219,
        },
    ),
    (
        "GROUND",
        Printed {
            colours: [[140, 85, 33], [0, 0, 0]],
            page: 241,
        },
    ),
    (
        "CAR",
        Printed {
            colours: [[140, 85, 33], [0, 0, 0]],
            page: 241,
        },
    ),
    (
        "KNEW",
        Printed {
            colours: [[156, 112, 176], [38, 42, 42]],
            page: 405,
        },
    ),
    // This one has no edge.
    (
        "VPBAY",
        Printed {
            colours: [[247, 147, 32], [247, 147, 32]],
            page: 406,
        },
    ),
];

fn aircraft() -> LatLon {
    FIELD.moved(AWAY.0, AWAY.1)
}

/// The place of traffic after so many steps, seen from `here`.
fn flown_to(here: LatLon, course: f64, nm: f64, step: usize) -> LatLon {
    let (toward, by) = STEP;
    here.moved(course, nm).moved(toward, by * step as f64)
}

fn traffic<const STEP: usize>(sensed: &mut Sensed) {
    let Some(fix) = sensed.gps else { return };
    let tracks = TRAFFIC.map(|(ident, course, nm, above_ft, knots)| Traffic {
        ident: ident.to_owned(),
        at: flown_to(fix.at, course, nm, STEP),
        altitude_ft: Some(fix.altitude_ft + above_ft),
        vs_fpm: 900.0,
        track_deg: Some(170.0),
        ground_speed_kt: knots,
        on_ground: ident == "GROUND",
        vehicle: ident == "CAR",
        ..Traffic::default()
    });
    sensed.traffic = Some(tracks.to_vec());
}

/// The traffic after each of the steps.
const FLOWN: [fn(&mut Sensed); STEPS] = [
    traffic::<0>,
    traffic::<1>,
    traffic::<2>,
    traffic::<3>,
    traffic::<4>,
    traffic::<5>,
    traffic::<6>,
    traffic::<7>,
    traffic::<8>,
    traffic::<9>,
];

/// An aircraft with a plan, obstacles and traffic about it, and nothing else on its map.
fn flier() -> Flier {
    let (course, nm) = AWAY;
    let mut flier = Flier::at(course, nm, 40.0);
    let here = aircraft();
    let points = PLAN.map(|(ident, kind, course, nm)| {
        let mut point = point(ident, kind, 0.0, 0.0);
        point.at = here.moved(course, nm);
        point
    });
    flier.world = World {
        more: points.to_vec(),
        obstacles: MASTS
            .iter()
            .enumerate()
            .map(|(index, (_, course, nm, top_msl_ft, height_ft))| Obstacle {
                at: here.moved(*course, *nm),
                top_msl_ft: *top_msl_ft,
                height_ft: *height_ft,
                lighted: index % 2 == 1 || index == 4,
            })
            .collect(),
        ridge_ft: PLATEAU_FT,
        ..World::default()
    };
    flier.altitude_ft = HIGH_FT;
    for (index, point) in points.into_iter().enumerate() {
        let insert = PlanCommand::Edit(PlanEdit::Insert(index, Box::new(point)));
        flier.send(Command::Plan(insert));
    }
    flier.send(Command::Plan(PlanCommand::ActivateLeg(2)));
    flier
}

/// A map with nothing on it but what is flown by.
fn setup() -> MapSetup {
    let mut setup = MapSetup {
        fuel_range: false,
        compass_arc: false,
        altitude_arc: false,
        track_log: false,
        ..MapSetup::default()
    };
    setup.layers.weather = false;
    setup.layers.obstacles = true;
    setup.layers.traffic = true;
    (setup.traffic.labels, setup.traffic.idents) = (Shown::On, Shown::On);
    setup.airports.runway_extensions = Shown::Off;
    setup.navaids.vors = Shown::Off;
    setup
}

/// All that must be there on `map`, and where, after so many steps of the traffic.
fn things(map: &MapProjection, step: usize) -> Vec<(&'static str, Point)> {
    let here = aircraft();
    let plan = PLAN
        .iter()
        .map(|(name, _, course, nm)| (*name, here.moved(*course, *nm)));
    let masts = MASTS
        .iter()
        .map(|(name, course, nm, ..)| (*name, here.moved(*course, *nm)));
    let traffic = TRAFFIC
        .iter()
        .map(|(name, course, nm, ..)| (*name, flown_to(here, *course, *nm, step)));
    let all = plan.chain(masts).chain(traffic);
    let all = all.chain([("the aircraft", here)]);
    all.map(|(name, at)| (name, map.project(at.lat_deg, at.lon_deg)))
        .collect()
}

/// Something is drawn close to `at`.
fn has_something(picture: &Picture, at: Point) -> bool {
    let [x, y] = [at.x, at.y].map(|v| v as i32);
    let around = (-6..=6).flat_map(|dy| (-6..=6).map(move |dx| [x + dx, y + dy]));
    around.into_iter().any(|at| picture.drawn(at))
}

/// Places along the strokes of the plan that are `wanted`, a tenth of a mile apart: a line
/// turns before the point where two legs meet.
pub(super) fn route(
    flier: &Flier,
    map: &MapProjection,
    wanted: impl Fn(&Stroke) -> bool,
) -> Vec<Point> {
    let lines = flier.suite.plan_lines();
    let strokes = lines.iter().flat_map(|line| &line.strokes);
    let strokes = strokes.filter(|stroke| wanted(stroke));
    let pieces = strokes.flat_map(|stroke| &stroke.pieces);
    let places = pieces.flat_map(|piece| {
        let steps = (piece.length_nm() * 10.0).ceil();
        (0..=steps as u32).map(move |step| {
            let at = piece.place(piece.length_nm() * f64::from(step) / steps.max(1.0));
            map.project(at.lat_deg, at.lon_deg)
        })
    });
    places.collect()
}

/// `at` lies closer than `px` to a place of the `route`.
pub(super) fn is_of(route: &[Point], at: Point, px: f32) -> bool {
    let away = |place: &Point| (place.x - at.x).hypot(place.y - at.y);
    route.iter().any(|place| away(place) < px)
}

/// What `at` belongs to: a line of the plan, or the thing nearest to it.
fn owner(at: Point, route: &[Point], things: &[(&'static str, Point)]) -> Option<&'static str> {
    if is_of(route, at, LEG_PX) {
        return Some(ROUTE);
    }
    let far = |thing: &Point| (thing.x - at.x).hypot(thing.y - at.y);
    let nearest = things.iter().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)));
    let nearest = nearest.filter(|nearest| far(&nearest.1) < THING_PX);
    nearest.map(|thing| thing.0)
}

/// Every colour that what is flown by can lie on, on a map with this ground.
pub(super) fn grounds(detail: &MapDetail) -> Vec<Rgba8> {
    let bare = ground_colours(detail);
    let unknown = bare.iter().map(|under| shaded(*under, UNKNOWN));
    let unknown: Vec<_> = unknown.collect();
    [bare, unknown, NEAR_AND_ABOVE.to_vec()].concat()
}

/// How the ground of a map can be set up.
pub(super) fn looks() -> Vec<(String, MapSetup, ColourMode)> {
    let mut looks = Vec::new();
    for colours in [ColourMode::Day, ColourMode::Night] {
        for topography in [true, false] {
            let mut setup = setup();
            setup.layers.topography = topography;
            let name = format!("{colours:?}, topography {topography}");
            looks.push((name, setup, colours));
        }
    }
    let mut white = setup();
    white.map_type = MapType::Ifr;
    looks.push(("white".to_owned(), white, ColourMode::Day));
    looks
}

/// What `display` draws with its map set up like `setup`, in these colours.
fn frame(display: &mut Display, setup: MapSetup, map_colours: ColourMode) -> UnitFrame {
    let colours = DisplaySetup {
        map_colours,
        ..display.flier.suite.settings.display
    };
    for setting in [Setting::Map(setup), Setting::Display(colours)] {
        display.flier.send(Command::Set(setting));
    }
    let frame = display.frame(aircraft());
    let threats = display.flier.suite.hazards.traffic.iter();
    let threats: Vec<_> = threats.map(|track| track.threat).collect();
    use Threat::{Alert, Ground, Near, Other};
    assert_eq!(threats, [Alert, Near, Other, Ground, Ground]);
    frame
}

/// The map of `frame` from above.
pub(super) fn map_of(frame: &UnitFrame) -> (&MapView, &TopDownView) {
    let maps = frame.maps().filter_map(|map| match &map.content {
        MapContent::TopDown(above) => Some((map, above)),
        _ => None,
    });
    let [map] = maps.collect::<Vec<_>>()[..] else {
        panic!("one map from above");
    };
    map
}

/// What of the `things` and of the `route` does not show in `picture`, and how many of its
/// pixels.
fn lost(
    picture: &Picture,
    area: Rect,
    (route, things): (&[Point], &[(&'static str, Point)]),
) -> Vec<(&'static str, usize)> {
    let mut counts: BTreeMap<_, usize> = BTreeMap::new();
    for (near, of_route) in [(NEAR_PX, false), (CORE_PX, true)] {
        let lost = picture.lost(area, near).into_iter();
        let owners = lost.filter_map(|[x, y]| owner(pt(x as f32, y as f32), route, things));
        let owners = owners.filter(|owner| (*owner == ROUTE) == of_route);
        owners.for_each(|owner| *counts.entry(owner).or_default() += 1);
    }
    counts.retain(|_, pixels| *pixels > TIPS);
    counts.into_iter().collect()
}

#[test]
fn the_traffic_goes_through_one_pixel() {
    let mut display = Display::new(flier());
    display.flier.fault = FLOWN[0];
    let frame = frame(&mut display, setup(), ColourMode::Day);
    let (_, above) = map_of(&frame);
    let from = things(&above.projection, 0);
    for step in 0..STEPS {
        let to = things(&above.projection, step);
        for ((name, from), (_, to)) in from.iter().zip(&to) {
            let gone = [to.x - from.x, to.y - from.y];
            let flies = TRAFFIC.iter().any(|(ident, ..)| ident == name);
            let far = if flies {
                step as f32 / STEPS as f32
            } else {
                0.0
            };
            let off = gone.map(|gone| (gone.abs() - far).abs());
            assert!(
                off.iter().all(|off| *off < 0.02),
                "{name}, {step}: {gone:?}"
            );
        }
    }
}

#[test]
fn what_is_flown_by_shows_on_every_ground_of_a_map() {
    let mut display = Display::new(flier());
    let mut failures = Vec::new();
    let mut needed = [false; LESS.len()];
    let looks = looks();
    let all = looks
        .iter()
        .flat_map(|look| (0..STEPS).map(move |step| (look, step)));
    for ((look, setup, colours), step) in all {
        display.flier.fault = FLOWN[step];
        let frame = frame(&mut display, *setup, *colours);
        let (map, above) = map_of(&frame);
        let area = map.rect.inset(2.0).split_top(HEAD_PX).1;
        let things = things(&above.projection, step);
        let route = route(&display.flier, &above.projection, |_| true);
        for ground in grounds(&above.detail) {
            let picture = display.picture(&frame, map, ground);
            for (name, at) in &things {
                assert!(area.inset(20.0).contains(*at), "{name} is on the map");
                assert!(has_something(&picture, *at), "{name} is drawn");
            }
            for (name, pixels) in lost(&picture, area, (&route, &things)) {
                let printed = LESS.iter().position(|(thing, printed)| {
                    *thing == name && printed.is_lost_on(picture.ground)
                });
                match printed {
                    Some(index) => needed[index] = true,
                    None => failures.push(format!(
                        "{look}, step {step}, {ground:?}: {pixels} of {name}"
                    )),
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    for ((name, printed), needed) in LESS.iter().zip(needed) {
        let page = printed.page;
        assert!(needed, "{name} shows everywhere, unlike on p. {page}");
    }
}
