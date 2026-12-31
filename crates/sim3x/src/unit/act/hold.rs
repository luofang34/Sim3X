//! Actions for the touchscreen user-defined hold editor popup.

use super::super::state::HoldTarget;
use super::NumberFor;

/// User interactions on the Hold editor popup and its keypads.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum HoldAct {
    /// Opens the Hold editor for `target`, seeded from current flight state.
    Open(HoldTarget),
    /// Opens a numeric keypad prefilled from the current hold draft.
    Edit(NumberFor),
    /// Toggles entered course direction between inbound and outbound.
    ToggleWay,
    /// Toggles turn direction between right and left.
    ToggleTurn,
    /// Toggles leg sizing between time and distance.
    ToggleLegs,
    /// Sets entered course in degrees magnetic.
    SetCourse(f64),
    /// Sets leg duration in seconds.
    SetTime(u16),
    /// Sets leg distance in nautical miles.
    SetDistance(f64),
    /// Sets or clears expected further clearance time (minutes after midnight UTC).
    SetEfc(Option<u16>),
    /// Validates and sends the hold command (`PlanEdit::Hold` or `PlanCommand::DirectToHold`).
    Load,
}
