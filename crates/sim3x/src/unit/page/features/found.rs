//! What lies at a place of the map.

use sim_glass::{MapProjection, Point};

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{
    Airspace, AirwayLeg, AirwayLevel, NavPoint, Obstacle, PointKind, SurfacePart,
};
use sim3x_avionics::suite::hazards::{Threat, TrafficTrack};
use sim3x_flight_chart::Wanted as _;

use super::super::super::View;
use super::super::super::act::{Page, Told};
use super::super::super::detail::Shows;
use super::super::super::style::{distance, signed};
use super::super::weather::{self, Pointed};
use super::super::{scale_nm, traffic};
use super::surface;

/// How far from the pointer a symbol still counts as touched, pixels.
const REACH_PX: f32 = 20.0;
/// How far a line does.
const LINE_PX: f32 = 10.0;

/// Something on the map.
#[derive(Debug, Clone)]
pub(super) enum Feature<'a> {
    Point(&'a NavPoint),
    Traffic(&'a TrafficTrack),
    Sky(Box<Pointed<'a>>),
    Obstacle(&'a Obstacle),
    Surface(&'a SurfacePart),
    Airway(&'a AirwayLeg),
    Airspace(&'a Airspace),
}

/// Whether `at` lies inside `outline`.
pub(crate) fn inside(outline: &[LatLon], at: LatLon) -> bool {
    let next = outline.iter().cycle().skip(1);
    outline.iter().zip(next).fold(false, |inside, (a, b)| {
        let spans = (a.lat_deg > at.lat_deg) != (b.lat_deg > at.lat_deg);
        let part = (at.lat_deg - a.lat_deg) / (b.lat_deg - a.lat_deg);
        let crosses = spans && at.lon_deg < a.lon_deg + part * (b.lon_deg - a.lon_deg);
        inside != crosses
    })
}

/// How far `at` is from the line between `ends`.
pub(super) fn from_line(at: Point, [a, b]: [Point; 2]) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length = dx.mul_add(dx, dy * dy).max(f32::EPSILON);
    let along = ((at.x - a.x) * dx + (at.y - a.y) * dy) / length;
    let part = along.clamp(0.0, 1.0);
    (a.x + part * dx - at.x).hypot(a.y + part * dy - at.y)
}

/// Everything at the place `at`, the nearest first.
pub(super) fn found<'a>(view: &View<'a>, map: &MapProjection, at: LatLon) -> Vec<Feature<'a>> {
    let suite = view.suite;
    let around = &view.cache.around;
    let place = |at: LatLon| map.project(at.lat_deg, at.lon_deg);
    let pointer = place(at);
    let apart = |at: LatLon| {
        let place = place(at);
        (place.x - pointer.x).hypot(place.y - pointer.y)
    };
    let close = |at: LatLon| apart(at) < REACH_PX;
    let shown = weather::shown(view, map);
    let sky = weather::pointed(view, map, at, &shown).into_iter();
    let sky = sky.map(|part| Feature::Sky(Box::new(part)));
    // The weather page shows the weather over the waypoints and nothing else.
    if view.state.page == Page::Weather {
        return sky.chain(points(view, apart)).collect();
    }
    let drawn = traffic::is_drawn(suite, scale_nm(map));
    let traffic = suite.hazards.traffic.iter();
    let traffic = traffic.filter(|track| drawn && close(track.traffic.at));
    let obstacles = Shows::on(view, map).obstacles();
    let obstacles = around.obstacles.iter().filter(|o| obstacles && close(o.at));
    let ground = surface::found(view, map, at).into_iter();
    let on_airway = |leg: &&AirwayLeg| {
        let ends = leg.ends.each_ref().map(|end| place(end.at));
        from_line(pointer, ends) < LINE_PX
    };
    let airways = around.airways.iter().filter(on_airway);
    let spaces = around.airspaces.iter().filter(|s| inside(&s.outline, at));
    let mut found: Vec<Feature<'_>> = traffic
        .map(Feature::Traffic)
        .chain(points(view, apart))
        .chain(sky)
        .chain(obstacles.map(Feature::Obstacle))
        .chain(ground.map(Feature::Surface))
        .chain(airways.map(Feature::Airway))
        .chain(spaces.map(Feature::Airspace))
        .collect();
    // Symbols go before what they lie on, the nearest first.
    let off = |feature: &Feature<'_>| match feature.sign() {
        Some(sign) => (sign.x - pointer.x).hypot(sign.y - pointer.y),
        None => feature.at().map_or(f32::INFINITY, apart),
    };
    found.sort_by(|a, b| off(a).total_cmp(&off(b)));
    found
}

/// The points at the pointer, the nearest first and each once.
fn points<'a>(view: &View<'a>, apart: impl Fn(LatLon) -> f32) -> Vec<Feature<'a>> {
    let fms = &view.suite.fms;
    let points = fms
        .plan
        .points()
        .chain(view.cache.around.points_shown())
        .chain(&fms.user_points);
    let mut near: Vec<(&NavPoint, f32)> = points
        .map(|point| (point, apart(point.at)))
        .filter(|(_, px)| *px < REACH_PX)
        .collect();
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut found: Vec<&NavPoint> = Vec::new();
    for (point, _) in near {
        if !found.iter().any(|other| other.ident == point.ident) {
            found.push(point);
        }
    }
    found.into_iter().map(Feature::Point).collect()
}

