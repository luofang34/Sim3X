//! The four timers (190-01499-00 Rev. H, sec. 3.2). ENT starts and stops them and CLR sets them
//! back; the guide names the two keys and what they do together, and not which does what.

use sim3x_lines::Refused;

use crate::Place;

/// The longest time there is room for, 99:59:59.
const MOST_S: f64 = 359_999.0;

/// Whole seconds of `time_s` that have gone by.
const fn whole(time_s: f64) -> u32 {
    time_s as u32
}

/// A timer that counts up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Timer {
    pub(crate) for_s: f64,
    runs: bool,
}

impl Timer {
    /// A timer that stands at `for_s`.
    pub(crate) const fn at(for_s: f64) -> Self {
        Self { for_s, runs: false }
    }

    /// The seconds it shows.
    pub(crate) const fn shown(self) -> u32 {
        whole(self.for_s)
    }

    /// Back to zero. That it goes on counting if it was running is assumed: the time since it
    /// was last set back is what the trip timer is there for.
    pub(crate) const fn reset(&mut self) {
        self.for_s = 0.0;
    }

    pub(crate) const fn start_or_stop(&mut self) {
        self.runs = !self.runs;
    }

    fn pass(&mut self, dt_s: f64) {
        if self.runs {
            self.for_s = (self.for_s + dt_s).min(MOST_S);
        }
    }
}

/// The timer that counts down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Countdown {
    /// From where it counts.
    from_s: u32,
    left_s: f64,
    runs: bool,
    /// It has come to its end, and nobody has said yet that it was seen.
    pub(crate) has_expired: bool,
}

impl Countdown {
    /// The one that begins at `from_s`.
    pub(crate) const fn from(from_s: u32) -> Self {
        Self {
            from_s,
            left_s: from_s as f64,
            runs: false,
            has_expired: false,
        }
    }

    /// The seconds it shows: a second that has begun counts, so that it shows zero at its end.
    pub(crate) fn shown(self) -> u32 {
        let seconds = whole(self.left_s);
        if f64::from(seconds) < self.left_s {
            seconds.saturating_add(1)
        } else {
            seconds
        }
    }

    /// Back to where it counts from, where it waits (assumed).
    pub(crate) const fn reset(&mut self) {
        *self = Self::from(self.from_s);
    }

    /// Starts or stops it. At its end it goes back to where it counts from (assumed).
    pub(crate) fn start_or_stop(&mut self) -> Result<(), Refused> {
        if self.has_expired {
            self.reset();
        } else if self.left_s > 0.0 {
            self.runs = !self.runs;
        } else {
            return Err(Refused::KeyInhibited);
        }
        Ok(())
    }

    /// Lets `dt_s` go by, and says whether it has come to its end with that.
    fn pass(&mut self, dt_s: f64) -> bool {
        if !self.runs {
            return false;
        }
        self.left_s = (self.left_s - dt_s).max(0.0);
        let is_over = self.left_s <= 0.0;
        self.runs = !is_over;
        self.has_expired = is_over;
        is_over
    }
}

/// All four.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Timers {
    pub(crate) up: Timer,
    pub(crate) down: Countdown,
    /// The time in the air since the aircraft last left the ground.
    pub(crate) flight: Timer,
    /// The time in the air since this timer was last set back.
    pub(crate) trip: Timer,
}

impl Timers {
    /// Those of a unit that comes on, whose trip timer has kept `trip_s`.
    pub(crate) const fn new(trip_s: f64) -> Self {
        Self {
            up: Timer::at(0.0),
            down: Countdown::from(0),
            flight: Timer::at(0.0),
            trip: Timer::at(trip_s),
        }
    }

    /// Starts and stops the two that go with the flight, where the aircraft `was` and `is`. One
    /// that is found flying when the unit comes on counts from there (assumed).
    pub(crate) fn follow(&mut self, was: Option<Place>, is: Option<Place>) {
        match (was, is) {
            (None | Some(Place::Ground), Some(Place::Air)) => {
                self.flight.reset();
                self.flight.runs = true;
                self.trip.runs = true;
            }
            (Some(Place::Air), Some(Place::Ground)) => {
                self.flight.runs = false;
                self.trip.runs = false;
            }
            _ => {}
        }
    }

    /// Lets `dt_s` go by, and says whether the one that counts down has come to its end.
    pub(crate) fn pass(&mut self, dt_s: f64) -> bool {
        self.up.pass(dt_s);
        self.flight.pass(dt_s);
        self.trip.pass(dt_s);
        self.down.pass(dt_s)
    }
}
