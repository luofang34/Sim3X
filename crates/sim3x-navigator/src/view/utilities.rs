//! What stands on the pages of the utilities (sec. 14).

use crate::clock::ToTheMinute;
use crate::home::{
    AirInput, LogsView, ROWS_IN_VIEW, TimerDirection, TimerStart, TimerTime, UtilityPage,
    UtilityRow, rows_in_view,
};
use crate::navigator::Navigator;
use crate::number::NumberEntry;

use super::air::{AirResultsView, AirView};
use super::checklists::ChecklistsView;
use super::descent::DescentView;
use super::fuel_plan::FuelView;
use super::prediction::{DateView, PredictionView, TimeView};
use super::reminders::RemindersView;
use super::stretch::StretchList;
use super::trip_plan::TripPlanView;

/// One of the pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UtilitiesView {
    /// The keys in view, row by row.
    Menu([UtilityRow; ROWS_IN_VIEW]),
    /// The vertical calculator.
    Descent(DescentView),
    /// The timer.
    Timers(TimersView),
    /// The keypad for its preset, whose number has the figures of hours, minutes and seconds in a
    /// row.
    Preset(NumberEntry),
    /// The timer of the trip and the time of departure.
    Trip(TripView),
    /// What density altitude, true airspeed and winds are worked out from.
    Air(AirView),
    /// The keypad for one of those values, and whether it is below zero.
    AirEntry(AirInput, NumberEntry, bool),
    /// What is worked out.
    AirResults(AirResultsView),
    /// The planning of the fuel.
    Fuel(FuelView),
    /// What the stretch that the crew plans is chosen from.
    Stretch(StretchList),
    /// Whether satellites will be there.
    Prediction(PredictionView),
    /// The messages that the crew writes for itself.
    Reminders(RemindersView),
    /// Electronic checklists (sec. 14.9).
    Checklists(ChecklistsView),
    /// Read-only flight log viewer (sec. 14).
    Logs(LogsView),
    /// The day of something that the crew plans.
    Date(DateView),
    /// The keypad for its time.
    Time(TimeView),
    /// The planning of a trip.
    TripPlan(TripPlanView),
}

impl UtilitiesView {
    /// The title of the page with the keys.
    pub const TITLE: &str = "Utilities";
}

/// The page with the timer (fig. 14-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimersView {
    /// Which way it counts.
    pub direction: TimerDirection,
    /// From where it counts down.
    pub preset: TimerTime,
    /// Where it stands.
    pub time: TimerTime,
    /// It runs.
    pub is_running: bool,
    /// 'Start' and 'Stop' do something: a timer at nothing cannot count down. That the key is grey
    /// then is assumed.
    pub can_run: bool,
}

impl TimersView {
    /// Its title.
    pub const TITLE: &str = "Utilities - Flight Timers";
    /// The names of the key for the way, of that for the preset and of the timer.
    pub const NAMES: [&str; 3] = ["Direction", "Preset", "Generic Timer"];

    /// What stands on the key that starts it and on the one that leads it back.
    pub const fn words(&self) -> [&'static str; 2] {
        let run = if self.is_running { "Stop" } else { "Start" };
        let back = match self.direction {
            TimerDirection::Up => "Reset Timer",
            TimerDirection::Down => "Preset Timer",
        };
        [run, back]
    }
}

/// The page with the timer of the trip and the time of departure (fig. 14-12). Its title is that of
/// the other timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TripView {
    /// What lets the timer run.
    pub timer_start: TimerStart,
    /// How long it has run.
    pub time: TimerTime,
    /// What makes a time that of the departure.
    pub departure_start: TimerStart,
    /// The time of departure. None stands for dashes.
    pub departure: Option<ToTheMinute>,
}

impl TripView {
    /// The name of either key for what starts it.
    pub const START: &str = "Criteria";
    /// The names of the timer and of the departure, and what stands on the key that leads each
    /// back.
    pub const NAMES: [[&str; 2]; 2] = [
        ["Trip Timer", "Reset Timer"],
        ["Departure Time", "Reset Time"],
    ];
}

impl Navigator {
    pub(super) fn utilities_view(&self, page: UtilityPage) -> UtilitiesView {
        match page {
            UtilityPage::Menu(scroll) => UtilitiesView::Menu(rows_in_view(scroll)),
            UtilityPage::Descent(page) => UtilitiesView::Descent(self.descent_view(page)),
            UtilityPage::Timers => {
                let (timer, set) = (self.session.timer, self.memory.timer);
                UtilitiesView::Timers(TimersView {
                    direction: set.direction,
                    preset: set.preset,
                    time: timer.time(set),
                    is_running: timer.is_running(),
                    can_run: timer.can_run(set),
                })
            }
            UtilityPage::Preset(entry) => UtilitiesView::Preset(entry),
            UtilityPage::Air => UtilitiesView::Air(self.air_view()),
            UtilityPage::AirEntry(input, entry, is_minus) => {
                UtilitiesView::AirEntry(input, entry, is_minus)
            }
            UtilityPage::AirResults => UtilitiesView::AirResults(self.air_results_view()),
            UtilityPage::Fuel(page) => UtilitiesView::Fuel(self.fuel_view(page)),
            UtilityPage::Stretch(page) => UtilitiesView::Stretch(self.stretch_list(page)),
            UtilityPage::Prediction => UtilitiesView::Prediction(self.prediction_view()),
            UtilityPage::Reminders(page) => UtilitiesView::Reminders(self.reminders_view(page)),
            UtilityPage::Checklist(page) => UtilitiesView::Checklists(self.checklists_view(page)),
            UtilityPage::Logs(scroll) => UtilitiesView::Logs(self.logs_view(scroll)),
            UtilityPage::Date(page) => UtilitiesView::Date(self.date_view(page)),
            UtilityPage::Time(page) => UtilitiesView::Time(self.time_view(page)),
            UtilityPage::TripPlan(page) => UtilitiesView::TripPlan(self.trip_plan_view(page)),
            UtilityPage::Trip => {
                let set = self.memory.trip;
                UtilitiesView::Trip(TripView {
                    timer_start: set.timer,
                    time: self.session.trip.time(),
                    departure_start: set.departure,
                    departure: self.departure().map(ToTheMinute),
                })
            }
        }
    }
}
