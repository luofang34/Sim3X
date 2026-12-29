//! Where the aircraft is about the descent that the crew plans.

use sim3x_lines::Seconds;

use crate::home::{AltitudeReference, OffsetSide};
use crate::navigator::Navigator;
use crate::plan::{CourseSource, Sequence};

/// Slower than this over the ground the calculator does nothing (sec. 14.1), knots.
const SLOWEST_KT: f64 = 35.0;
/// The crew is told so long before the descent has to begin (sec. 16), seconds.
const NOTICE_S: f64 = 60.0;
/// It is not told again before that moment was so far away once more. Assumed: the wind moves it.
const FAR_AGAIN_S: f64 = 120.0;
/// So near to the altitude at its end the aircraft approaches it, feet. The guide of the unit has no
/// number for it; this is the one of the display beside it (190-01115-00 Rev. Q, sec. 2.3).
const NEAR_FT: f64 = 200.0;
/// And so far above it that is over. Assumed.
const HIGH_AGAIN_FT: f64 = 400.0;
/// The last seconds before the end count as these, hours: no speed reaches it in none.
const SHORTEST_H: f64 = 3.0 / 3_600.0;

/// Where the aircraft is about the descent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DescentPath {
    /// How high above its end, feet.
    pub(crate) above_ft: f64,
    /// The vertical speed that leads there, feet in a minute, up positive.
    pub(crate) required_fpm: f64,
    /// How long it is until the aircraft has to begin with the speed that the crew has set, seconds.
    /// Below zero it should have.
    pub(crate) to_top_s: f64,
}

/// How far the descent has come. The crew is told of each phase once: what comes and goes with
/// every gust would blink as a new message each time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum DescentPhase {
    /// Nothing leads down, or nobody knows.
    #[default]
    Level,
    /// It begins later.
    Ahead,
    /// It begins soon.
    Near,
    /// It has to be flown.
    Begun,
    /// Its end is near.
    Arrived,
}

impl DescentPhase {
    fn next(self, path: Option<DescentPath>) -> Self {
        let Some(path) = path else {
            return Self::Level;
        };
        match self {
            _ if path.above_ft < -NEAR_FT => Self::Level,
            Self::Arrived if path.above_ft <= HIGH_AGAIN_FT => Self::Arrived,
            Self::Level if path.above_ft <= NEAR_FT => Self::Level,
            _ if path.above_ft <= NEAR_FT => Self::Arrived,
            _ if path.to_top_s <= 0.0 => Self::Begun,
            Self::Begun | Self::Near if path.to_top_s <= FAR_AGAIN_S => self,
            _ if path.to_top_s <= NOTICE_S => Self::Near,
            _ => Self::Ahead,
        }
    }
}

impl Navigator {
    pub(crate) const fn descent_phase(&self) -> DescentPhase {
        self.session.descent.phase
    }

    /// Whether it is in `phase` and the crew wants to be told so.
    pub(crate) fn tells_descent(&self, phase: DescentPhase) -> bool {
        self.memory.descent.has_messages && self.descent_phase() == phase
    }

    /// Follows the descent through its phases.
    pub(crate) fn follow_descent(&mut self) {
        self.session.descent.phase = self.descent_phase().next(self.descent_path());
    }

    /// How long it is until the descent has to begin. None once it should have.
    pub(crate) fn time_to_descent(&self) -> Option<Seconds> {
        let path = self.descent_path()?;
        // Seconds are never less than none.
        let to_top = Seconds::new(path.to_top_s).ok();
        to_top.filter(|_| path.above_ft > 0.0)
    }

    /// Where the aircraft is about the descent, unless one of the conditions of sec. 14.1 forbids it.
    /// The altitude is that of the altimeter, or of the satellites without one; that is assumed.
    pub(crate) fn descent_path(&self) -> Option<DescentPath> {
        let target = self.descent_target()?;
        let runs = matches!(self.leg()?.sequence, Sequence::Runs(_));
        let is_by_receiver = self.inputs.course_source == Some(CourseSource::Receiver);
        if !runs || is_by_receiver || target.is_final {
            return None;
        }
        let report = self.position()?;
        let knots = report.ground_speed?.get();
        let set = self.descent();
        let end_ft = match set.reference {
            AltitudeReference::Sea => set.altitude_ft,
            AltitudeReference::Waypoint => set.altitude_ft + target.elevation?.get(),
        };
        let end_nm = match set.side {
            OffsetSide::Before => target.ahead_nm? - set.offset_nm,
            OffsetSide::After => target.ahead_nm? + set.offset_nm,
        };
        if knots < SLOWEST_KT || end_nm <= 0.0 {
            return None;
        }
        let height = || Some(report.height?.get());
        let above_ft = self.inputs.sensors.altitude_ft.or_else(height)? - end_ft;
        let hours = end_nm / knots;
        Some(DescentPath {
            above_ft,
            required_fpm: -above_ft / (hours.max(SHORTEST_H) * 60.0),
            to_top_s: hours * 3_600.0 - above_ft / set.rate_fpm * 60.0,
        })
    }
}
