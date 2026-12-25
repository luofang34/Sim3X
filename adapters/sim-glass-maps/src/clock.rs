//! The time and the frames of the maps.

use std::time::Duration;

/// Which frame is drawn, and when.
///
/// The host's clock may stand, or be set back by a replay or a start anew. So a frame is known
/// by its number and not by its time, and the time here goes on from where it was: whatever
/// waits for a time to pass would else wait until the host's clock has caught up.
#[derive(Debug, Default)]
pub(crate) struct Clock {
    host: Duration,
    now: Duration,
    frame: u64,
}

impl Clock {
    /// Begins the next frame, at `host` on the host's clock.
    pub(crate) const fn begin_frame(&mut self, host: Duration) {
        self.now = self.now.saturating_add(host.saturating_sub(self.host));
        self.host = host;
        self.frame = self.frame.wrapping_add(1);
    }

    /// The time of the frame, which never goes back.
    pub(crate) const fn now(&self) -> Duration {
        self.now
    }

    /// The number of the frame.
    pub(crate) const fn frame(&self) -> u64 {
        self.frame
    }
}
