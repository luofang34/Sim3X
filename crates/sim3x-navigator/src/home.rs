//! The Home page, and the utilities behind it.

mod air;
mod calendar;
mod checklists;
mod descent;
mod fuel_plan;
mod logs;
mod prediction;
mod reminder;
mod stretch;
mod timer;
mod trip;
mod trip_plan;
mod utilities;

pub(crate) use air::{AIR_INPUTS, AirPlan, atmosphere::wind};
pub use air::{AirInput, AirTouch};
pub(crate) use calendar::{DatePage, TimePage};
pub use calendar::{DatePart, TimeOf, WhenTouch};
pub(crate) use checklists::ChecklistPage;
pub use checklists::{
    CHECKLIST_NAME_PLACES, CHECKLIST_RESPONSE_PLACES, CHECKLIST_ROWS, CHECKLIST_TEXT_PLACES,
    ChecklistAnswer, ChecklistAsk, ChecklistAt, ChecklistChoice, ChecklistLine, ChecklistLineKind,
    ChecklistRequest, ChecklistTouch,
};
pub use descent::{AltitudeReference, DescentNumber, DescentSettings, DescentTouch, OffsetSide};
pub(crate) use descent::{Descent, DescentPage, DescentPhase};
pub use fuel_plan::{FuelNumber, FuelTouch};
pub(crate) use fuel_plan::{FuelPage, FuelPlan};
pub use logs::{LOGS_IN_VIEW, LogEntry, LogsAnswer, LogsAsk, LogsView};
pub(crate) use prediction::{Arrival, Prediction};
pub use prediction::{PredictionTouch, SkyAsked, SkyTold};
pub use reminder::{
    REMINDER_PLACES, REMINDERS, Reminder, ReminderKey, ReminderKind, ReminderTouch, Reminders,
};
pub(crate) use reminder::{ReminderDraft, ReminderPage};
pub use stretch::{PlanChoice, StretchMode, StretchSide, StretchTouch};
pub(crate) use stretch::{StretchPage, StretchPlan};
pub(crate) use timer::Timer;
pub use timer::{TimerDirection, TimerSettings, TimerTime};
pub(crate) use trip::Trip;
pub use trip::{TimerStart, TripSettings, TripTouch};
pub use trip_plan::TripPlanTouch;
pub(crate) use trip_plan::{TripPlan, TripPlanPage};
pub use utilities::{UtilityKey, UtilityRow, UtilityTouch};
pub(crate) use utilities::{UtilityPage, rows_in_view};

/// Keys that stand side by side (NHM-001).
pub(crate) const COLUMNS: usize = 4;
/// Rows of them in view (NHM-001).
pub(crate) const ROWS_IN_VIEW: usize = 2;

/// A key of the Home page, which leads to a page or a group of pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HomeKey {
    /// The map.
    Map,
    /// Traffic.
    Traffic,
    /// Terrain.
    Terrain,
    /// Weather.
    Weather,
    /// The page with the course and the data of the leg.
    DefaultNavigation,
    /// The flight plan.
    FlightPlan,
    /// Procedures.
    Procedures,
    /// What is nearest.
    Nearest,
    /// What is known of a waypoint.
    WaypointInfo,
    /// Services.
    Services,
    /// Utilities.
    Utilities,
    /// The setup of the unit.
    System,
}

impl HomeKey {
    /// Every key, row by row (NHM-002 to NHM-004).
    pub const ALL: [Self; 12] = [
        Self::Map,
        Self::Traffic,
        Self::Terrain,
        Self::Weather,
        Self::DefaultNavigation,
        Self::FlightPlan,
        Self::Procedures,
        Self::Nearest,
        Self::WaypointInfo,
        Self::Services,
        Self::Utilities,
        Self::System,
    ];

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Map => "Map",
            Self::Traffic => "Traffic",
            Self::Terrain => "Terrain",
            Self::Weather => "Weather",
            Self::DefaultNavigation => "Default NAV",
            Self::FlightPlan => "Flight Plan",
            Self::Procedures => "PROC",
            Self::Nearest => "Nearest",
            Self::WaypointInfo => "Waypoint Info",
            Self::Services => "Services",
            Self::Utilities => "Utilities",
            Self::System => "System",
        }
    }
}
