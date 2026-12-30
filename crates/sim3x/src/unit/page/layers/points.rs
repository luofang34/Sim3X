//! The points of a map with their names, and the flight plan.

use sim_glass::{Canvas, Faces, MapProjection, PageCaps, Point, Rect, Rgba8, Theme, polar, pt};

use avionics_base::earth::{LatLon, METRES_PER_NM};
use avionics_base::navdata::{AirportMark, NavPoint, NavaidKind, NavaidMark, PointKind};

use super::super::super::style::{bold, plain};
use super::super::super::symbols::{self, Ground};
use super::names::{self, Letters, Name};
use super::route::{Leg, route};
use super::{Room, may_show};

/// Half the size of an airport with services, pixels; other symbols go by it.
pub(super) const AIRPORT_PX: f32 = 11.5;
/// Half the size of a navaid.
const NAVAID_PX: f32 = 8.5;
/// Half the size of a fix.
const FIX_PX: f32 = 7.0;
/// Half the size of a point of the plan.
const PLANNED_PX: f32 = 10.5;
/// Height of the plate with the name of a point of the plan.
const PLATE_TALL: f32 = 20.0;
/// Points drawn into one scene: each may have four lines of nine runs, one for its letters
/// and eight for their edge.
pub(crate) const IN_A_SCENE: usize = 40;

/// Radius of the spot where only the crew ends a leg, pixels.
const OPEN_END_PX: f32 = 2.0;

/// The points round a map that have symbols of their own, lent for one picture.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Points<'a> {
    /// The airports.
    pub(crate) airports: &'a [AirportMark],
    /// The navaids.
    pub(crate) navaids: &'a [NavaidMark],
    /// The fixes and the visual reporting points.
    pub(crate) fixes: &'a [NavPoint],
    /// The waypoints that the crew has stored.
    pub(crate) stored: &'a [NavPoint],
}

/// How a map shows the runways of an airport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Strip {
    /// They are drawn to scale, in place of a symbol.
    Drawn,
    /// The symbol has a stroke for the longest of them, whose true course may not be known.
    Stroke(Option<f64>),
}

/// What the name `ident` of a point of the plan covers with its plate, over the symbol at
/// `at`; about as much without the `faces` it is lettered in.
pub(super) fn plan_plate(at: Point, ident: &str, faces: Option<&Faces>) -> Rect {
    let style = bold(PageCaps::SMALL, Theme::WHITE);
    let wide = faces.and_then(|faces| faces.width(style.face, style.size, ident).ok());
    let wide = wide.unwrap_or_else(|| names::wide(ident, PageCaps::SMALL)) + 8.0;
    let middle = pt(at.x, at.y - PLANNED_PX - 3.0 - PLATE_TALL / 2.0);
    Rect::centred(middle, wide, PLATE_TALL)
}

/// The name of a point of the plan on its plate round `middle`: the one flown to magenta on
/// black, the others black on white.
fn plan_name(c: &mut Canvas<'_>, middle: Point, text: &str, active: bool) {
    let (letters, plate, edge) = if active {
        (Theme::MAGENTA, Theme::BLACK, Theme::WHITE)
    } else {
        (Theme::BLACK, Theme::WHITE, Theme::BLACK)
    };
    let style = bold(PageCaps::SMALL, letters);
    let plate_at = Rect::centred(middle, c.width(style, text) + 8.0, PLATE_TALL);
    c.fill(plate_at, plate);
    c.frame(plate_at, 2.0, edge);
    c.text(middle, style, text);
}

/// Letters of the height `cap` that read on the ground of a map: with a dark edge where it
/// is coloured, thin and black where it is white.
fn lettered(c: &mut Canvas<'_>, (at, cap): (Point, f32), text: &str, ground: Ground) {
    match ground {
        Ground::Coloured => {
            symbols::letters(c, at, bold(cap, Theme::WHITE), text);
        }
        Ground::White => c.text(at, plain(cap, Theme::BLACK), text),
    }
}

/// The symbol of a point.
#[derive(Debug, Clone, Copy)]
enum Mark<'a> {
    /// Of an airport, with how the stroke for its runway lies.
    Airport(&'a AirportMark, f32),
    /// None, where the runways of an airport are drawn in place of it.
    Runways,
    /// Of a navaid.
    Navaid(NavaidKind),
    /// Of any other place.
    Place(&'a NavPoint),
}

/// A point where it is drawn.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placed<'a> {
    at: Point,
    /// Half the size of its symbol, pixels.
    half: f32,
    mark: Mark<'a>,
    ident: &'a str,
    /// The height of its identifier.
    cap: f32,
    /// The middle of its identifier; none where something covers it.
    ident_at: Option<Point>,
    name: Option<&'a Name>,
}

