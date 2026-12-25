//! Whether the ground the view through the windscreen shows is known.

use sim3x_avionics::Suite;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::GpsFix;

/// Seconds a changed answer must last before it is told: over the edge of the known ground the
/// answers of two looks may differ, and the view must not come and go with them.
pub(super) const STEADY_S: f64 = 2.0;
/// Least distance ahead at which the ground must be known, nautical miles. An aircraft that
/// stands sees as far as one that flies.
const LEAST_NM: f64 = 2.0;
/// Seconds of flight between two places looked at.
const STEP_S: f64 = 5.0;
/// The directions looked in, degrees right of the nose: the view reaches about as far to each
/// side.
const SIDES_DEG: [f64; 5] = [-30.0, -15.0, 0.0, 15.0, 30.0];

/// An answer that changes only once the other one has lasted.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Steady {
    told: bool,
    /// Since when the answers have been the other one, seconds.
    other_since_s: Option<f64>,
}

impl Steady {
    /// Takes in an `answer`. What was told before counts only if it was given `lately`.
    pub(super) fn hear(&mut self, answer: bool, now_s: f64, lately: bool) {
        if answer == self.told {
            self.other_since_s = None;
            return;
        }
        let since_s = *self.other_since_s.get_or_insert(now_s);
        if !lately || now_s - since_s >= STEADY_S {
            *self = Self {
                told: answer,
                other_since_s: None,
            };
        }
    }

    pub(super) const fn told(&self) -> bool {
        self.told
    }
}

/// Whether the height of the ground is known under the aircraft and at every place looked at
/// ahead of it.
pub(super) fn is_charted(fix: &GpsFix, suite: &Suite, db: &dyn NavDb) -> bool {
    let seconds = suite.settings.hazards.terrain.look_ahead.seconds();
    let reach_nm = (fix.ground_speed_kt * seconds / 3_600.0).max(LEAST_NM);
    let steps = (seconds / STEP_S).ceil().max(1.0);
    let heading = suite.sensed.attitude.and_then(|it| it.heading_deg);
    let nose = heading.map_or(fix.track_deg, |deg| deg + suite.flight.variation_deg);
    let known = |at| db.terrain_ft(at).is_some();
    let mut along = (1..=steps as u32).map(|step| reach_nm * f64::from(step) / steps);
    known(fix.at)
        && along.all(|nm| {
            let mut sides = SIDES_DEG.iter();
            sides.all(|side| known(fix.at.moved(nose + side, nm)))
        })
}
