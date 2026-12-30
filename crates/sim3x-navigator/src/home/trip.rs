//! The timer of the trip and the time of departure (190-01004-03 Rev. P, sec. 14.2).
//!
//! Neither is started with a key. The crew only chooses what starts them, and leads them back.
//! What it does in these cases no document that was searched tells, and is assumed: the time in
//! the air is counted over several flights, the first start of the chosen kind stays that of the
//! departure until the crew sets it to now, and while the unit does not know how fast the aircraft
//! is it stays in the air or on the ground.

use serde::{Deserialize, Serialize};
use sim3x_lines::Seconds;

use crate::choices::choices;
use crate::clock::Clock;
use crate::navigator::Navigator;

use super::TimerTime;

choices!(
    /// What starts one of them.
    TimerStart {
        /// The unit gets power.
        PowerOn => "Power On",
        /// The aircraft leaves the ground: it is faster than the installer has set.
        InAir => "In Air",
    }
);

impl TimerStart {
    const fn other(self) -> Self {
        match self {
            Self::PowerOn => Self::InAir,
            Self::InAir => Self::PowerOn,
        }
    }
}

/// What the crew has chosen. That it stays without power is assumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TripSettings {
    /// What lets the timer run.
    pub timer: TimerStart,
    /// What makes a time that of the departure.
    pub departure: TimerStart,
}

impl Default for TripSettings {
    /// Those of the figure (fig. 14-12).
    fn default() -> Self {
        Self {
            timer: TimerStart::InAir,
            departure: TimerStart::PowerOn,
        }
    }
}

/// A key on the page for them (fig. 14-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TripTouch {
    /// 'Criteria' of the timer.
    TimerStart,
    /// 'Reset Timer'.
    ResetTimer,
    /// 'Criteria' of the departure.
    DepartureStart,
    /// 'Reset Time'.
    ResetTime,
}

/// Something that happened, maybe before the unit knew the time.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Moment {
    /// So many seconds ago.
    Ago(f64),
    /// At this time.
    At(Seconds),
}

impl Moment {
    const NOW: Self = Self::Ago(0.0);

    fn pass(&mut self, step_s: f64, utc: Option<Seconds>) {
        if let Self::Ago(for_s) = self {
            *for_s += step_s;
        }
        if let Some(at) = self.at(utc) {
            *self = Self::At(at);
        }
    }

    fn at(self, utc: Option<Seconds>) -> Option<Seconds> {
        match self {
            Self::Ago(for_s) => Seconds::new(utc?.get() - for_s).ok(),
            Self::At(at) => Some(at),
        }
    }
}

/// Both of them, since the unit has power.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Trip {
    is_in_air: bool,
    /// How long the timer has run, seconds.
    ran_s: f64,
    /// The start of the unit, or the time to which the crew has set it.
    powered: Option<Moment>,
    /// The first time that the aircraft left the ground, or that as well.
    left: Option<Moment>,
}

impl Default for Trip {
    fn default() -> Self {
        Self {
            is_in_air: false,
            ran_s: 0.0,
            powered: Some(Moment::NOW),
            left: None,
        }
    }
}

impl Trip {
    /// `is_in_air` and `utc` are what the unit knows now.
    fn pass(
        &mut self,
        step_s: f64,
        set: TripSettings,
        is_in_air: Option<bool>,
        utc: Option<Seconds>,
    ) {
        for moment in [&mut self.powered, &mut self.left].into_iter().flatten() {
            moment.pass(step_s, utc);
        }
        self.is_in_air = is_in_air.unwrap_or(self.is_in_air);
        if self.is_in_air {
            self.left.get_or_insert(Moment::NOW);
        }
        if set.timer == TimerStart::PowerOn || self.is_in_air {
            self.ran_s += step_s;
        }
    }

    /// The aircraft was in the air when its speed was last known.
    pub(crate) const fn is_in_air(&self) -> bool {
        self.is_in_air
    }

    pub(crate) fn time(self) -> TimerTime {
        TimerTime::over(self.ran_s)
    }

    fn departure(self, set: TripSettings, utc: Option<Seconds>) -> Option<Seconds> {
        match set.departure {
            TimerStart::PowerOn => self.powered,
            TimerStart::InAir => self.left,
        }?
        .at(utc)
    }

    fn set_departure(&mut self, set: TripSettings) {
        let departure = match set.departure {
            TimerStart::PowerOn => &mut self.powered,
            TimerStart::InAir => &mut self.left,
        };
        *departure = Some(Moment::NOW);
    }
}

impl Navigator {
    /// Goes on with both of them.
    pub(crate) fn pass_trip(&mut self, step_s: f64) {
        let report = self.position();
        let speed = report.and_then(|report| report.ground_speed);
        let is_in_air = speed.map(|speed| speed.get() > self.setup.in_air_kt);
        let utc = report.and_then(|report| report.utc);
        let set = self.memory.trip;
        self.session.trip.pass(step_s, set, is_in_air, utc);
    }

    pub(crate) fn touch_trip(&mut self, touch: TripTouch) {
        let set = &mut self.memory.trip;
        let trip = &mut self.session.trip;
        // That these two keys lead from the one to the other at once is assumed.
        match touch {
            TripTouch::TimerStart => set.timer = set.timer.other(),
            TripTouch::DepartureStart => set.departure = set.departure.other(),
            TripTouch::ResetTimer => trip.ran_s = 0.0,
            TripTouch::ResetTime => trip.set_departure(*set),
        }
    }

    /// When the aircraft departed. None before that, and until the unit knows the time.
    pub(crate) fn departure(&self) -> Option<Clock> {
        let utc = self.position().and_then(|report| report.utc);
        let departure = self.session.trip.departure(self.memory.trip, utc)?;
        Some(self.written_as_time(departure))
    }
}
