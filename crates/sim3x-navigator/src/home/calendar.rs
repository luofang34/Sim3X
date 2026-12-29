//! The pages on which the crew chooses a day and a time for something that it plans
//! (190-01004-03 Rev. P, sec. 14.3, 14.4.1 and 14.8, fig. 14-18 and 14-19).
//!
//! Until it does the time is the present one (190-02327-03 Rev. H, "Arrival Date & Time"). Both
//! are in the format in which the unit writes the time. Assumed: nothing can be chosen before the
//! time is known, a day that a month does not have becomes the last one of it, the years begin
//! with the one before the present and are twelve, and a time with twelve hours has a key for the
//! half of the day.

use sim3x_lines::{Refused, Seconds};

use crate::clock::Clock;
use crate::day::Day;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::scroll::Scroll;
use crate::view::LINES_IN_VIEW;

use super::{Prediction, UtilityPage};

const YEARS: u32 = 12;
const MONTHS: u32 = 12;

/// What a time is chosen for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeOf {
    /// The arrival where satellites are wanted.
    Arrival,
    /// The departure of a trip.
    Departure,
    /// The moment at which a message is shown.
    Reminder,
}

impl TimeOf {
    /// The names of the day and of the time over the pages on which they are chosen.
    pub const fn titles(self) -> [&'static str; 2] {
        match self {
            Self::Arrival => ["Arrival Date", "Arrival Time"],
            Self::Departure => ["Departure Date", "Departure Time"],
            Self::Reminder => ["Date", "Time"],
        }
    }

    /// Those on their keys (fig. 14-13 and 14-22).
    pub const fn names(self) -> [&'static str; 2] {
        match self {
            Self::Arrival | Self::Reminder => self.titles(),
            Self::Departure => ["Depart Date", "Depart Time"],
        }
    }
}

/// A part of a date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DatePart {
    /// The day of the month.
    Day,
    /// The month.
    Month,
    /// The year.
    Year,
}

impl DatePart {
    /// All, in the order of the page.
    pub const ALL: [Self; 3] = [Self::Day, Self::Month, Self::Year];

    /// Its name, and the title of its list.
    pub const fn names(self) -> [&'static str; 2] {
        match self {
            Self::Day => ["Day", "Select Day"],
            Self::Month => ["Month", "Select Month"],
            Self::Year => ["Year", "Select Year"],
        }
    }

    pub(crate) fn of(self, day: Day) -> u32 {
        let [year, month, day] = day.date();
        match self {
            Self::Day => day,
            Self::Month => month,
            Self::Year => year,
        }
    }

    /// The same day with another value of this part.
    fn put(self, day: Day, value: u32) -> Option<Day> {
        let [year, month, of_month] = day.date();
        let [year, month, of_month] = match self {
            Self::Day => [year, month, value],
            Self::Month => [year, value, of_month],
            Self::Year => [value, month, of_month],
        };
        Day::from_date([year, month, of_month.min(Day::last_of([year, month]))])
    }
}

/// A touch that has to do with a day or a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WhenTouch {
    /// The key of the day.
    Date,
    /// The key of the time.
    Time,
    /// The key of a part of the day.
    Part(DatePart),
    /// A line of the list for one, by its place in view.
    Line(usize),
}

/// The page for the day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DatePage {
    pub(crate) of: TimeOf,
    pub(crate) day: Day,
    /// The list over it, and where that stands.
    pub(crate) list: Option<(DatePart, Scroll)>,
}

/// The keypad for the time. The figures of the hours and the minutes stand in a row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TimePage {
    pub(crate) of: TimeOf,
    pub(crate) entry: NumberEntry,
    /// It is in the second half of the day. None while the day has twenty-four hours.
    pub(crate) is_after_noon: Option<bool>,
}

impl Navigator {
    /// The present moment, as the satellites tell it.
    pub(crate) fn present(&self) -> Option<Seconds> {
        self.position()?.utc
    }

    /// The moment that is chosen, or the present one.
    pub(crate) fn chosen_time(&self, of: TimeOf) -> Option<Seconds> {
        match of {
            TimeOf::Arrival => self.session.arrival.utc.or_else(|| self.present()),
            TimeOf::Departure => self.session.trip_plan.departs.or_else(|| self.present()),
            TimeOf::Reminder => {
                let chosen = self.session.draft.reminder.at();
                chosen.or_else(|| self.event_clock())
            }
        }
    }

    fn choose_time(&mut self, of: TimeOf, day: Day, minutes: u16) -> Result<(), Refused> {
        let settings = &self.memory.settings;
        let utc = Clock::utc_of(day, minutes, settings.time_format, settings.offset_min);
        let utc = utc.ok_or(Refused::ValueOutOfRange)?;
        match of {
            TimeOf::Arrival => {
                self.session.arrival.utc = Some(utc);
                self.session.arrival.prediction = Prediction::Unknown;
            }
            TimeOf::Departure => self.session.trip_plan.departs = Some(utc),
            TimeOf::Reminder => self.session.draft.reminder.set_at(utc),
        }
        self.session.pages.back();
        Ok(())
    }

