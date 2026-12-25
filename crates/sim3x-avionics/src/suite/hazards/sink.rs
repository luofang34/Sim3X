//! Sinking too fast for the height left.

use super::{HazardAlert, HazardKind, Surroundings};
use crate::suite::alerts::AlertLevel;

/// A line of heights below which an aircraft sinks too fast: rates of sink, feet a minute, each
/// with the height above the ground, feet. Between them it goes straight.
type Line = [[f64; 2]; 4];

/// The two lines of the guide of the navigator beside this display, whose terrain warning
/// system follows TSO-C151. The figure prints no numbers: these are the corners of its drawing.
const CAUTION: Line = [
    [1_220.0, 0.0],
    [2_285.0, 1_455.0],
    [4_930.0, 3_065.0],
    [12_000.0, 5_555.0],
];
const WARNING: Line = [
    [1_220.0, 0.0],
    [2_325.0, 1_090.0],
    [4_985.0, 2_440.0],
    [12_000.0, 4_430.0],
];
/// With less than this left to the ground, seconds, a warning no longer says why.
const PRESSING_S: f64 = 10.0;

/// The height of `line` at a sink of `fpm`. It ends where the figure does, and goes on level.
/// Before its first corner there is no line: such a sink is never too great, not even for an
/// aircraft that is under the ground of the database.
fn height_ft(line: &Line, fpm: f64) -> Option<f64> {
    let mut height = None;
    for pair in line.windows(2) {
        let [[from, low_ft], [to, high_ft]] = pair else {
            continue;
        };
        if fpm > *from {
            let part = ((fpm - from) / (to - from)).min(1.0);
            height = Some(low_ft + part * (high_ft - low_ft));
        }
    }
    height
}

/// The alert of coming down too fast for the height left.
pub(super) fn alert(around: &Surroundings<'_>) -> Option<HazardAlert> {
    let above = around.above_ground_ft?;
    let sink = -around.vs_fpm;
    let [caution, warning] = [height_ft(&CAUTION, sink)?, height_ft(&WARNING, sink)?];
    let (level, pressing) = if above < warning {
        let left_s = above / sink * 60.0;
        (AlertLevel::Warning, left_s < PRESSING_S)
    } else if above < caution {
        (AlertLevel::Caution, above < (caution + warning) / 2.0)
    } else {
        return None;
    };
    Some(HazardAlert {
        kind: HazardKind::DescentRate,
        level,
        pressing,
        at: None,
    })
}
