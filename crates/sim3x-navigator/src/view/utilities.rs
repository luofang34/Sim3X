//! What stands on the pages of the utilities (sec. 14).

use crate::home::{ROWS_IN_VIEW, TimerDirection, TimerTime, UtilityPage, UtilityRow, rows_in_view};
use crate::navigator::Navigator;
use crate::number::NumberEntry;

/// One of the pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UtilitiesView {
    /// The keys in view, row by row.
    Menu([UtilityRow; ROWS_IN_VIEW]),
    /// The timer.
    Timers(TimersView),
    /// The keypad for its preset, whose number has the figures of hours, minutes and seconds in a
    /// row.
    Preset(NumberEntry),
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

impl Navigator {
    pub(super) fn utilities_view(&self, page: UtilityPage) -> UtilitiesView {
        match page {
            UtilityPage::Menu(scroll) => UtilitiesView::Menu(rows_in_view(scroll)),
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
        }
    }
}
