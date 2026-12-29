//! The timer.

use serde::{Deserialize, Serialize};

/// The longest time it shows, 99:59:59. That it stays there is assumed.
const MOST_S: u32 = 359_999;

/// Which way the timer counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Count {
    /// From zero on (190-02766-02, "View Timers").
    #[default]
    Up,
    /// From the time that was set, through zero and on.
    Down,
}

impl Count {
    /// Its sign on the screen.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Up => "CNT UP",
            Self::Down => "CNT DN",
        }
    }
}

/// The time from which the timer counts down, whole seconds up to 99:59:59.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u32", into = "u32")]
pub struct Countdown(u32);

impl Countdown {
    /// The time a new unit has (190-02766-02, "Set Countdown Timer").
    pub const FACTORY: Self = Self(60);

    /// So many seconds, or the most there can be.
    pub const fn new(seconds: u32) -> Self {
        Self(if seconds > MOST_S { MOST_S } else { seconds })
    }

    /// Its seconds.
    pub const fn get(self) -> u32 {
        self.0
    }

    /// `part` of it goes by `clicks`, round from its last value to the first. The other parts
    /// stay as they are; both are assumed.
    fn turned(self, part: Part, clicks: i32) -> Self {
        let (unit, count) = match part {
            Part::Hours => (3_600, 100),
            Part::Minutes => (60, 60),
            Part::Seconds => (1, 60),
        };
        let was = self.0 / unit % count;
        let by = clicks.rem_euclid(i32::try_from(count).unwrap_or(1));
        let is = (was + by.unsigned_abs()) % count;
        Self::new(self.0 - was * unit + is * unit)
    }
}

impl Default for Countdown {
    fn default() -> Self {
        Self::FACTORY
    }
}

impl From<u32> for Countdown {
    fn from(seconds: u32) -> Self {
        Self::new(seconds)
    }
}

impl From<Countdown> for u32 {
    fn from(countdown: Countdown) -> Self {
        countdown.0
    }
}

/// A part of a time that is being set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Its hours.
    Hours,
    /// Its minutes.
    Minutes,
    /// Its seconds.
    Seconds,
}

impl Part {
    const ALL: [Self; 3] = [Self::Hours, Self::Minutes, Self::Seconds];

    /// The part `clicks` further. That the cursor stops at both ends is assumed.
    fn moved(self, clicks: i32) -> Self {
        let at = Self::ALL.iter().position(|part| *part == self);
        let to = crate::place::moved(at.unwrap_or(0), clicks, Self::ALL.len());
        Self::ALL.get(to).copied().unwrap_or(self)
    }
}

/// The countdown while it is being set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Setting {
    pub(crate) time: Countdown,
    pub(crate) part: Part,
}

/// The timer as it runs. It is lost with the power, and which way it counts too; that is
/// assumed, since the guide has only the time that was set as kept.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Timer {
    pub(crate) count: Count,
    pub(crate) is_running: bool,
    /// Whole seconds since it was started, without those in which it was stopped.
    pub(crate) passed_s: u32,
    /// What has gone by of the next one.
    rest_s: f64,
    /// It is being set.
    pub(crate) setting: Option<Setting>,
}

impl Timer {
    /// `step_s` go by. Whether it reached the end of `countdown` in them.
    pub(crate) fn pass(&mut self, step_s: f64, countdown: Countdown) -> bool {
        if !self.is_running {
            return false;
        }
        let was_over = self.passed_s >= countdown.get();
        self.rest_s += step_s;
        let whole = self.rest_s as u32;
        self.rest_s -= f64::from(whole);
        self.passed_s = self.passed_s.saturating_add(whole);
        self.count == Count::Down && !was_over && self.passed_s >= countdown.get()
    }

    /// Whether it was ever started since it was cleared.
    pub(crate) const fn is_begun(&self) -> bool {
        self.is_running || self.passed_s > 0 || self.rest_s > 0.0
    }

    /// It starts or goes on, or it stops where it is.
    pub(crate) const fn toggle(&mut self) {
        self.is_running = !self.is_running;
    }

    /// It stops and is cleared (190-02766-02, "Customize Display Layout").
    pub(crate) fn reset(&mut self) {
        *self = Self {
            count: self.count,
            ..Self::default()
        };
    }

    /// It counts the other way for an odd number of `clicks`. A time that was counted the first
    /// way means nothing then, so it is cleared; that is assumed.
    pub(crate) fn turn_type(&mut self, clicks: i32) {
        if clicks % 2 != 0 {
            self.reset();
            self.count = match self.count {
                Count::Up => Count::Down,
                Count::Down => Count::Up,
            };
        }
    }

    /// The knob turns while the time is being set.
    pub(crate) fn set(&mut self, clicks: i32, is_outer: bool) {
        if let Some(Setting { time, part }) = &mut self.setting {
            if is_outer {
                *part = part.moved(clicks);
            } else {
                *time = time.turned(*part, clicks);
            }
        }
    }

    /// What it shows with `countdown` set.
    pub(crate) fn reading(&self, countdown: Countdown) -> Reading {
        let Setting { time, .. } = self.setting.unwrap_or(Setting {
            time: countdown,
            part: Part::Minutes,
        });
        let (is_over, seconds) = match self.count {
            Count::Up => (false, self.passed_s),
            Count::Down => (
                self.passed_s > time.get(),
                self.passed_s.abs_diff(time.get()),
            ),
        };
        let seconds = seconds.min(MOST_S);
        Reading {
            is_over,
            hours: (seconds / 3_600) as u8,
            minutes: (seconds / 60 % 60) as u8,
            seconds: (seconds % 60) as u8,
        }
    }

    /// Whether it stands at the end of `countdown`, where it blinks, and is dark just now. How
    /// fast it does is assumed.
    pub(crate) fn is_dark(&self, countdown: Countdown) -> bool {
        self.is_running
            && self.count == Count::Down
            && self.passed_s == countdown.get()
            && (self.rest_s * 4.0) as u8 % 2 == 1
    }
}

/// A time as the timer shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    /// It has gone by since the end of the countdown.
    pub is_over: bool,
    /// Its hours.
    pub hours: u8,
    /// Its minutes.
    pub minutes: u8,
    /// Its seconds.
    pub seconds: u8,
}
