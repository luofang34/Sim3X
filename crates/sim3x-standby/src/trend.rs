//! Where the airspeed goes (sec. 2.1.1).

/// How far ahead the trend looks, seconds.
const AHEAD_S: f64 = 6.0;
/// The time over which the acceleration is smoothed, seconds: as for the display (assumed).
const SMOOTHED_S: f64 = 1.2;

/// The acceleration along the flight path.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Trend {
    last_kt: Option<f64>,
    kt_s: f64,
}

impl Trend {
    /// Follows the airspeed, `step_s` after the last time.
    pub(crate) fn step(&mut self, ias_kt: Option<f64>, step_s: f64) {
        match self.last_kt.zip(ias_kt) {
            Some((last, now)) if step_s > 0.0 => {
                let measured = (now - last) / step_s;
                self.kt_s += (measured - self.kt_s) * step_s / (SMOOTHED_S + step_s);
            }
            // No time has gone by.
            Some(_) => return,
            None => self.kt_s = 0.0,
        }
        self.last_kt = ias_kt;
    }

    /// How much more the airspeed will be then, knots.
    pub(crate) fn more_kt(&self) -> f64 {
        self.kt_s * AHEAD_S
    }
}
