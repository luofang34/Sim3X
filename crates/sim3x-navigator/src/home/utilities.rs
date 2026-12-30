//! The page with the utilities, and those behind it (sec. 14).

use sim3x_lines::Refused;

use super::{
    AirInput, AirTouch, ChecklistPage, ChecklistTouch, DatePage, DescentPage, DescentTouch,
    FuelPage, FuelTouch, PredictionTouch, REMINDER_PLACES, ROWS_IN_VIEW, ReminderPage,
    ReminderTouch, StretchPage, StretchTouch, TimeOf, TimePage, TimerDirection, TimerTime,
    TripPlanPage, TripPlanTouch, TripTouch, WhenTouch,
};
use crate::name::NameEntry;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::Page;
use crate::scroll::Scroll;
use crate::view::LINES_IN_VIEW;

/// Keys that stand side by side (fig. 14-1).
const COLUMNS: usize = 3;

/// A row of the keys.
pub type UtilityRow = [Option<UtilityKey>; COLUMNS];

/// A key of the page with the utilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UtilityKey {
    /// The planning of a descent.
    VerticalPlan,
    /// The planning of a trip.
    TripPlan,
    /// The planning of the fuel.
    FuelPlan,
    /// Density altitude, true airspeed and winds.
    AirData,
    /// Whether satellites will be there.
    Prediction,
    /// The timers.
    Timers,
    /// Messages at a time.
    ScheduledMessages,
    /// Checklists.
    Checklists,
    /// What is written of the flight.
    Logs,
    /// Locks the screen for a cloth.
    CleanScreen,
}

impl UtilityKey {
    /// Every key, row by row (fig. 14-1).
    pub const ROWS: [UtilityRow; 4] = [
        [
            Some(Self::VerticalPlan),
            Some(Self::TripPlan),
            Some(Self::FuelPlan),
        ],
        [
            Some(Self::AirData),
            Some(Self::Prediction),
            Some(Self::Timers),
        ],
        [
            Some(Self::ScheduledMessages),
            Some(Self::Checklists),
            Some(Self::Logs),
        ],
        [None, Some(Self::CleanScreen), None],
    ];

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VerticalPlan => "VCALC",
            Self::TripPlan => "Trip Planning",
            Self::FuelPlan => "Fuel Planning",
            Self::AirData => "DALT / TAS / Winds",
            Self::Prediction => "RAIM Prediction",
            Self::Timers => "Flight Timers",
            Self::ScheduledMessages => "Scheduled Messages",
            Self::Checklists => "Checklists",
            Self::Logs => "Logs",
            Self::CleanScreen => "Clean Screen",
        }
    }
}

/// What is touched on one of these pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UtilityTouch {
    /// A key of the page with all of them.
    Key(UtilityKey),
    /// 'Direction' of the timer.
    Direction,
    /// 'Start' or 'Stop'.
    Run,
    /// 'Reset Timer' or 'Preset Timer'.
    Return,
    /// 'Preset'.
    Preset,
    /// 'Trip / DEP Timers' or 'Generic Timer'.
    OtherTimers,
    /// A key of the timer of the trip or of the departure.
    Trip(TripTouch),
    /// A key of the vertical calculator.
    Descent(DescentTouch),
    /// A key of the page for density altitude, true airspeed and winds.
    Air(AirTouch),
    /// A key of the page for the fuel.
    Fuel(FuelTouch),
    /// A key of the page for a trip.
    TripPlan(TripPlanTouch),
    /// Something that has to do with the stretch which the crew plans.
    Stretch(StretchTouch),
    /// A key of the page that tells whether satellites will be there.
    Prediction(PredictionTouch),
    /// Something that has to do with a message that the crew writes for itself.
    Reminder(ReminderTouch),
    /// Something that has to do with electronic checklists (sec. 14.9).
    Checklist(ChecklistTouch),
    /// Something that has to do with a day or a time.
    When(WhenTouch),
    /// 'Compute Data' or 'Edit Input Data'.
    Compute,
}

/// One of these pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum UtilityPage {
    /// The one with all of them.
    Menu(Scroll),
    /// The vertical calculator.
    Descent(DescentPage),
    /// The timer.
    Timers,
    /// The keypad for its preset.
    Preset(NumberEntry),
    /// The timer of the trip and the time of departure.
    Trip,
    /// What density altitude, true airspeed and winds are worked out from.
    Air,
    /// The keypad for one of those values, and whether it is below zero.
    AirEntry(AirInput, NumberEntry, bool),
    /// What is worked out.
    AirResults,
    /// The planning of the fuel.
    Fuel(FuelPage),
    /// The planning of a trip.
    TripPlan(TripPlanPage),
    /// A list for the stretch that the crew plans.
    Stretch(StretchPage),
    /// Whether satellites will be there.
    Prediction,
    /// The messages that it writes for itself.
    Reminders(ReminderPage),
    /// Electronic checklists (sec. 14.9).
    Checklist(ChecklistPage),
    /// Read-only flight log viewer (sec. 14).
    Logs(Scroll),
    /// The day of something that the crew plans.
    Date(DatePage),
    /// The keypad for its time.
    Time(TimePage),
}

