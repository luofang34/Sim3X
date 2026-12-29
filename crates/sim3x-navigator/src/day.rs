//! Days of the calendar.

use core::fmt;

use serde::{Deserialize, Serialize};
use sim3x_lines::Seconds;

/// Seconds of a day.
const DAY_S: f64 = 86_400.0;
const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

/// A day in coordinated universal time, counted from the first of 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Day(u32);

impl Day {
    /// The day so many days after the first of January 1970.
    pub const fn new(since_1970: u32) -> Self {
        Self(since_1970)
    }

    /// The day in which this moment lies, seconds since the beginning of 1970.
    pub fn of(utc: Seconds) -> Self {
        Self((utc.get() / DAY_S) as u32)
    }

    /// How many days it is after the first of January 1970.
    pub const fn since_1970(self) -> u32 {
        self.0
    }

    /// How many days it is after `earlier`. Zero if it is not after it.
    pub(crate) const fn since(self, earlier: Self) -> u32 {
        self.0.saturating_sub(earlier.0)
    }

    /// The day with this year, month and day of the month. None if there is none, or if it is
    /// before the first.
    pub(crate) fn from_date([year, month, day]: [u32; 3]) -> Option<Self> {
        if !(1..=12).contains(&month) || !(1..=Self::last_of([year, month])).contains(&day) {
            return None;
        }
        // As in `date`, from March on and in eras.
        let from_march = (month + 9) % 12;
        let year = if month <= 2 {
            year.checked_sub(1)?
        } else {
            year
        };
        let (era, year_of_era) = (year / 400, year % 400);
        let day_of_year = (153 * from_march + 2) / 5 + day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        let days = era.checked_mul(146_097)?.checked_add(day_of_era)?;
        days.checked_sub(719_468).map(Self)
    }

    /// The last day of a month, which is given with its year.
    pub(crate) const fn last_of([year, month]: [u32; 2]) -> u32 {
        let is_longer =
            year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400);
        match month {
            2 if is_longer => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// Year, month and day of the month, both from one.
    pub const fn date(self) -> [u32; 3] {
        // The years are counted from March, so that the day that is put in now and then is the
        // last of its year, and in eras of 400 years, which all have the same days.
        let days = self.0 as u64 + 719_468;
        let era = days / 146_097;
        let day_of_era = days % 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let from_march = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * from_march + 2) / 5 + 1;
        let month = if from_march < 10 {
            from_march + 3
        } else {
            from_march - 9
        };
        let turned = if month <= 2 { 1 } else { 0 };
        [
            (year_of_era + era * 400 + turned) as u32,
            month as u32,
            day as u32,
        ]
    }
}

/// Writes it as the unit does: `23-JUN-16`.
impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [year, month, day] = self.date();
        let name = MONTHS
            .get((month as usize).saturating_sub(1))
            .copied()
            .unwrap_or_default();
        write!(f, "{day:02}-{name}-{:02}", year % 100)
    }
}