/// The middle of the last line over a symbol at `at` of so many pixels from its middle to
/// its edge, in letters of the height `cap`.
fn foot(at: Point, half: f32, mark: Mark<'_>, cap: f32) -> Point {
    let gap = match mark {
        Mark::Airport(..) | Mark::Runways => names::AIRPORT_GAP,
        _ => 2.5 + cap / 2.0,
    };
    pt(at.x, at.y - half - gap)
}

impl Placed<'_> {
    /// Draws its symbol and its letters.
    pub(crate) fn draw(&self, c: &mut Canvas<'_>, ground: Ground) {
        let Self { at, half, .. } = *self;
        match self.mark {
            Mark::Airport(mark, stroke) => symbols::airport(c, (at, half), mark, stroke, ground),
            Mark::Runways => {}
            Mark::Navaid(kind) => symbols::navaid(c, at, half, kind, ground),
            Mark::Place(point) => symbols::place(c, at, half, point, ground),
        }
        if let Some(ident_at) = self.ident_at {
            lettered(c, (ident_at, self.cap), self.ident, ground);
        }
        let Some(name) = self.name else { return };
        let foot = foot(at, half, self.mark, self.cap);
        for (high, line) in name.heights().zip(&name.lines) {
            lettered(c, (pt(foot.x, foot.y - high), name.cap), line, ground);
        }
    }

    /// The room its symbol and its identifier keep from others, as wide as the identifier.
    fn keeps(&self) -> Rect {
        Rect::centred(self.at, names::wide(self.ident, self.cap), 20.0)
    }
}

/// Radius of the compass rose round a station, nautical miles.
const ROSE_NM: f64 = 10.0;

/// Whether bearings are taken from a station of `kind`.
const fn has_rose(kind: NavaidKind) -> bool {
    !matches!(
        kind,
        NavaidKind::Ndb | NavaidKind::Locator | NavaidKind::Dme
    )
}

/// The compass rose round a station at `at`, with a tick at each ten degrees and a long one
/// at each thirty by its magnetic north, which lies as `variation_deg` tells of a place.
fn rose(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    (at, variation_deg): (LatLon, impl Fn(LatLon) -> f64),
    ground: Ground,
) {
    const TEAL: Rgba8 = Rgba8::rgb(44, 146, 150);
    const GREY: Rgba8 = Rgba8::rgb(120, 126, 130);
    /// A smaller circle has no room for its station.
    const LEAST_PX: f32 = 22.0;
    let radius = (ROSE_NM * METRES_PER_NM / map.metres_per_pixel()) as f32;
    let centre = map.project(at.lat_deg, at.lon_deg);
    let corners = [-radius, radius].map(|by| pt(centre.x + by, centre.y + by));
    if radius < LEAST_PX || !may_show(&corners, map.rect) {
        return;
    }
    let ink = match ground {
        Ground::Coloured => TEAL,
        Ground::White => GREY,
    };
    c.ring(centre, radius, 1.0, ink);
    let north = variation_deg(at);
    for step in 0..36_u8 {
        let angle = map.screen_angle(f64::from(step) * 10.0 + north);
        let part = if step % 3 == 0 { 1.0 } else { 0.5 };
        let ends = [radius, radius - (radius * 0.13).min(14.0) * part];
        let [rim, end] = ends.map(|r| polar(centre, r, angle));
        if map.rect.contains(rim) {
            c.line(rim, end, 1.0, ink);
        }
    }
}