const fn point_kind(kind: PointKind) -> &'static str {
    match kind {
        PointKind::Airport => "Airport",
        PointKind::Runway => "Runway",
        PointKind::Vor => "VOR",
        PointKind::Ndb => "NDB",
        PointKind::Fix => "Intersection",
        PointKind::VisualPoint => "VRP",
        PointKind::User => "User Waypoint",
        PointKind::City => "City",
        PointKind::Centre => "ATC",
        PointKind::FlightService => "FSS",
    }
}

fn feet(ft: f64, datum: &str) -> String {
    signed(format!("{ft:.0}ft{datum}"))
}

/// How far above or below the aircraft another flies, to the nearest hundred feet.
fn apart_in_height(above_ft: Option<f64>) -> String {
    let Some(hundreds) = above_ft.map(|ft| (ft / 100.0).round() * 100.0) else {
        return "Altitude Unknown".to_owned();
    };
    let side = match hundreds {
        ft if ft > 0.0 => "ft Above",
        ft if ft < 0.0 => "ft Below",
        _ => return "Same Altitude".to_owned(),
    };
    format!("{:.0}{side}", hundreds.abs())
}

/// A limit of an airspace.
fn limit(ft: f64) -> String {
    if ft < 50.0 {
        "SFC".to_owned()
    } else {
        feet(ft, " MSL")
    }
}

impl<'a> Feature<'a> {
    /// The place the pointer stands on for it; none leaves it where it is.
    pub(super) const fn at(&self) -> Option<LatLon> {
        match self {
            Self::Point(point) => Some(point.at),
            Self::Traffic(track) => Some(track.traffic.at),
            Self::Sky(part) => part.at,
            Self::Obstacle(obstacle) => Some(obstacle.at),
            Self::Airway(_) | Self::Airspace(_) | Self::Surface(_) => None,
        }
    }

    /// Where its sign stands on the screen, when that is not the place it is at.
    const fn sign(&self) -> Option<Point> {
        match self {
            Self::Sky(part) => part.sign,
            _ => None,
        }
    }

    /// What it is and its name.
    pub(super) fn named(&self) -> (&'static str, String) {
        match self {
            Self::Point(point) => (point_kind(point.kind), point.ident.to_string()),
            Self::Traffic(track) => ("Traffic", track.traffic.ident.clone()),
            Self::Sky(part) => (part.kind, part.name.clone()),
            Self::Obstacle(_) => ("Obstacle", "Obstacle".to_owned()),
            Self::Surface(part) => surface::named(part),
            Self::Airway(leg) => ("Airway", leg.route.clone()),
            Self::Airspace(space) => ("Airspace", space.name.clone()),
        }
    }

