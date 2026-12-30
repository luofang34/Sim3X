//! Rings and lines that show where the aircraft can get to.

use sim_glass::{Canvas, MapProjection, Point, Rgba8, Theme, polar};

use avionics_base::earth::LatLon;

use super::super::chart_frame::{Pattern, patterned};
use super::traced;

/// Width of a line, and with its dark edges, pixels.
const LINE: [f32; 2] = [2.0, 4.0];
/// The same of the ring round where the reserve is left, a dark line with dashes in it.
const RESERVE: [f32; 2] = [1.0, 3.0];
/// How far the arc across the track reaches to each side, degrees about the aircraft.
const ARC_DEG: i8 = 30;

/// A closed ring of places in `colour`.
pub(crate) fn ring(c: &mut Canvas<'_>, map: &MapProjection, places: &[LatLon], colour: Rgba8) {
    edged(c, &traced(map, places), colour);
}

/// The same in fine dashes, round where a reserve is left.
pub(crate) fn reserve(c: &mut Canvas<'_>, map: &MapProjection, places: &[LatLon], colour: Rgba8) {
    let [dash, dark] = RESERVE;
    let ring = traced(map, places);
    c.path(&ring, dark, Theme::BLACK);
    patterned(c, map.rect, &ring, Pattern::RESERVE, dash, colour);
}

/// A line that is seen on any ground.
fn edged(c: &mut Canvas<'_>, points: &[Point], colour: Rgba8) {
    let [line, dark] = LINE;
    c.path(points, dark, Theme::with_alpha(Theme::BLACK, colour.a));
    c.path(points, line, colour);
}

/// Chevrons from the aircraft to an airport.
pub(crate) fn chevrons(c: &mut Canvas<'_>, map: &MapProjection, ends: [LatLon; 2]) {
    /// From one tip to the next, and how far from the aircraft they are counted, pixels.
    const APART: f32 = 16.0;
    const BEGIN: f32 = 11.0;
    /// Corners of the upper half of one: how far behind its tip and how far aside.
    const HALF: [[f32; 2]; 3] = [[0.0, 0.0], [3.6, 4.4], [6.8, 4.4]];
    const NOTCH: f32 = 3.2;
    let [from, to] = ends.map(|at| map.project(at.lat_deg, at.lon_deg));
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx.hypot(dy);
    let angle = dx.atan2(-dy);
    let count = (((length - BEGIN) / APART) as usize).min(120);
    for step in 1..count {
        let tip = step as f32 * APART + BEGIN;
        let corner = |[behind, aside]: [f32; 2]| {
            let at = polar(from, tip - behind, angle);
            polar(at, aside, angle + std::f32::consts::FRAC_PI_2)
        };
        let [point, shoulder, end] = HALF;
        let other = |[behind, aside]: [f32; 2]| corner([behind, -aside]);
        let shape = [
            corner(point),
            corner(shoulder),
            corner(end),
            corner([NOTCH, 0.0]),
            other(end),
            other(shoulder),
        ];
        c.outline(&shape, 3.0, Theme::BLACK);
        c.polygon(&shape, Theme::CYAN);
    }
}

/// The arc across the track of an aircraft at `from` toward `track_deg` true, `nm` ahead of it.
pub(crate) fn arc(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    (from, track_deg): (LatLon, f64),
    nm: f64,
) {
    let places = (-ARC_DEG..=ARC_DEG)
        .step_by(3)
        .map(|aside| from.moved(track_deg + f64::from(aside), nm));
    let points: Vec<Point> = places
        .map(|at| map.project(at.lat_deg, at.lon_deg))
        .collect();
    if let Some(middle) = points.get(10)
        && map.rect.contains(*middle)
    {
        edged(c, &points, Theme::CYAN);
    }
}
