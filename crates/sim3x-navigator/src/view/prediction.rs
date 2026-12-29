//! The page that tells whether satellites will be there, and those for a day and a time (sec. 14.3
//! and 14.4.1).

use crate::clock::ToTheMinute;
use crate::day::Day;
use crate::home::{DatePage, DatePart, Prediction, TimeOf, TimePage};
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::plan::Waypoint;
use crate::view::LINES_IN_VIEW;

/// The page (fig. 14-13 and 14-14).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PredictionView {
    /// Where the crew arrives.
    pub waypoint: Option<Waypoint>,
    /// The day on which it does.
    pub date: Option<Day>,
    /// The time.
    pub time: Option<ToTheMinute>,
    /// 'Compute RAIM' does something.
    pub can_compute: bool,
    /// What came of it.
    pub result: PredictionResult,
}

impl PredictionView {
    /// The name of the key for the waypoint.
    pub const WAYPOINT: &str = "Waypoint";
    /// What stands over the key that works it out, and on it.
    pub const NAMES: [&str; 2] = ["RAIM Status", "Compute RAIM"];
}

/// What came of it (190-02327-03 Rev. H, "RAIM Status Indications").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PredictionResult {
    /// Nothing was worked out for what is chosen.
    Unknown,
    /// It is being worked out.
    Computing,
    /// Satellites will be there.
    Available,
    /// They will not.
    Unavailable,
}

impl PredictionResult {
    /// Its words. None stands for dashes.
    pub const fn as_str(self) -> Option<&'static str> {
        match self {
            Self::Unknown => None,
            Self::Computing => Some("Computing"),
            Self::Available => Some("RAIM Available"),
            Self::Unavailable => Some("RAIM Unavailable"),
        }
    }
}

/// The page for a day (fig. 14-19).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DateView {
    /// What the day is for.
    pub of: TimeOf,
    /// The day.
    pub day: Day,
    /// The list over it.
    pub list: Option<DateList>,
}

impl DateView {
    /// The value of a part, as it is written.
    pub fn value(&self, part: DatePart) -> DateValue {
        DateValue(part, part.of(self.day))
    }
}

/// The list for a part of the day, and the values in view with whether that is the chosen one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateList {
    /// The part.
    pub part: DatePart,
    /// The lines.
    pub lines: [Option<(DateValue, bool)>; LINES_IN_VIEW],
}

/// A value of a part of the day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateValue(DatePart, u32);

impl core::fmt::Display for DateValue {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        const MONTHS: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let Self(part, value) = *self;
        let month = MONTHS.get((value as usize).saturating_sub(1));
        match (part, month) {
            (DatePart::Month, Some(name)) => f.write_str(name),
            _ => write!(f, "{value}"),
        }
    }
}

/// The keypad for a time (fig. 14-18).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeView {
    /// What the time is for.
    pub of: TimeOf,
    /// What is typed: the figures of the hours and the minutes in a row.
    pub entry: NumberEntry,
    /// It is in the second half of the day. None while the day has twenty-four hours.
    pub is_after_noon: Option<bool>,
    /// What stands behind it.
    pub zone: &'static str,
}

impl Navigator {
    pub(super) fn prediction_view(&self) -> PredictionView {
        let arrival = &self.session.arrival;
        let clock = self.chosen_time(TimeOf::Arrival);
        let clock = clock.map(|utc| self.written_as_time(utc));
        PredictionView {
            waypoint: arrival.waypoint,
            date: clock.map(|clock| clock.day),
            time: clock.map(ToTheMinute),
            can_compute: self.can_predict(),
            result: match arrival.prediction {
                Prediction::Unknown => PredictionResult::Unknown,
                Prediction::Computing(..) => PredictionResult::Computing,
                Prediction::Available => PredictionResult::Available,
                Prediction::Unavailable => PredictionResult::Unavailable,
            },
        }
    }

    pub(super) fn date_view(&self, page: DatePage) -> DateView {
        let list = page.list.map(|(part, scroll)| DateList {
            part,
            lines: core::array::from_fn(|line| {
                let value = self.value_in(part, scroll, page.day, line)?;
                Some((DateValue(part, value), value == part.of(page.day)))
            }),
        });
        DateView {
            of: page.of,
            day: page.day,
            list,
        }
    }

    pub(super) fn time_view(&self, page: TimePage) -> TimeView {
        TimeView {
            of: page.of,
            entry: page.entry,
            is_after_noon: page.is_after_noon,
            zone: self.memory.settings.time_format.zone(page.is_after_noon),
        }
    }
}