    /// The key of the day or of the time, on the page with what they are for.
    pub(super) fn open_time(&mut self, of: TimeOf, touch: WhenTouch) -> Result<(), Refused> {
        let utc = self.chosen_time(of).ok_or(Refused::KeyInhibited)?;
        let clock = self.written_as_time(utc);
        self.open_utility(match touch {
            WhenTouch::Date => UtilityPage::Date(DatePage {
                of,
                day: clock.day,
                list: None,
            }),
            WhenTouch::Time => {
                let [hours, minutes] = clock.on_the_dial();
                let is_after_noon = clock.is_after_noon();
                let row = f64::from(hours * 100 + minutes);
                UtilityPage::Time(TimePage {
                    of,
                    entry: NumberEntry::of_time(Some(row), 2),
                    is_after_noon,
                })
            }
            WhenTouch::Part(_) | WhenTouch::Line(_) => return Err(Refused::KeyInhibited),
        });
        Ok(())
    }

    pub(super) fn touch_date(&mut self, page: DatePage, touch: WhenTouch) -> Result<(), Refused> {
        match (page.list, touch) {
            (None, WhenTouch::Part(part)) => {
                let first = self.values_of(part, page.day);
                let nth = part.of(page.day).saturating_sub(first[0]) as usize;
                // The one that is chosen stands in the middle.
                let scroll = Scroll::at(nth.saturating_sub(LINES_IN_VIEW / 2));
                self.open_utility(UtilityPage::Date(DatePage {
                    list: Some((part, scroll)),
                    ..page
                }));
                Ok(())
            }
            (Some((part, scroll)), WhenTouch::Line(line)) => {
                let value = self.value_in(part, scroll, page.day, line);
                let value = value.ok_or(Refused::KeyInhibited)?;
                let day = part.put(page.day, value).ok_or(Refused::ValueOutOfRange)?;
                self.session.pages.back();
                self.show_utility(UtilityPage::Date(DatePage {
                    day,
                    list: None,
                    ..page
                }));
                Ok(())
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// The first value in the list of a part, and how many follow it.
    fn values_of(&self, part: DatePart, day: Day) -> [u32; 2] {
        let [year, month, _] = day.date();
        match part {
            DatePart::Day => [1, Day::last_of([year, month])],
            DatePart::Month => [1, MONTHS],
            DatePart::Year => {
                let [present, ..] = self.clock().map_or(day, |clock| clock.day).date();
                [present.saturating_sub(1), YEARS]
            }
        }
    }

    pub(crate) fn values_in_list(&self, page: DatePage) -> usize {
        page.list.map_or(0, |(part, _)| {
            let [_, count] = self.values_of(part, page.day);
            count as usize
        })
    }

    /// What stands in a line of the list.
    pub(crate) fn value_in(
        &self,
        part: DatePart,
        scroll: Scroll,
        day: Day,
        line: usize,
    ) -> Option<u32> {
        let [first, count] = self.values_of(part, day);
        // Each of the lists has more values than there are lines in view.
        let above = scroll.first(count as usize, LINES_IN_VIEW);
        (line < LINES_IN_VIEW).then(|| first + (above + line) as u32)
    }

    /// 'Enter' on the page for the day. The time stays.
    pub(super) fn enter_date(&mut self, page: DatePage) -> Result<(), Refused> {
        let utc = self.chosen_time(page.of).ok_or(Refused::KeyInhibited)?;
        let minutes = self.written_as_time(utc).minutes();
        self.choose_time(page.of, page.day, minutes)
    }

    /// 'Enter' on the keypad for the time. The day stays.
    pub(super) fn enter_time(&mut self, page: TimePage) -> Result<(), Refused> {
        let utc = self.chosen_time(page.of).ok_or(Refused::KeyInhibited)?;
        let row = page.entry.value().ok_or(Refused::KeyInhibited)? as u16;
        let [hours, minutes] = [row / 100, row % 100];
        let hours = match page.is_after_noon {
            None => Some(hours).filter(|hours| *hours < 24),
            Some(is_after_noon) => Some(hours)
                .filter(|hours| (1..=12).contains(hours))
                .map(|hours| hours % 12 + if is_after_noon { 12 } else { 0 }),
        };
        let hours = hours.filter(|_| minutes < 60);
        let hours = hours.ok_or(Refused::ValueOutOfRange)?;
        let day = self.written_as_time(utc).day;
        self.choose_time(page.of, day, hours * 60 + minutes)
    }
}
