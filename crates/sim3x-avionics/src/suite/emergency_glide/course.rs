//! The course to the airport, laid anew once the aircraft has left it.

use crate::earth::wrap_180;
use crate::suite::Suite;

/// Part of the needle's full scale beyond which the course is laid anew.
const LEFT_BEYOND: f64 = 0.5;
/// A track this far from the way to the airport has still to be turned to it, degrees.
const TO_TURN_DEG: f64 = 30.0;
/// The least rate that counts as turning, degrees a second.
const TURNS_DPS: f64 = 1.0;

impl Suite {
    /// Lays the course to the airport of the glide anew from where the aircraft is, once it
    /// has left the one it was given: the way back to a line costs height and gains nothing.
    /// The needle is centered by it, so the limit has to be passed again before it happens
    /// again. The airport, the source of the needle and the modes stay, and nothing is said.
    pub(super) fn lay_course_anew(&mut self) {
        let active = self.emergency_glide.active.as_ref();
        let leads = active.is_some_and(|glide| glide.to.is_some());
        let left = self.fms.guidance.is_some_and(|guidance| {
            let limit_nm = guidance.full_scale_nm * LEFT_BEYOND;
            guidance.across_nm.is_some_and(|nm| nm.abs() > limit_nm)
        });
        if !leads || !left || self.turns_to_airport() {
            return;
        }
        self.fms.fly_straight_on();
        self.navigate();
    }

    /// The aircraft is coming round to the airport. A course laid in the turn is left again
    /// before the turn has ended, and with the airport behind the aircraft it could call for a
    /// turn the other way.
    fn turns_to_airport(&self) -> bool {
        let bearing = self.fms.guidance.and_then(|guidance| guidance.bearing_deg);
        let Some((bearing_deg, fix)) = bearing.zip(self.sensed.gps) else {
            return false;
        };
        let to_turn = wrap_180(bearing_deg - fix.track_deg);
        let turns = self.sensed.attitude.map_or(0.0, |a| a.turn_rate_dps);
        to_turn.abs() > TO_TURN_DEG && turns * to_turn.signum() >= TURNS_DPS
    }
}
