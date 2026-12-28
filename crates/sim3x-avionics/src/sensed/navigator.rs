//! The external navigator, as the display hears it.

use serde::{Deserialize, Serialize};

use super::GpsFix;

/// How much of the external navigator reaches the display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NavigatorLink {
    /// All of it.
    #[default]
    Working,
    /// Its flight plan does not: the line that carries it is broken. Its guidance still
    /// comes over the other line.
    PlanLost,
    /// Nothing does: it has failed, or has no power.
    Silent,
}

/// What the display knows of the external navigator.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Navigator {
    /// What of it reaches the display.
    pub link: NavigatorLink,
    /// What comes over the line of its guidance is not what the display is set up for, and
    /// nothing can be made of it.
    pub unreadable: bool,
    /// The position its own receiver gives, which the transponder broadcasts. Where there is
    /// no navigator it is that of a receiver in the transponder.
    pub fix: Option<GpsFix>,
    /// It has lost its position and reckons where the aircraft is from its last course and speed.
    pub dead_reckoning: bool,
    /// It leads along a track beside that of the plan, which its crew has asked for.
    pub parallel_track: bool,
    /// It has a message that its crew has not read.
    pub message: bool,
}