    /// Whether it is an airport of which the database knows that it sells fuel.
    pub(super) fn sells_fuel(&self, view: &View<'_>) -> bool {
        let Self::Point(point) = self else {
            return false;
        };
        let airport = (point.kind == PointKind::Airport).then(|| view.db.airport(&point.ident));
        airport.flatten().and_then(|airport| airport.fuel) == Some(true)
    }

    /// The lines of the box over the map.
    pub(super) fn lines(&self) -> Vec<String> {
        match self {
            Self::Point(point) => {
                let mut lines = vec![point.ident.to_string()];
                if *point.name != *point.ident && !point.name.is_empty() {
                    lines.push(point.name.to_uppercase());
                }
                lines.extend(point.elevation_ft.map(|ft| feet(ft, " MSL")));
                lines
            }
            Self::Sky(part) => vec![part.text.clone()],
            Self::Surface(part) => surface::lines(part),
            Self::Airway(leg) => {
                let mut lines = vec![leg.route.clone()];
                lines.extend(leg.minimum_ft.map(|ft| format!("MEA {}", feet(ft, ""))));
                lines
            }
            Self::Traffic(track) => vec![
                match track.threat {
                    Threat::Alert => "Traffic Alert".to_owned(),
                    _ => "Traffic".to_owned(),
                },
                apart_in_height(track.above_ft),
            ],
            Self::Obstacle(_) | Self::Airspace(_) => {
                let (_, name) = self.named();
                let facts = self.facts().into_iter();
                let facts = facts.map(|(name, value)| format!("{name} {value}"));
                std::iter::once(name).chain(facts).collect()
            }
        }
    }

    fn facts(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::Traffic(track) => {
                let traffic = &track.traffic;
                let above = track.above_ft.map(|ft| signed(format!("{ft:+.0}ft")));
                let mut facts = vec![
                    (
                        "Relative Altitude",
                        above.unwrap_or_else(|| "____ft".to_owned()),
                    ),
                    ("Distance", format!("{}nm", distance(track.distance_nm))),
                    ("Ground Speed", format!("{:.0}kt", traffic.ground_speed_kt)),
                ];
                let climb = signed(format!("{:+.0}fpm", traffic.vs_fpm));
                facts.push(("Vertical Speed", climb));
                facts
            }
            Self::Obstacle(obstacle) => vec![
                ("Top", feet(obstacle.top_msl_ft, " MSL")),
                ("Height", feet(obstacle.height_ft, " AGL")),
                (
                    "Lighting",
                    if obstacle.lighted {
                        "Lighted"
                    } else {
                        "Unlighted"
                    }
                    .to_owned(),
                ),
            ],
            Self::Airway(leg) => {
                let [from, to] = &leg.ends;
                let minimum = leg.minimum_ft.map(|ft| feet(ft, ""));
                vec![
                    ("MEA", minimum.unwrap_or_else(|| "_____ft".to_owned())),
                    (
                        "Distance",
                        format!("{}nm", distance(from.at.distance_nm(to.at))),
                    ),
                ]
            }
            Self::Airspace(space) => vec![
                ("Class", space.class.name().to_owned()),
                ("Ceiling", limit(space.ceiling_ft)),
                ("Floor", limit(space.floor_ft)),
            ],
            Self::Point(_) | Self::Sky(_) | Self::Surface(_) => Vec::new(),
        }
    }

    /// All that is known of it, for its window. A point has a page instead.
    pub(super) fn told(&self) -> Told {
        let (kind, name) = self.named();
        let kind = match self {
            Self::Airway(leg) => match leg.level {
                AirwayLevel::Low => "Low Altitude Airway",
                AirwayLevel::High => "High Altitude Airway",
            },
            _ => kind,
        };
        let text = match self {
            Self::Sky(part) => part.text.clone(),
            Self::Surface(part) => part.note.clone(),
            _ => String::new(),
        };
        let points = match self {
            Self::Airway(leg) => leg.ends.to_vec(),
            _ => Vec::new(),
        };
        Told {
            kind,
            name,
            facts: self.facts(),
            text,
            points,
        }
    }
}
