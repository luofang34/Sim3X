//! Date and time as they stand on the screen.

use core::fmt;

use sim3x_lines::Seconds;

use crate::choices::choices;
use crate::day::Day;
use crate::navigator::Navigator;

/// Minutes of a day.
const DAY_MIN: i64 = 1_440;

choices!(
    /// How the time is written (NSY-018). That it is in UTC before anybody has chosen is
    /// assumed.
    TimeFormat = Utc {
        /// Local time with twelve hours.
        Local12 => "Local 12 hour",
        /// Local time with twenty-four hours.
        Local24 => "Local 24 hour",
        /// Coordinated universal time.
        Utc => "UTC",
    }
);

impl TimeFormat {
    /// What stands behind a time, in the half of the day in which it lies.
    pub(crate) const fn zone(self, is_after_noon: Option<bool>) -> &'static str {
        match (self, is_after_noon) {
            (Self::Utc, _) => "UTC",
            (Self::Local12, Some(false)) => "AM",
            (Self::Local12, Some(true)) => "PM",
            (Self::Local12, None) | (Self::Local24, _) => "LCL",
        }
    }
}

/// A moment as it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    /// The day.
    pub day: Day,
    /// The minutes since the day began.
    minutes: u16,
    seconds: u8,
    format: TimeFormat,
}

impl Clock {
    /// `utc` as it is written, `offset_min` minutes ahead of it for the local formats.
    pub(crate) fn of(utc: Seconds, format: TimeFormat, offset_min: i16) -> Self {
        let whole = utc.get() as i64;
        let offset = match format {
            TimeFormat::Utc => 0,
            TimeFormat::Local12 | TimeFormat::Local24 => i64::from(offset_min),
        };
        let minutes = (whole / 60 + offset).max(0);
        Self {
            day: Day::new(u32::try_from(minutes / DAY_MIN).unwrap_or(u32::MAX)),
            minutes: (minutes % DAY_MIN) as u16,
            seconds: (whole % 60) as u8,
            format,
        }
    }

    /// The moment at which a clock with this format says so many minutes of `day`.
    pub(crate) fn utc_of(
        day: Day,
        minutes: u16,
        format: TimeFormat,
        offset_min: i16,
    ) -> Option<Seconds> {
        let offset = match format {
            TimeFormat::Utc => 0,
            TimeFormat::Local12 | TimeFormat::Local24 => i64::from(offset_min),
        };
        let days = i64::from(day.since(Day::new(0)));
        Seconds::new(((days * DAY_MIN + i64::from(minutes) - offset) * 60) as f64).ok()
    }

    pub(crate) const fn minutes(&self) -> u16 {
        self.minutes
    }

    /// The hours and the minutes that are written.
    pub(crate) const fn on_the_dial(&self) -> [u16; 2] {
        let hours = self.minutes / 60;
        let hours = match self.format {
            TimeFormat::Utc | TimeFormat::Local24 => hours,
            TimeFormat::Local12 => (hours + 11) % 12 + 1,
        };
        [hours, self.minutes % 60]
    }

    /// Whether it is in the second half of the day, if that is written.
    pub(crate) const fn is_after_noon(&self) -> Option<bool> {
        match self.format {
            TimeFormat::Utc | TimeFormat::Local24 => None,
            TimeFormat::Local12 => Some(self.minutes >= 720),
        }
    }

    fn write(&self, f: &mut fmt::Formatter<'_>, seconds: fmt::Arguments<'_>) -> fmt::Result {
        let [hours, minutes] = self.on_the_dial();
        let zone = self.format.zone(self.is_after_noon());
        match self.format {
            TimeFormat::Utc | TimeFormat::Local24 => {
                write!(f, "{hours:02}:{minutes:02}{seconds} {zone}")
            }
            TimeFormat::Local12 => write!(f, "{hours}:{minutes:02}{seconds} {zone}"),
        }
    }
}

impl fmt::Display for Clock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(f, format_args!(":{:02}", self.seconds))
    }
}

/// A moment without its seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToTheMinute(pub Clock);

impl fmt::Display for ToTheMinute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.write(f, format_args!(""))
    }
}

impl Navigator {
    /// Date and time. They come from the satellites and from nothing else (NSY-019, NSY-020).
    pub(crate) fn clock(&self) -> Option<Clock> {
        self.clock_in(Seconds::ZERO)
    }

    /// The same when `later` has gone by.
    pub(crate) fn clock_in(&self, later: Seconds) -> Option<Clock> {
        let utc = Seconds::new(self.position()?.utc?.get() + later.get()).ok()?;
        Some(self.written_as_time(utc))
    }

    /// `utc` as the crew wants it written.
    pub(crate) fn written_as_time(&self, utc: Seconds) -> Clock {
        let settings = &self.memory.settings;
        Clock::of(utc, settings.time_format, settings.offset_min)
    }
}