/// The points where they stand on `map`, the airports with the names `room` has, and their
/// runways as `strip` says of each. None stands on another, or on one of the `planned` places,
/// which are lettered with the plan.
pub(crate) fn placed<'a>(
    map: &MapProjection,
    points: &Points<'a>,
    (letters, room): (&Letters, &'a Room),
    planned: impl Iterator<Item = LatLon>,
    strip: impl Fn(&str) -> Strip,
) -> Vec<Placed<'a>> {
    let airports = points.airports.iter().map(|mark| {
        let ident = &mark.point.ident;
        let symbol = match strip(ident) {
            Strip::Drawn => Mark::Runways,
            Strip::Stroke(course) => {
                Mark::Airport(mark, symbols::stroke(course, map.screen_angle(0.0)))
            }
        };
        let looks = (symbol, AIRPORT_PX, names::airport_cap(mark));
        (&mark.point, looks, room.name(ident))
    });
    let navaids = points.navaids.iter().map(|mark| {
        let looks = (Mark::Navaid(mark.kind), NAVAID_PX, names::NAVAID_CAP);
        (&mark.point, looks, None)
    });
    let places = points.fixes.iter().chain(points.stored).map(|point| {
        let half = if point.kind == PointKind::Fix {
            FIX_PX
        } else {
            NAVAID_PX
        };
        (point, (Mark::Place(point), half, names::PLACE_CAP), None)
    });
    let mut taken: Vec<Rect> = planned
        .map(|at| map.project(at.lat_deg, at.lon_deg))
        .map(|at| Rect::centred(at, names::wide("", 0.0), 20.0))
        .collect();
    let mut stand = Vec::new();
    for (point, (mark, half, cap), name) in airports.chain(navaids).chain(places) {
        let at = map.project(point.at.lat_deg, point.at.lon_deg);
        let cap = names::chosen(letters, point.kind, cap);
        let foot = foot(at, half, mark, cap);
        let usual = pt(foot.x, foot.y - name.map_or(0.0, Name::high));
        let placed = Placed {
            at,
            half,
            mark,
            ident: &point.ident,
            cap,
            ident_at: room.identifier(at, usual),
            name,
        };
        let keeps = placed.keeps();
        let crowds = |other: &Rect| super::room::overlap(other, &keeps);
        if map.rect.inset(4.0).contains(placed.at) && !taken.iter().any(crowds) {
            taken.push(keeps);
            stand.push(placed);
        }
    }
    stand
}

/// The compass roses round those of the `navaids` that bearings are taken from. The magnetic
/// north of each lies as `variation_deg` tells of its place.
pub(crate) fn roses(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    navaids: &[NavaidMark],
    variation_deg: impl Fn(LatLon) -> f64,
    ground: Ground,
) {
    for mark in navaids.iter().filter(|mark| has_rose(mark.kind)) {
        rose(c, map, (mark.point.at, &variation_deg), ground);
    }
}

/// Where the symbol of a point of a plan is drawn: its middle and half its size, and how true
/// north lies there, radians clockwise from up.
pub(crate) type Placing = ((Point, f32), f32);

/// The flight plan along its `legs`, with the names of its `points`, which are lettered where
/// `room` has a place; with each point comes whether it is the one flown to. What stands at a
/// point is drawn by `symbol`.
pub(crate) fn plan<'a>(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    legs: &[Leg<'_>],
    points: impl Iterator<Item = (bool, &'a NavPoint)>,
    room: &Room,
    symbol: impl Fn(&mut Canvas<'_>, Placing, &NavPoint),
) {
    let place = |at: LatLon| map.project(at.lat_deg, at.lon_deg);
    for (at, plate, lit) in route(c, map, legs) {
        if map.rect.inset(4.0).contains(at) {
            c.disc(at, OPEN_END_PX, Theme::WHITE);
            let above = at.y - OPEN_END_PX - 3.0 - PLATE_TALL / 2.0;
            plan_name(c, pt(at.x, above), plate, lit);
        }
    }
    for (lit, planned) in points {
        let at = place(planned.at);
        if !map.rect.inset(4.0).contains(at) {
            continue;
        }
        symbol(c, ((at, PLANNED_PX), map.screen_angle(0.0)), planned);
        let above = plan_plate(at, &planned.ident, None).centre();
        if let Some(middle) = room.identifier(at, above) {
            plan_name(c, middle, &planned.ident, lit);
        }
    }
}

/// The symbol of a point of a plan on `map`, which `symbol` draws, with its name on a plate.
pub(crate) fn planned(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    point: &NavPoint,
    active: bool,
    symbol: impl Fn(&mut Canvas<'_>, Placing, &NavPoint),
) {
    let at = map.project(point.at.lat_deg, point.at.lon_deg);
    symbol(c, ((at, PLANNED_PX), map.screen_angle(0.0)), point);
    let above = plan_plate(at, &point.ident, None).centre();
    plan_name(c, above, &point.ident, active);
}
