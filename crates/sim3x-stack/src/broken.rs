//! What an instructor has broken of the units.

use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::sensed::failures::{Failure, Failures, StandbyFailure};
use sim3x_avionics::sensed::units::{ComFault, NavFault, TransponderFault};

/// The number of the second radio in the names of the failures.
pub(crate) const SECOND: u8 = 2;

/// What has failed in the units themselves. What has failed of their lines the display finds,
/// and the units go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Broken {
    /// The second radio has no supply. It is one unit, so either half of it that has none leaves
    /// the other without it too.
    pub(crate) second_radio_power: bool,
    /// Its transmitter does not work.
    pub(crate) transmitter: bool,
    /// Its receiver for navigation has failed.
    pub(crate) receiver: bool,
    /// The transponder has no supply.
    pub(crate) transponder_power: bool,
    /// The transponder cannot send.
    pub(crate) replies: bool,
    /// The standby display is dead.
    pub(crate) standby: bool,
    /// Its sensors for attitude and heading have failed.
    pub(crate) standby_attitude: bool,
    /// Its sensors for the air have failed.
    pub(crate) standby_air: bool,
}

impl Broken {
    /// What of `failures` has begun after `uptime_s`.
    pub(crate) fn of(failures: &Failures, uptime_s: f64) -> Self {
        let mut broken = Self::default();
        for failure in failures.failed(uptime_s) {
            match failure {
                Failure::Com(SECOND, ComFault::Silent) | Failure::Nav(SECOND, NavFault::Silent) => {
                    broken.second_radio_power = true;
                }
                Failure::Com(SECOND, ComFault::Transmitter) => broken.transmitter = true,
                Failure::Nav(SECOND, NavFault::Failed) => broken.receiver = true,
                Failure::TransponderPower => broken.transponder_power = true,
                Failure::Transponder(TransponderFault::Failed) => broken.replies = true,
                Failure::Standby(StandbyFailure::Lost) => broken.standby = true,
                Failure::Standby(StandbyFailure::Attitude) => broken.standby_attitude = true,
                Failure::Standby(StandbyFailure::AirData) => broken.standby_air = true,
                _ => {}
            }
        }
        broken
    }
}

/// Takes from `sensed` what does not come from a unit that says nothing, as if its power had
/// failed: the display cannot tell why it is silent.
pub(crate) fn silence(sensed: &mut Sensed, as_if: impl IntoIterator<Item = Failure>) {
    let mut silent = Failures::default();
    for failure in as_if {
        silent.fail(failure);
    }
    silent.apply(sensed);
}
