//! Where the aircraft can get to, as the suite works it out.

use sim_glass::{Canvas, MapProjection, Theme};

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_chart::rings::{arc, chevrons, reserve, ring};
use sim3x_flight_chart::levels_off;

/// How far the arc across the track reaches to each side, degrees about the aircraft.
const ARC_DEG: i16 = 30;
/// Points of a ring.
const RING_POINTS: u8 = 48;
/// The heights above the ground between which the ring of the glide fades into view, feet.
const FADES_FT: [f64; 2] = [450.0, 550.0];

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
        let mut places = suite.glide.ring.clone();
        places.extend(places.first().copied());
        // While the aircraft glides the ring is that of its own glide, not of the best one,
        // and is wanted down to the ground.
        let gliding = suite.emergency_glide.active.is_some();
        let colour = if gliding {
            Theme::YELLOW
        } else {
            Theme::with_alpha(Theme::CYAN, (in_view(suite) * 255.0) as u8)
        };
        if colour.a > 0 {
            ring(c, map, &places, colour);
        }
    }
    if let Some(best) = suite
        .glide
        .pointed
        .as_ref()
        .filter(|_| setup.best_airport_line)
    {
        chevrons(c, map, [fix.at, best.at]);
    }
    if let Some(there) = levels_off(suite).filter(|_| setup.altitude_arc) {
        arc(c, map, there, ARC_DEG);
    }
}

fn fuel(c: &mut Canvas<'_>, suite: &Suite, map: &MapProjection, reserve_h: f64) {
    let endurance = suite.engine.endurance_h(&suite.sensed.engine);
    let (Some(fix), Some(endurance)) = (suite.sensed.gps, endurance) else {
        return;
    };
    let short = endurance < reserve_h;
    let colour = if short { Theme::YELLOW } else { Theme::GREEN };
    if let Some(places) = reach(suite, fix.at, endurance) {
        ring(c, map, &places, colour);
    }
    if !short && let Some(places) = reach(suite, fix.at, endurance - reserve_h) {
        reserve(c, map, &places, colour);
    }
}
