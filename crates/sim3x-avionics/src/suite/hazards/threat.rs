//! Whether another aircraft comes too close.

use libm::{fabs, sqrt};

use crate::sensed::GpsFix;

/// The airspace kept free around the aircraft, and how long before another one enters it
/// the pilot is told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Protection {
    pub(super) seconds: f64,
    pub(super) height_ft: f64,
    pub(super) within_nm: f64,
}

impl Protection {
    /// What is protected around an aircraft that flies as `fix` says. The higher it is, the
    /// more: low aircraft are near airports, where others are near and no danger.
    ///
    /// The guide of this display speaks of a table and leaves it out. This is the table that
    /// the guide of a sibling display prints among the same words: 190-01115-00 Rev. Q, chapter
    /// "Hazard Avoidance", section "Traffic Advisories (TA)". The words name the ground speed
    /// too, the table has none: a faster aircraft is told of others farther away because it gets
    /// to them sooner.
    ///
    /// The table goes by the altitude above the ellipsoid. That above mean sea level, taken
    /// here, differs from it by less than 400 feet.
    pub(super) fn around(fix: &GpsFix) -> Self {
        let [seconds, height_ft, within_nm] = match fix.altitude_ft {
            ..5_000.0 => [30.0, 850.0, 0.35],
            ..10_000.0 => [40.0, 850.0, 0.55],
            ..20_000.0 => [45.0, 850.0, 0.80],
            ..=42_000.0 => [48.0, 850.0, 1.10],
            _ => [48.0, 1_200.0, 1.10],
        };
        Self {
            seconds,
            height_ft,
            within_nm,
        }
    }

    /// Another aircraft will be inside within the time. `place` is where it is now, north
    /// and east of the aircraft in nautical miles and above it in feet; `moves` how that
    /// changes, in knots and feet per minute.
    pub(super) fn is_entered(&self, place: [f64; 3], moves: [f64; 3]) -> bool {
        let [north, east, above] = place;
        let [to_north, to_east] = [moves[0], moves[1]].map(|kt| kt / 3_600.0);
        let climb = moves[2] / 60.0;
        let level = while_within(climb, above, self.height_ft);
        let near = {
            // The times at which its distance is that of the protected edge.
            let a = to_north * to_north + to_east * to_east;
            let b = north * to_north + east * to_east;
            let c = north * north + east * east - self.within_nm * self.within_nm;
            if a < 1.0e-12 {
                (c <= 0.0).then_some([0.0, f64::INFINITY])
            } else {
                let root = b * b - a * c;
                (root >= 0.0).then(|| [(-b - sqrt(root)) / a, (-b + sqrt(root)) / a])
            }
        };
        let (Some(level), Some(near)) = (level, near) else {
            return false;
        };
        let from = level[0].max(near[0]).max(0.0);
        let to = level[1].min(near[1]).min(self.seconds);
        from <= to
    }
}

/// The times between which `start + rate * t` is no further from zero than `limit`.
fn while_within(rate: f64, start: f64, limit: f64) -> Option<[f64; 2]> {
    if fabs(rate) < 1.0e-9 {
        return (fabs(start) <= limit).then_some([f64::NEG_INFINITY, f64::INFINITY]);
    }
    let [a, b] = [(-limit - start) / rate, (limit - start) / rate];
    Some([a.min(b), a.max(b)])
}
