//! Rings and lines that show where the aircraft can get to.

use sim_glass::{Canvas, MapProjection, Point, Rgba8, Theme, polar, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;

use super::super::chart_frame::{Pattern, patterned};
use super::traced;

/// Points of a ring.
const RING_POINTS: u8 = 48;
/// The heights above the ground between which the ring of the glide fades into view, feet.
const FADES_FT: [f64; 2] = [450.0, 550.0];
/// Width of a line, and with its dark edges, pixels.
const LINE: [f32; 2] = [2.0, 4.0];
/// The same of the ring round where the reserve is left, a dark line with dashes in it.
const RESERVE: [f32; 2] = [1.0, 3.0];
/// How far the arc of the selected altitude reaches to each side, degrees about the aircraft.
const ARC_DEG: i8 = 30;

/// Where the aircraft can fly to in `hours` at its present airspeed, moved by the wind.
fn reach(suite: &Suite, at: LatLon, hours: f64) -> Option<Vec<LatLon>> {
    let tas = suite.flight.tas_kt.filter(|tas| *tas > 40.0)?;
    let centre = suite.flight.wind.map_or(at, |wind| {
        at.moved(wind.from_deg() + 180.0, wind.speed_kt() * hours)
    });
    let ring = (0..=RING_POINTS).map(|step| {
        centre.moved(
            f64::from(step) * 360.0 / f64::from(RING_POINTS),
            tas * hours,
        )
    });
    Some(ring.collect())
}

/// How much of the ring of the best glide is in view, from 0 to 1. It is worked out with the
/// temperature outside, and fades into view while the aircraft climbs through 500 feet. Over
/// ground whose height is not known it is never hidden.
fn in_view(suite: &Suite) -> f64 {
    if suite.sensed.air.is_none_or(|air| air.oat_c.is_none()) {
        return 0.0;
    }
    let [from, to] = FADES_FT;
    let above = suite.flight.above_ground_ft;
    above.map_or(1.0, |ft| ((ft - from) / (to - from)).clamp(0.0, 1.0))
}

/// Draws the rings and lines the map is set up to show.
pub(crate) fn rings(c: &mut Canvas<'_>, suite: &Suite, map: &MapProjection) {
    let Some(fix) = suite.sensed.gps else { return };
    let setup = &suite.settings.map;
    if setup.fuel_range {
        fuel(c, suite, map, f64::from(setup.fuel_reserve_min) / 60.0);
    }
    if setup.glide_ring && !suite.glide.ring.is_empty() && !suite.sensed.on_ground {
        let mut ring = suite.glide.ring.clone();
        ring.extend(ring.first().copied());
        // While the aircraft glides the ring is that of its own glide, not of the best one,
        // and is wanted down to the ground.
        let gliding = suite.emergency_glide.active.is_some();
        let colour = if gliding {
            Theme::YELLOW
        } else {
            Theme::with_alpha(Theme::CYAN, (in_view(suite) * 255.0) as u8)
        };
        if colour.a > 0 {
            edged(c, &traced(map, &ring), colour);
        }
    }
    let here = map.project(fix.at.lat_deg, fix.at.lon_deg);
    if let Some(best) = suite
        .glide
        .pointed
        .as_ref()
        .filter(|_| setup.best_airport_line)
    {
        let to = map.project(best.at.lat_deg, best.at.lon_deg);
        chevrons(c, here, to);
    }
    if setup.altitude_arc {
        altitude_arc(c, suite, map);
    }
}

fn fuel(c: &mut Canvas<'_>, suite: &Suite, map: &MapProjection, reserve_h: f64) {
    let endurance = suite.engine.endurance_h(&suite.sensed.engine);
    let (Some(fix), Some(endurance)) = (suite.sensed.gps, endurance) else {
        return;
    };
    let short = endurance < reserve_h;
    let colour = if short { Theme::YELLOW } else { Theme::GREEN };
    if let Some(ring) = reach(suite, fix.at, endurance) {
        edged(c, &traced(map, &ring), colour);
    }
    if !short && let Some(ring) = reach(suite, fix.at, endurance - reserve_h) {
        let [dash, dark] = RESERVE;
        let ring = traced(map, &ring);
        c.path(&ring, dark, Theme::BLACK);
        patterned(c, map.rect, &ring, Pattern::RESERVE, dash, colour);
    }
}

/// A line that is seen on any ground.
fn edged(c: &mut Canvas<'_>, points: &[Point], colour: Rgba8) {
    let [line, dark] = LINE;
    c.path(points, dark, Theme::with_alpha(Theme::BLACK, colour.a));
    c.path(points, line, colour);
}

/// Chevrons from the aircraft to an airport.
fn chevrons(c: &mut Canvas<'_>, from: Point, to: Point) {
    /// From one tip to the next, and how far from the aircraft they are counted, pixels.
    const APART: f32 = 16.0;
    const BEGIN: f32 = 11.0;
    /// Corners of the upper half of one: how far behind its tip and how far aside.
    const HALF: [[f32; 2]; 3] = [[0.0, 0.0], [3.6, 4.4], [6.8, 4.4]];
    const NOTCH: f32 = 3.2;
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

/// The arc along the track on which the selected altitude is reached.
fn altitude_arc(c: &mut Canvas<'_>, suite: &Suite, map: &MapProjection) {
    let altitudes = suite.selections.altitude_ft.zip(suite.flight.altitude_ft);
    let (Some(fix), Some((selected, altitude)), Some(air)) =
        (suite.sensed.gps, altitudes, suite.sensed.air)
    else {
        return;
    };
    let to_go = selected - altitude;
    if air.vs_fpm.abs() < 100.0 || to_go.abs() < 100.0 || (to_go > 0.0) != (air.vs_fpm > 0.0) {
        return;
    }
    let nm = to_go / air.vs_fpm / 60.0 * fix.ground_speed_kt;
    let points: Vec<LatLon> = (-ARC_DEG..=ARC_DEG)
        .step_by(3)
        .map(|aside| fix.at.moved(fix.track_deg + f64::from(aside), nm))
        .collect();
    let points: Vec<Point> = points
        .iter()
        .map(|at| map.project(at.lat_deg, at.lon_deg))
        .collect();
    if let Some(middle) = points.get(10)
        && map.rect.contains(pt(middle.x, middle.y))
    {
        edged(c, &points, Theme::CYAN);
    }
}
