//! What makes a glide fail while it is flown.

use serde::{Deserialize, Serialize};

use crate::suite::Suite;
use crate::suite::alerts::Sound;
use crate::suite::fms::Health;

/// An error in what a glide is worked out from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlideFailure {
    /// The position or the altitude is not known.
    Position,
    /// The terrain database cannot be read.
    Terrain,
}

impl GlideFailure {
    /// What the crew reads.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Position => "POSITION DATA ERROR",
            Self::Terrain => "TERRAIN DB ERROR",
        }
    }
}

impl Suite {
    /// The error a glide would fail by now.
    pub(super) fn glide_error(&self) -> Option<GlideFailure> {
        let located = self.sensed.gps.is_some() && self.fms.navigator.health == Health::Working;
        // Without air data there is no altitude.
        if !located || self.flight.altitude_ft.is_none() {
            return Some(GlideFailure::Position);
        }
        let failed = self.sensed.terrain_failed;
        failed.then_some(GlideFailure::Terrain)
    }

    /// Whether the glide that is being flown fails. The crew is told once and looks for a place
    /// to land without it. When the error is over the glide goes on where it was: its airport
    /// may still be the best there is.
    pub(super) fn glide_fails(&mut self) -> bool {
        let error = self.glide_error();
        let Some(active) = &mut self.emergency_glide.active else {
            return false;
        };
        let is_new = error.is_some() && active.failure.is_none();
        active.failure = error;
        if is_new {
            active.looked = false;
            self.alerts.play(Sound::GlideFailed);
        }
        error.is_some()
    }
}