impl UtilityPage {
    const ROWS: usize = UtilityKey::ROWS.len();

    /// What is typed on it, if it is a keypad.
    pub(crate) const fn entry(&self) -> Option<&NumberEntry> {
        match self {
            Self::Preset(entry)
            | Self::AirEntry(_, entry, _)
            | Self::Descent(DescentPage::Number(_, entry, _))
            | Self::Fuel(FuelPage::Number(_, entry))
            | Self::TripPlan(TripPlanPage::GroundSpeed(entry))
            | Self::Reminders(ReminderPage::Timer(entry))
            | Self::Time(TimePage { entry, .. }) => Some(entry),
            _ => None,
        }
    }

    /// The same, to go on with.
    pub(crate) const fn entry_mut(&mut self) -> Option<&mut NumberEntry> {
        match self {
            Self::Preset(entry)
            | Self::AirEntry(_, entry, _)
            | Self::Descent(DescentPage::Number(_, entry, _))
            | Self::Fuel(FuelPage::Number(_, entry))
            | Self::TripPlan(TripPlanPage::GroundSpeed(entry))
            | Self::Reminders(ReminderPage::Timer(entry))
            | Self::Time(TimePage { entry, .. }) => Some(entry),
            _ => None,
        }
    }

    /// The words that are typed on it, if it is a keyboard.
    pub(crate) const fn words_mut(&mut self) -> Option<&mut NameEntry<REMINDER_PLACES>> {
        match self {
            Self::Reminders(ReminderPage::Words(entry)) => Some(entry),
            _ => None,
        }
    }

    /// Whether it is a keypad or a keyboard.
    pub(crate) const fn is_typed_on(&self) -> bool {
        self.entry().is_some() || matches!(self, Self::Reminders(ReminderPage::Words(_)))
    }

    /// Takes the last sign back.
    pub(crate) fn erase(&mut self) -> Result<(), Refused> {
        if let Some(words) = self.words_mut() {
            words.erase();
        } else {
            self.entry_mut().ok_or(Refused::KeyInhibited)?.erase();
        }
        Ok(())
    }

    /// Whether the way back from it drops something. The page on which a message is written says
    /// so from the beginning (fig. 14-50).
    pub(crate) fn is_changed(&self) -> bool {
        match self {
            Self::Reminders(ReminderPage::Draft) => true,
            Self::Reminders(ReminderPage::Words(entry)) => entry.is_changed(),
            _ => self.entry().is_some_and(NumberEntry::is_changed),
        }
    }

    /// Whether it has 'Enter'.
    pub(crate) const fn has_enter(&self) -> bool {
        self.entry().is_some()
            || matches!(
                self,
                Self::Date(DatePage { list: None, .. })
                    | Self::Reminders(ReminderPage::Draft | ReminderPage::Words(_))
            )
    }

    /// Which side of nothing or half of the day is typed, where a key changes that.
    pub(crate) const fn side_mut(&mut self) -> Option<&mut bool> {
        match self {
            Self::AirEntry(input, _, is_minus) if input.has_sides() => Some(is_minus),
            Self::Descent(DescentPage::Number(number, _, is_minus)) if number.has_sides() => {
                Some(is_minus)
            }
            Self::Time(TimePage { is_after_noon, .. }) => is_after_noon.as_mut(),
            _ => None,
        }
    }

    /// Where the list on it stands, if it has one.
    pub(crate) const fn scroll_mut(&mut self) -> Option<&mut Scroll> {
        match self {
            Self::Menu(scroll)
            | Self::Descent(DescentPage::Targets(scroll))
            | Self::Stretch(StretchPage::Plans(scroll) | StretchPage::Legs(scroll))
            | Self::Reminders(ReminderPage::List(scroll))
            | Self::Checklist(
                ChecklistPage::List(scroll)
                | ChecklistPage::Groups(scroll)
                | ChecklistPage::Lists(scroll),
            )
            | Self::Logs(scroll)
            | Self::Date(DatePage {
                list: Some((_, scroll)),
                ..
            }) => Some(scroll),
            _ => None,
        }
    }
}

