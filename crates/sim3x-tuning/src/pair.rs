//! The two channels of a radio.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

/// The two channels of a radio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pair<T> {
    /// The one in use.
    pub active: T,
    /// The one waiting.
    pub standby: T,
}

impl<T> Pair<T> {
    /// The one waiting comes into use, and the one in use waits.
    pub const fn exchange(&mut self) {
        core::mem::swap(&mut self.active, &mut self.standby);
    }
}
