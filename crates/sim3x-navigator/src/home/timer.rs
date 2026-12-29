//! The timer for whatever the crew wants to time (sec. 14.2).
//!
//! Of the timers of the unit this is the one that the crew works with keys; it is called generic
//! there. What it does in these cases no document that was searched tells, and is assumed: one that
//! nobody has started stands where its key would lead it back to, one that runs goes on from there
//! when the key is touched, one whose way is changed goes on from where it stands, or stops there
//! where that is nothing and the way is down, and one that has counted down stays at nothing and
//! stops.

use core::fmt;

use libm::{ceil, floor};
use serde::{Deserialize, Serialize};

use crate::choices::choices;

/// Seconds in a minute and minutes in an hour.
const SIXTY: u32 = 60;
/// What the hours and the minutes count in a row of six figures.
const HOURS: u32 = 10_000;
const MINUTES: u32 = 100;

choices!(
    /// Which way the timer counts. The first is the one of the figure (fig. 14-11).
    TimerDirection {
        /// From nothing.
        Up => "Up",
        /// To nothing.
        Down => "Down",
    }
);

/// A time in whole seconds, which is written with its hours and minutes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TimerTime(u32);

impl TimerTime {
    /// From its hours, minutes and seconds as figures in a row.
    pub(crate) const fn of_row(row: u32) -> Option<Self> {
        let [hours, minutes, seconds] = [row / HOURS, row / MINUTES % 100, row % MINUTES];
        if minutes < SIXTY && seconds < SIXTY {
            Some(Self((hours * SIXTY + minutes) * SIXTY + seconds))
        } else {
            None
        }
    }

    pub(super) const fn seconds(self) -> f64 {
        self.0 as f64
    }

    /// The whole seconds that are over, none while the time is still to come.
    pub(super) fn over(seconds: f64) -> Self {
        Self(floor(seconds) as u32)
    }

    const fn parts(self) -> [u32; 3] {
        let minutes = self.0 / SIXTY;
        [minutes / SIXTY, minutes % SIXTY, self.0 % SIXTY]
    }

    /// The same figures as one number.
    pub(crate) fn in_a_row(self) -> f64 {
        let [hours, minutes, seconds] = self.parts().map(f64::from);
        hours * f64::from(HOURS) + minutes * f64::from(MINUTES) + seconds
    }
}

impl fmt::Display for TimerTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [hours, minutes, seconds] = self.parts();
        write!(f, "{hours:02}:{minutes:02}:{seconds:02}")
    }
}

/// What the crew has set for the timer. That it stays without power is assumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerSettings {
    /// Which way it counts.
    pub direction: TimerDirection,
    /// From where it counts down.
    pub preset: TimerTime,
}

impl Default for TimerSettings {
    /// Those of the figure (fig. 14-11).
    fn default() -> Self {
        Self {
            direction: TimerDirection::Up,
            preset: TimerTime(30 * SIXTY),
        }
    }
}

impl TimerSettings {
    /// Where the timer begins, seconds.
    fn begin_s(self) -> f64 {
        match self.direction {
            TimerDirection::Up => 0.0,
            TimerDirection::Down => self.preset.seconds(),
        }
    }
}

/// The timer. How it is set is not in it, for that is kept without power.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Timer {
    /// Where it stands, seconds. None at its beginning.
    at_s: Option<f64>,
    state: State,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum State {
    #[default]
    Stopped,
    Running,
    /// It has counted down to nothing.
    Expired,
}

impl Timer {
    pub(crate) fn pass(&mut self, step_s: f64, set: TimerSettings) {
        if self.state != State::Running {
            return;
        }
        let at_s = self.at_s(set);
        self.at_s = Some(match set.direction {
            TimerDirection::Up => at_s + step_s,
            TimerDirection::Down if at_s > step_s => at_s - step_s,
            TimerDirection::Down => {
                self.state = State::Expired;
                0.0
            }
        });
    }

    fn at_s(self, set: TimerSettings) -> f64 {
        self.at_s.unwrap_or(set.begin_s())
    }

    /// A second counts when it is over, on the way up and on the way down.
    pub(crate) fn time(self, set: TimerSettings) -> TimerTime {
        let at_s = self.at_s(set);
        TimerTime::over(match set.direction {
            TimerDirection::Up => at_s,
            TimerDirection::Down => ceil(at_s),
        })
    }

    pub(crate) fn is_running(self) -> bool {
        self.state == State::Running
    }

    pub(crate) fn has_expired(self) -> bool {
        self.state == State::Expired
    }

    /// Whether it runs or has something to count.
    pub(crate) fn can_run(self, set: TimerSettings) -> bool {
        set.direction == TimerDirection::Up || self.at_s(set) > 0.0
    }

    /// Starts it, or stops it.
    pub(crate) fn run(&mut self) {
        self.state = if self.is_running() {
            State::Stopped
        } else {
            State::Running
        };
    }

    /// Leads it back to its beginning.
    pub(crate) fn begin_again(&mut self) {
        self.at_s = None;
        if self.has_expired() {
            self.state = State::Stopped;
        }
    }

    /// It is about to count the other way than in `set`. The time that is shown stays as it is.
    pub(crate) fn turn_round(&mut self, set: TimerSettings) {
        let shown = self.time(set);
        self.at_s = self.at_s.map(|_| f64::from(shown.0));
        // From nothing there is no way down, and none was counted. One that counted down to it has
        // run out, and rests.
        if shown.0 == 0 {
            self.state = State::Stopped;
        }
    }
}
