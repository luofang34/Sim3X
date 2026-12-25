//! The path points of approaches that satellites guide as finely as a localizer.
//!
//! The record of one has two lines: where the path leads and how steeply, then the height of
//! the threshold above mean sea level.

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use sim3x_avionics::earth::{FEET_PER_METRE, LatLon};
use sim3x_avionics::navdata::PathPoint;

use super::places::position;
use super::{ProcedureName, byte, number};

/// The path points of a file, by their approaches.
#[derive(Debug, Clone, Default)]
pub(super) struct PathPoints {
    paths: HashMap<ProcedureName, Path>,
    elevations_ft: HashMap<ProcedureName, f64>,
}

/// What the first line has.
#[derive(Debug, Clone, Copy)]
struct Path {
    threshold: LatLon,
    beyond: LatLon,
    crossing_ft: f64,
    angle_deg: Option<f64>,
    half_width_ft: f64,
}

impl PathPoints {
    /// Takes in a line, if it is one of a path point.
    pub(super) fn take(&mut self, line: &[u8]) {
        let is_path_point = byte(line, 0) == b'S'
            && matches!(byte(line, 4), b'P' | b'H')
            && byte(line, 5) == b' '
            && byte(line, 12) == b'P';
        let Some(approach) = ProcedureName::in_line(line, b'F').filter(|_| is_path_point) else {
            return;
        };
        if byte(line, 26) == b'2' {
            let elevation = number(line, 40, 46).map(|decimetres| decimetres / 10.0);
            let elevation_ft = elevation.map(|metres| metres * FEET_PER_METRE);
            self.elevations_ft
                .extend(elevation_ft.map(|ft| (approach, ft)));
        } else {
            self.paths.extend(path(line).map(|path| (approach, path)));
        }
    }

    /// That of `approach`, where both of its lines could be read.
    pub(super) fn of(&self, approach: ProcedureName) -> Option<PathPoint> {
        let path = self.paths.get(&approach)?;
        Some(PathPoint {
            threshold: path.threshold,
            elevation_ft: *self.elevations_ft.get(&approach)?,
            beyond: path.beyond,
            crossing_ft: path.crossing_ft,
            angle_deg: path.angle_deg,
            half_width_ft: path.half_width_ft,
        })
    }
}

fn path(line: &[u8]) -> Option<Path> {
    let crossing = number(line, 102, 108)? / 10.0;
    let angle_deg = number(line, 66, 70)? / 100.0;
    Some(Path {
        threshold: position(line.get(37..60)?, 11)?,
        beyond: position(line.get(70..93)?, 11)?,
        crossing_ft: match byte(line, 108) {
            b'F' => crossing,
            b'M' => crossing * FEET_PER_METRE,
            _ => return None,
        },
        angle_deg: (angle_deg > 0.0).then_some(angle_deg),
        half_width_ft: number(line, 93, 98)? / 100.0 * FEET_PER_METRE,
    })
}
