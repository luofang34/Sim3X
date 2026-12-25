//! Where the aircraft has been, where it is heading, and the circles the pilot is warned
//! of entering.

use sim_glass::{Canvas, MapProjection, Point, Rgba8, Theme, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::suite::logs::trail::Trail;
use sim3x_avionics::suite::settings::{TrackColour, TrackVector};

use super::super::super::View;
use super::super::super::detail::Shows;
use super::super::super::symbols;
use super::super::chart_frame::{Pattern, patterned};
use super::{may_show, traced};

/// Points of one line. A line goes on where the one before it ended.
const LINE_POINTS: usize = 256;
/// Points of all the tracks that one scene has room for.
const TRACK_POINTS: usize = 3_000;
/// What was flown is drawn in its colour and in black by turns.
const BY_TURNS: Pattern = Pattern {
    mark: 4.0,
    step: 8.0,
};
/// How wide it is, pixels.
const FLOWN_WIDE: f32 = 2.6;
/// The marks one scene has room for: what is longer is drawn in its colour alone.
const MARKS: usize = 1_600;
/// Ticks nearer than this together would be a solid bar, pixels.
const TICK_PX: f32 = 4.0;
/// Half the length of a tick, pixels.
const TICK_HALF: f32 = 5.0;
/// The ring of a proximity waypoint.
const PROXIMITY: Rgba8 = Rgba8::rgb(255, 40, 40);

fn colour(track: TrackColour) -> Rgba8 {
    let [red, green, blue] = track.rgb();
    Rgba8::rgb(red, green, blue)
}

/// Draws a chain of lines, however many it has.
fn solid(c: &mut Canvas<'_>, points: &[Point], ink: Rgba8) {
    let mut from = points;
    while from.len() > 1 {
        let (line, _) = from.split_at(from.len().min(LINE_POINTS));
        c.path(line, FLOWN_WIDE, ink);
        from = from.get(line.len() - 1..).unwrap_or_default();
    }
}

/// Draws where something flew, with as many marks as `marks` has left.
fn was_flown(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    points: &[Point],
    ink: Rgba8,
    marks: &mut usize,
) {
    let long = super::super::chart_frame::visible_length(map.rect, points);
    let wanted = (long / BY_TURNS.step).ceil() as usize;
    let Some(left) = marks.checked_sub(wanted) else {
        solid(c, points, ink);
        return;
    };
    *marks = left;
    solid(c, points, Theme::BLACK);
    patterned(c, map.rect, points, BY_TURNS, FLOWN_WIDE, ink);
}

/// Draws a chain of places. Returns how many points it took.
fn path(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    trail: &Trail,
    ink: Rgba8,
    (room, marks): (usize, &mut usize),
) -> usize {
    let every = trail.len().div_ceil(room.max(1)).max(1);
    let places: Vec<LatLon> = trail
        .points()
        .enumerate()
        .filter(|(index, _)| index.is_multiple_of(every) || index + 1 == trail.len())
        .map(|(_, point)| point.at)
        .collect();
    let points = traced(map, &places);
    if points.len() < 2 || !may_show(&points, map.rect) {
        return 0;
    }
    was_flown(c, map, &points, ink, marks);
    points.len()
}

/// The path of a flight, and a pin at each end of it.
pub(crate) fn flight(c: &mut Canvas<'_>, map: &MapProjection, trail: &Trail) {
    let places: Vec<LatLon> = trail.points().map(|point| point.at).collect();
    let mut marks = MARKS;
    was_flown(c, map, &traced(map, &places), Theme::WHITE, &mut marks);
    for at in [places.first(), places.last()].into_iter().flatten() {
        pin(c, map.project(at.lat_deg, at.lon_deg));
    }
}

/// A pin that is stuck into the map `at` its point and leans to the upper right.
fn pin(c: &mut Canvas<'_>, at: Point) {
    const BLUE: Rgba8 = Rgba8::rgb(26, 140, 214);
    const LIT: Rgba8 = Rgba8::rgb(128, 208, 248);
    // Along the pin from its point, and across it.
    let place = |[along, across]: [f32; 2]| {
        let [x, y] = [0.79, -0.61];
        pt(at.x + along * x - across * y, at.y + along * y + across * x)
    };
    let half = [
        [8.5, 6.5],
        [11.5, 6.8],
        [14.5, 4.4],
        [20.0, 4.8],
        [22.0, 7.8],
        [25.5, 7.4],
        [28.0, 4.0],
    ];
    let back = half.iter().rev().map(|[along, across]| [*along, -across]);
    let body: Vec<Point> = half.iter().copied().chain(back).map(place).collect();
    let needle = [[0.0, 0.0], [9.0, 0.0]].map(place);
    c.path(&needle, 4.0, Theme::WHITE);
    c.path(&needle, 1.6, Rgba8::rgb(110, 116, 122));
    c.edged_polygon(&body, BLUE, 1.6, Theme::WHITE);
    for lit in [[[14.0, -1.5], [20.5, -1.7]], [[22.5, -4.5], [26.0, -3.5]]] {
        c.path(&lit.map(place), 2.6, LIT);
    }
}

/// The tracks that are set to show: the saved ones beneath the active one.
pub(crate) fn tracks(c: &mut Canvas<'_>, suite: &Suite, map: &MapProjection) {
    let log = &suite.logs.track;
    let mut room = TRACK_POINTS;
    let mut marks = MARKS;
    let saved = log.saved.iter().filter(|track| track.shown);
    let active = suite.settings.map.track_log;
    let active = active.then_some((&log.active, suite.settings.track.colour));
    let all = saved
        .map(|track| (&track.trail, track.colour))
        .chain(active);
    let share = TRACK_POINTS / all.clone().count().max(1);
    for (trail, ink) in all {
        let taken = path(c, map, trail, colour(ink), (share.min(room), &mut marks));
        room = room.saturating_sub(taken);
    }
    // The last place recorded can lie far behind on a straight track.
    let last = log.active.points().last().filter(|_| active.is_some());
    if let Some((last, fix)) = last.zip(suite.sensed.gps) {
        let ends = [last.at, fix.at].map(|at| map.project(at.lat_deg, at.lon_deg));
        if may_show(&ends, map.rect) {
            let ink = colour(suite.settings.track.colour);
            was_flown(c, map, &ends, ink, &mut marks);
        }
    }
}

/// The line ahead of the aircraft, with a tick at each whole minute or mile.
pub(crate) fn vector(c: &mut Canvas<'_>, suite: &Suite, map: &MapProjection) {
    let Some(fix) = suite.sensed.gps.filter(|fix| fix.ground_speed_kt > 30.0) else {
        return;
    };
    let mile_a_minute = fix.ground_speed_kt / 60.0;
    let (long_nm, tick_nm) = match suite.settings.track.vector {
        TrackVector::Off => return,
        TrackVector::Distance(nm) => (nm, 1.0),
        TrackVector::Time(seconds) => (f64::from(seconds) / 60.0 * mile_a_minute, mile_a_minute),
    };
    let ahead = |nm: f64| {
        let at = fix.at.moved(fix.track_deg, nm);
        map.project(at.lat_deg, at.lon_deg)
    };
    let (start, end) = (ahead(0.0), ahead(long_nm));
    symbols::line(c, [start, end], 2.0, Theme::CYAN);
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let length = dx.hypot(dy);
    let apart = length * (tick_nm / long_nm) as f32;
    if apart < TICK_PX {
        return;
    }
    let across = pt(-dy / length * TICK_HALF, dx / length * TICK_HALF);
    // A length of just so many ticks may come out a hair shorter.
    let ticks = (long_nm / tick_nm + 1e-6).floor() as usize;
    for tick in (1..=ticks).map(|index| ahead(index as f64 * tick_nm)) {
        let side = |by: f32| pt(tick.x + across.x * by, tick.y + across.y * by);
        symbols::line(c, [side(-1.0), side(1.0)], 2.0, Theme::CYAN);
    }
}

/// The circles around the proximity waypoints. They show whether or not they alarm.
pub(crate) fn proximity(c: &mut Canvas<'_>, view: &View<'_>, map: &MapProjection) {
    let shown = Shows::on(view, map).proximity();
    for kept in view.suite.proximity.points.iter().filter(|_| shown) {
        let at = kept.point.at;
        let rim = at.moved(0.0, kept.radius_nm);
        let [centre, rim] = [at, rim].map(|at| map.project(at.lat_deg, at.lon_deg));
        let radius = (rim.x - centre.x).hypot(rim.y - centre.y);
        let corners = [-radius, radius].map(|by| Point {
            x: centre.x + by,
            y: centre.y + by,
        });
        if !may_show(&corners, map.rect) {
            continue;
        }
        c.ring(centre, radius.max(3.0), 2.0, PROXIMITY);
    }
}