/// The rows in view on a page that stands at `scroll`.
pub(crate) fn rows_in_view(scroll: Scroll) -> [UtilityRow; ROWS_IN_VIEW] {
    let first = scroll.first(UtilityPage::ROWS, ROWS_IN_VIEW);
    let mut rows = UtilityKey::ROWS.into_iter().skip(first);
    core::array::from_fn(|_| rows.next().unwrap_or_default())
}

impl Navigator {
    pub(crate) fn touch_utility(&mut self, touch: UtilityTouch) -> Result<(), Refused> {
        let Page::Utilities(page) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        match (page, touch) {
            (UtilityPage::Menu(_), UtilityTouch::Key(key)) => self.open_utility_key(key),
            (UtilityPage::Timers, UtilityTouch::OtherTimers) => {
                self.turn_to_timers(UtilityPage::Trip)
            }
            (UtilityPage::Trip, UtilityTouch::OtherTimers) => {
                self.turn_to_timers(UtilityPage::Timers)
            }
            (UtilityPage::Timers, touch) => self.work_timer(touch),
            (UtilityPage::Trip, UtilityTouch::Trip(touch)) => {
                self.touch_trip(touch);
                Ok(())
            }
            (UtilityPage::Descent(page), UtilityTouch::Descent(touch)) => {
                self.touch_descent(page, touch)
            }
            (UtilityPage::Air, UtilityTouch::Air(touch)) => self.touch_air(touch),
            (UtilityPage::Air, UtilityTouch::Compute) => {
                self.open_utility(UtilityPage::AirResults);
                Ok(())
            }
            (UtilityPage::Fuel(FuelPage::Shown), UtilityTouch::Compute) => {
                self.open_utility(UtilityPage::Fuel(FuelPage::Results));
                Ok(())
            }
            (
                UtilityPage::AirResults
                | UtilityPage::Fuel(FuelPage::Results)
                | UtilityPage::TripPlan(TripPlanPage::Results),
                UtilityTouch::Compute,
            ) => self.go_back(),
            (UtilityPage::Fuel(FuelPage::Shown), UtilityTouch::Fuel(touch)) => {
                self.touch_fuel(touch)
            }
            (page, UtilityTouch::Stretch(touch)) => self.touch_stretch(page, touch),
            (UtilityPage::TripPlan(TripPlanPage::Shown), touch) => self.work_trip_plan(touch),
            (UtilityPage::Prediction, UtilityTouch::Prediction(touch)) => {
                self.touch_prediction(touch)
            }
            (UtilityPage::Prediction, UtilityTouch::When(touch)) => {
                self.open_time(TimeOf::Arrival, touch)
            }
            (UtilityPage::Date(page), UtilityTouch::When(touch)) => self.touch_date(page, touch),
            (UtilityPage::Reminders(page), UtilityTouch::Reminder(touch)) => {
                self.touch_reminders(page, touch)
            }
            (UtilityPage::Checklist(page), UtilityTouch::Checklist(touch)) => {
                self.touch_checklists(page, touch)
            }
            (UtilityPage::Reminders(ReminderPage::Draft), UtilityTouch::When(touch))
                if !self.session.draft.reminder.has_timer() =>
            {
                self.open_time(TimeOf::Reminder, touch)
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    fn open_utility_key(&mut self, key: UtilityKey) -> Result<(), Refused> {
        let page = match key {
            UtilityKey::CleanScreen => {
                self.session.pages.open(Page::Cleaning);
                return Ok(());
            }
            UtilityKey::VerticalPlan => UtilityPage::Descent(DescentPage::Shown),
            UtilityKey::Timers => UtilityPage::Timers,
            UtilityKey::AirData => UtilityPage::Air,
            UtilityKey::FuelPlan => UtilityPage::Fuel(FuelPage::Shown),
            UtilityKey::TripPlan => UtilityPage::TripPlan(TripPlanPage::Shown),
            UtilityKey::Prediction => UtilityPage::Prediction,
            UtilityKey::ScheduledMessages => {
                UtilityPage::Reminders(ReminderPage::List(Scroll::default()))
            }
            UtilityKey::Checklists => {
                UtilityPage::Checklist(ChecklistPage::List(Scroll::default()))
            }
            UtilityKey::Logs => UtilityPage::Logs(Scroll::default()),
        };
        self.open_utility(page);
        Ok(())
    }

    fn work_trip_plan(&mut self, touch: UtilityTouch) -> Result<(), Refused> {
        match touch {
            UtilityTouch::Compute => {
                self.open_utility(UtilityPage::TripPlan(TripPlanPage::Results));
                Ok(())
            }
            UtilityTouch::TripPlan(touch) => self.touch_trip_plan(touch),
            UtilityTouch::When(touch) => self.open_time(TimeOf::Departure, touch),
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// How many rows the list on `page` has, and how many of them are in view.
    pub(crate) fn utility_rows(&self, page: UtilityPage) -> [usize; 2] {
        match page {
            UtilityPage::Menu(_) => [UtilityPage::ROWS, ROWS_IN_VIEW],
            UtilityPage::Descent(DescentPage::Targets(_)) => [self.targets(), LINES_IN_VIEW],
            UtilityPage::Stretch(StretchPage::Plans(_)) => [self.stretch_plans(), LINES_IN_VIEW],
            UtilityPage::Stretch(StretchPage::Legs(_)) => [self.stretch_lines(), LINES_IN_VIEW],
            UtilityPage::Date(page) => [self.values_in_list(page), LINES_IN_VIEW],
            UtilityPage::Reminders(ReminderPage::List(_)) => {
                [self.reminders().count(), LINES_IN_VIEW]
            }
            UtilityPage::Checklist(page) => self.checklist_rows(page),
            UtilityPage::Logs(scroll) => self.log_rows(scroll),
            _ => [0; 2],
        }
    }

    /// 'Enter' on one of the pages.
    pub(crate) fn enter_utility(&mut self, page: UtilityPage) -> Result<(), Refused> {
        match page {
            UtilityPage::Preset(entry) => self.enter_preset(&entry),
            UtilityPage::AirEntry(input, entry, is_minus) => {
                self.enter_air(input, &entry, is_minus)
            }
            UtilityPage::Descent(DescentPage::Number(number, entry, is_minus)) => {
                self.enter_descent(number, &entry, is_minus)
            }
            UtilityPage::Fuel(FuelPage::Number(number, entry)) => {
                self.enter_fuel_number(number, &entry)
            }
            UtilityPage::TripPlan(TripPlanPage::GroundSpeed(entry)) => {
                self.enter_trip_speed(&entry)
            }
            UtilityPage::Date(page) if page.list.is_none() => self.enter_date(page),
            UtilityPage::Time(page) => self.enter_time(page),
            UtilityPage::Reminders(page) => self.enter_reminder(page),
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// Puts `page` in the place of the one that is shown.
    pub(super) fn show_utility(&mut self, page: UtilityPage) {
        self.session.pages.shown = Page::Utilities(page);
    }

    /// Back over the pages on which a waypoint was looked for.
    pub(super) fn back_to_utilities(&mut self) -> Result<(), Refused> {
        while !matches!(self.session.pages.shown, Page::Utilities(_)) {
            if !self.session.pages.back() {
                return Err(Refused::KeyInhibited);
            }
        }
        Ok(())
    }

    pub(super) fn open_utility(&mut self, page: UtilityPage) {
        self.session.pages.open(Page::Utilities(page));
    }

    /// The way back leads from either page to the one with the utilities.
    fn turn_to_timers(&mut self, page: UtilityPage) -> Result<(), Refused> {
        self.show_utility(page);
        Ok(())
    }

    /// 'Gen Timer', a key that the crew has chosen for a field (table 1-2). That it starts the
    /// timer and stops it is assumed.
    pub(crate) fn run_timer(&mut self) -> Result<(), Refused> {
        self.work_timer(UtilityTouch::Run)
    }

    fn work_timer(&mut self, touch: UtilityTouch) -> Result<(), Refused> {
        let set = &mut self.memory.timer;
        let timer = &mut self.session.timer;
        match touch {
            // That the key leads from the one way to the other at once is assumed.
            UtilityTouch::Direction => {
                timer.turn_round(*set);
                set.direction = match set.direction {
                    TimerDirection::Up => TimerDirection::Down,
                    TimerDirection::Down => TimerDirection::Up,
                };
            }
            UtilityTouch::Run if timer.can_run(*set) => timer.run(),
            UtilityTouch::Return => timer.begin_again(),
            UtilityTouch::Preset => {
                let entry = NumberEntry::of_time(Some(set.preset.in_a_row()), 3);
                self.open_utility(UtilityPage::Preset(entry));
            }
            _ => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    /// 'Enter' on the keypad for the preset. How it is typed is assumed: with the figures of the
    /// hours, the minutes and the seconds in a row.
    fn enter_preset(&mut self, entry: &NumberEntry) -> Result<(), Refused> {
        let row = entry.value().ok_or(Refused::KeyInhibited)?;
        let preset = TimerTime::of_row(row as u32).ok_or(Refused::ValueOutOfRange)?;
        self.memory.timer.preset = preset;
        self.session.pages.back();
        Ok(())
    }
}
