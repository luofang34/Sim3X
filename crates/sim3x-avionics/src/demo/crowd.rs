//! As much within sight of an aircraft as at the busiest places of the real databases.

use alloc::format;

use super::World;
use crate::earth::LatLon;
use crate::navdata::{NavPoint, Obstacle, PointKind};
use crate::sensed::{Sensed, Traffic};

/// Degrees from one thing to the next on its way outwards, so that they spread evenly.
const TURN_DEG: f64 = 137.5;
/// Points with names, by their kinds in turn: more than the 108 names on the fullest map of
/// the busiest places.
const NAMES: usize = 240;
const KINDS: [PointKind; 8] = [
    PointKind::Airport,
    PointKind::Fix,
    PointKind::Vor,
    PointKind::Airport,
    PointKind::Fix,
    PointKind::VisualPoint,
    PointKind::Airport,
    PointKind::Fix,
];
/// As many masts as the page of the terrain shows at its widest over the fullest place, and as
/// many of them close by as the map shows there.
const MASTS: u32 = 10_000;
const AIRCRAFT: u32 = 200;

impl World {
    /// Points with names within five miles of `here`, and lighted masts, the closer the denser:
    /// some are as high as an aircraft three thousand feet above the sea, most of them within a
    /// thousand feet of it.
    #[must_use]
    pub fn crowded(here: LatLon) -> Self {
        let masts = (0..MASTS).map(|index| {
            let turned = f64::from(index);
            Obstacle {
                at: here.moved(turned * TURN_DEG, 0.3 + turned * 0.0015),
                top_msl_ft: 1_400.0 + f64::from(index % 1_700),
                height_ft: 600.0,
                lighted: true,
            }
        });
        let kinds = KINDS.into_iter().cycle().take(NAMES);
        let names = (0_u32..).zip(kinds).map(|(index, kind)| {
            let turned = f64::from(index);
            NavPoint {
                at: here.moved(turned * TURN_DEG + 60.0, 0.4 + turned * 0.013),
                ..super::point(&format!("N{index:03}"), kind, 0.0, 0.0)
            }
        });
        Self {
            obstacles: masts.collect(),
            more: names.collect(),
            ..Self::default()
        }
    }
}

/// Aircraft within five miles, all climbing.
pub fn swarm(sensed: &mut Sensed) {
    let Some(fix) = sensed.gps else { return };
    let tracks = (0..AIRCRAFT).map(|index| {
        let turned = f64::from(index);
        Traffic {
            ident: format!("SWARM{index}"),
            at: fix.at.moved(turned * TURN_DEG, 0.3 + turned * 0.02),
            altitude_ft: Some(fix.altitude_ft + 1_300.0),
            vs_fpm: 900.0,
            track_deg: Some(fix.track_deg),
            ground_speed_kt: fix.ground_speed_kt,
            ..Traffic::default()
        }
    });
    sensed.traffic = Some(tracks.collect());
}
