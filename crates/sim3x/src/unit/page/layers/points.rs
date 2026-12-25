//! The points of a map with their names, and the flight plan.

use sim_glass::{
    Canvas, Faces, GlassError, MapProjection, PageCaps, Point, Rect, Rgba8, Theme, polar, pt,
};

use sim3x_avionics::Suite;
use sim3x_avionics::earth::{LatLon, METRES_PER_NM};
use sim3x_avionics::navdata::{Airport, AirportMark, NavDb, NavPoint, NavaidKind, PointKind};

use super::super::super::View;
use super::super::super::detail::Shows;
use super::super::super::painter::Painter;
use super::super::super::style::{bold, plain};
use super::super::super::symbols::{self, Ground};
use super::names::{self, Name};
use super::route::route;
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
const IN_A_SCENE: usize = 40;

/// Radius of the spot where only the crew ends a leg, pixels.
const OPEN_END_PX: f32 = 2.0;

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
    /// Of an airport.
    Airport(&'a AirportMark),
    /// None, where the runways of an airport are drawn in place of it.
    Runways,
    /// Of a navaid.
    Navaid(NavaidKind),
    /// Of any other place.
    Place(&'a NavPoint),
}

/// A point where it is drawn.
#[derive(Debug, Clone, Copy)]
struct Placed<'a> {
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
        Mark::Airport(_) | Mark::Runways => names::AIRPORT_GAP,
        _ => 2.5 + cap / 2.0,
    };
    pt(at.x, at.y - half - gap)
}

impl Placed<'_> {
    fn draw(&self, c: &mut Canvas<'_>, ground: Ground) {
        let Self { at, half, .. } = *self;
        match self.mark {
            Mark::Airport(mark) => symbols::airport(c, at, half, mark, ground),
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
/// at each thirty by its magnetic north.
fn rose(c: &mut Canvas<'_>, map: &MapProjection, (at, db): (LatLon, &dyn NavDb), ground: Ground) {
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
    let north = db.variation_deg(at);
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

/// Whether the runways of the airport `ident` can be drawn in place of its symbol.
fn has_runways(airports: &[Airport], ident: &str) -> bool {
    let airport = airports.iter().find(|a| a.point.ident == ident);
    airport.is_some_and(|airport| !airport.runways.is_empty())
}

/// The airports, navaids, fixes and stored waypoints where they stand on `map`, the airports
/// with the names `room` has. None stands on another, or on a point of the plan, which
/// letters its own.
fn placed<'a>(view: &View<'a>, map: &MapProjection, room: &'a Room) -> Vec<Placed<'a>> {
    let shows = Shows::on(view, map);
    let around = &view.cache.around;
    let airports = around.marks.iter().map(|mark| {
        let ident = &mark.point.ident;
        let drawn = shows.pavement() && has_runways(&around.airports, ident);
        let symbol = if drawn {
            Mark::Runways
        } else {
            Mark::Airport(mark)
        };
        let looks = (symbol, AIRPORT_PX, names::airport_cap(mark));
        (&mark.point, looks, room.name(ident))
    });
    let navaids = around.navaids.iter().map(|mark| {
        let looks = (Mark::Navaid(mark.kind), NAVAID_PX, names::NAVAID_CAP);
        (&mark.point, looks, None)
    });
    let users = view.suite.fms.user_points.iter();
    let users = users.filter(|_| shows.place(PointKind::User));
    let places = around.fixes.iter().chain(users).map(|point| {
        let half = if point.kind == PointKind::Fix {
            FIX_PX
        } else {
            NAVAID_PX
        };
        (point, (Mark::Place(point), half, names::PLACE_CAP), None)
    });
    let changed = view.state.draft.iter();
    let changed = changed.flat_map(|draft| draft.plan.points());
    let planned = drawn_with_the_plan(view.suite).map(|(_, planned)| planned);
    let planned = planned.chain(changed).map(|planned| planned.at);
    let mut taken: Vec<Rect> = planned
        .map(|at| map.project(at.lat_deg, at.lon_deg))
        .map(|at| Rect::centred(at, names::wide("", 0.0), 20.0))
        .collect();
    let mut stand = Vec::new();
    for (point, (mark, half, cap), name) in airports.chain(navaids).chain(places) {
        let at = map.project(point.at.lat_deg, point.at.lon_deg);
        let cap = names::chosen(&shows, point.kind, cap);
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

/// The compass roses round the navaids that bearings are taken from.
fn roses(c: &mut Canvas<'_>, view: &View<'_>, map: &MapProjection, ground: Ground) {
    let navaids = view.cache.around.navaids.iter();
    for mark in navaids.filter(|mark| has_rose(mark.kind)) {
        rose(c, map, (mark.point.at, view.db), ground);
    }
}

/// The points of a map, in as many scenes as they need.
pub(crate) fn points(
    p: &mut Painter<'_>,
    view: &View<'_>,
    map: &MapProjection,
    room: &Room,
) -> Result<(), GlassError> {
    let ground = Shows::on(view, map).ground();
    let clip = map.rect;
    p.scene(|ui| ui.clip(clip, |ui| roses(ui.canvas, view, map, ground)))?;
    for part in placed(view, map, room).chunks(IN_A_SCENE) {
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
    let suite = view.suite;
    let place = |at: LatLon| map.project(at.lat_deg, at.lon_deg);
    let ground = Shows::on(view, map).ground();
    for (at, plate, lit) in route(c, view, map) {
        if map.rect.inset(4.0).contains(at) {
            c.disc(at, OPEN_END_PX, Theme::WHITE);
            let above = at.y - OPEN_END_PX - 3.0 - PLATE_TALL / 2.0;
            plan_name(c, pt(at.x, above), plate, lit);
        }
    }
    for (lit, planned) in drawn_with_the_plan(suite) {
        let at = place(planned.at);
        if !map.rect.inset(4.0).contains(at) {
            continue;
        }
        symbols::known(c, view.db, (at, PLANNED_PX), planned, ground);
        let above = plan_plate(at, &planned.ident, None).centre();
        if let Some(middle) = room.identifier(at, above) {
            plan_name(c, middle, &planned.ident, lit);
        }
    }
}

/// The symbol of a point of a plan at `at`, with its name on a plate.
pub(crate) fn planned(
    c: &mut Canvas<'_>,
    db: &dyn NavDb,
    (at, point): (Point, &NavPoint),
    active: bool,
    ground: Ground,
) {
    symbols::known(c, db, (at, PLANNED_PX), point, ground);
    let above = plan_plate(at, &point.ident, None).centre();
    plan_name(c, above, &point.ident, active);
}

/// The points of the plan, and the one flown direct to that is not in it. Whether each is
/// that of the leg being flown.
fn drawn_with_the_plan(suite: &Suite) -> impl Iterator<Item = (bool, &NavPoint)> {
    let fms = &suite.fms;
    let flown = fms.leg.as_ref().and_then(|leg| leg.to.point());
    let direct = flown.filter(|_| fms.active_index().is_none());
    let points = fms.plan.points().chain(direct);
    points.map(move |point| {
        let is_flown = |flown: &NavPoint| flown.ident == point.ident && flown.at == point.at;
        (flown.is_some_and(is_flown), point)
    })
}
