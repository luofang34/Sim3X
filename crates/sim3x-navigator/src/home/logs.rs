//! Read-only flight log viewer under Utilities (190-01004-03 Rev. P, sec. 14).

use crate::home::UtilityPage;
use crate::navigator::Navigator;
use crate::pages::Page;
use crate::scroll::Scroll;
use crate::text::Text;
use crate::view::ScrollKeys;

/// Flights shown at once in the Utilities Logs list.
pub const LOGS_IN_VIEW: usize = 3;

/// Summary of one recorded or active flight for the Utilities Logs page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogEntry {
    /// Departure airport identifier, if known.
    pub from: Text<6>,
    /// Arrival airport identifier, if known (empty while airborne/active).
    pub to: Text<6>,
    /// Distance flown, nautical miles.
    pub distance_nm: f64,
    /// Duration of the flight, seconds.
    pub duration_s: f64,
    /// Whether this flight is still under way.
    pub is_active: bool,
}

/// Request sent to the host for a visible window of flight log entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogsAsk {
    /// Index of the first entry requested (0 = most recent / active flight).
    pub from: usize,
}

/// Host answer to [`Navigator::asks_logs`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogsAnswer {
    /// Total number of flights recorded (including the active flight, if any).
    pub total: usize,
    /// Index of `entries[0]`.
    pub from: usize,
    /// Window of entries starting at `from`.
    pub entries: [Option<LogEntry>; LOGS_IN_VIEW],
}

/// View model for the Utilities Logs page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogsView {
    /// Total number of recorded flights.
    pub total: usize,
    /// Entries currently in view.
    pub entries: [Option<LogEntry>; LOGS_IN_VIEW],
    /// Scroll state for paging through older flights.
    pub scroll: ScrollKeys,
}

impl LogsView {
    /// Page title.
    pub const TITLE: &str = "Flight Log";
}

impl Navigator {
    /// The window of flight log entries asked for while Utilities Logs is shown.
    pub fn asks_logs(&self) -> Option<LogsAsk> {
        let Page::Utilities(UtilityPage::Logs(scroll)) = self.session.pages.shown else {
            return None;
        };
        let total = self.inputs.logs().map_or(0, |logs| logs.total);
        Some(LogsAsk {
            from: scroll.first(total, LOGS_IN_VIEW),
        })
    }

    pub(crate) fn log_rows(&self, scroll: Scroll) -> [usize; 2] {
        let _ = scroll;
        let total = self.inputs.logs().map_or(0, |logs| logs.total);
        [total, LOGS_IN_VIEW]
    }

    pub(crate) fn logs_view(&self, scroll: Scroll) -> LogsView {
        let answer = self.inputs.logs();
        let total = answer.map_or(0, |logs| logs.total);
        let keys = scroll.keys(total, LOGS_IN_VIEW);
        let entries = core::array::from_fn(|line| {
            let answer = answer?;
            let index = keys.first.checked_add(line)?.checked_sub(answer.from)?;
            answer.entries.get(index).copied().flatten()
        });
        LogsView {
            total,
            entries,
            scroll: keys,
        }
    }
}
