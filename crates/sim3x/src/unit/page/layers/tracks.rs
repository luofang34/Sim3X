//! Where the aircraft has been, where it is heading, and the circles the pilot is warned
//! of entering.

use sim_glass::{Canvas, MapProjection, Point, Rgba8, Theme, pt};

use avionics_base::earth::LatLon;

use super::super::super::symbols;
use super::super::chart_frame::{Pattern, patterned, visible_length};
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

/// Where something flew.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Track<I> {
    /// How many places it has.
    pub(crate) len: usize,
    /// The places, in the order it came to them.
    pub(crate) places: I,
    /// What it is drawn in.
    pub(crate) ink: Rgba8,
}

/// Where the aircraft will be if it goes on as it does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ahead {
    /// Its true track, degrees.
    pub(crate) track_deg: f64,
    /// How far the line goes, nautical miles.
    pub(crate) long_nm: f64,
    /// From one tick on it to the next.
    pub(crate) tick_nm: f64,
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
    let long = visible_length(map.rect, points);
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
    track: Track<impl Iterator<Item = LatLon>>,
    (room, marks): (usize, &mut usize),
) -> usize {
    let Track { len, places, ink } = track;
    let every = len.div_ceil(room.max(1)).max(1);
    let places: Vec<LatLon> = places
        .enumerate()
        .filter(|(index, _)| index.is_multiple_of(every) || index + 1 == len)
        .map(|(_, at)| at)
        .collect();
    let points = traced(map, &places);
    if points.len() < 2 || !may_show(&points, map.rect) {
        return 0;
    }
    was_flown(c, map, &points, ink, marks);
    points.len()
}

/// The path of a flight, and a pin at each end of it.
pub(crate) fn flight(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    places: impl Iterator<Item = LatLon>,
) {
    let places: Vec<LatLon> = places.collect();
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

/// The tracks, the later ones over those before them, and the line from where the last of them
/// ended to where the aircraft is `now`, which can lie far from there on a straight track.
pub(crate) fn tracks<I: Iterator<Item = LatLon>>(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    tracks: Vec<Track<I>>,
    now: Option<([LatLon; 2], Rgba8)>,
) {
    let mut room = TRACK_POINTS;
    let mut marks = MARKS;
    let share = TRACK_POINTS / tracks.len().max(1);
    for track in tracks {
        let taken = path(c, map, track, (share.min(room), &mut marks));
        room = room.saturating_sub(taken);
    }
    if let Some((ends, ink)) = now {
        let ends = ends.map(|at| map.project(at.lat_deg, at.lon_deg));
        if may_show(&ends, map.rect) {
            was_flown(c, map, &ends, ink, &mut marks);
        }
    }
}

/// The aircraft at `at`, its nose toward `nose_deg` true, and beneath it the line `ahead` of it,
/// with a tick at each whole minute or mile.
pub(crate) fn aircraft(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    (at, nose_deg): (LatLon, f64),
    ahead: Option<Ahead>,
) {
    let middle = map.project(at.lat_deg, at.lon_deg);
    if !map.rect.contains(middle) {
        return;
    }
    if let Some(ahead) = ahead {
        vector(c, map, at, ahead);
    }
    symbols::ownship(c, middle, map.screen_angle(nose_deg), 21.0);
}

fn vector(c: &mut Canvas<'_>, map: &MapProjection, from: LatLon, ahead: Ahead) {
    let Ahead {
        track_deg,
        long_nm,
        tick_nm,
    } = ahead;
    let ahead = |nm: f64| {
        let at = from.moved(track_deg, nm);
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

/// The circles around the proximity waypoints, each by its middle and its radius in nautical
/// miles. They show whether or not they alarm.
pub(crate) fn proximity(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    circles: impl Iterator<Item = (LatLon, f64)>,
) {
    for (at, radius_nm) in circles {
        let rim = at.moved(0.0, radius_nm);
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
