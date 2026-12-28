//! What an instructor has broken of the navigator.

use sim3x_avionics::sensed::failures::{Failure, Failures, NavigatorFailure};
use sim3x_avionics::sensed::units::{ComFault, NavFault};
use sim3x_navigator::Faults;

use super::FIRST;

/// What has failed in the unit itself. What has failed of its lines the display finds, and the
/// unit goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Failed {
    /// It has no supply.
    pub(super) power: bool,
    /// Its radio for speech has none.
    pub(super) com_power: bool,
    /// Nothing leaves that radio.
    pub(super) transmitter: bool,
    /// What it finds itself.
    pub(super) faults: Faults,
}

impl Failed {
    /// What of `failures` has begun after `uptime_s`.
    pub(super) fn of(failures: &Failures, uptime_s: f64) -> Self {
        let mut failed = Self {
            power: false,
            com_power: false,
            transmitter: false,
            faults: Faults::NONE,
        };
        for failure in failures.failed(uptime_s) {
            match failure {
                Failure::Navigator(NavigatorFailure::Lost) => failed.power = true,
                Failure::Com(FIRST, fault) => failed.speech(fault),
                Failure::Nav(FIRST, fault) => failed.receiver(fault),
                _ => {}
            }
        }
        failed
    }

    const fn speech(&mut self, fault: ComFault) {
        let com = &mut self.faults.com;
        match fault {
            ComFault::Silent => self.com_power = true,
            ComFault::Transmitter => self.transmitter = true,
            ComFault::Hot => com.is_hot = true,
            ComFault::LowSupply => com.is_low = true,
            ComFault::PilotKeyStuck
            | ComFault::CopilotKeyStuck
            | ComFault::BothKeysStuck
            | ComFault::Unheard => {}
        }
    }

    /// The receiver has no supply of its own, so one without power is one that has failed.
    const fn receiver(&mut self, fault: NavFault) {
        let Faults {
            nav, glideslope, ..
        } = &mut self.faults;
        match fault {
            NavFault::Silent | NavFault::Failed => nav.is_silent = true,
            NavFault::NeedsService => nav.needs_service = true,
            NavFault::GlideslopeFailed => glideslope.is_silent = true,
            NavFault::GlideslopeNeedsService => glideslope.needs_service = true,
            NavFault::TransferKeyStuck | NavFault::Unheard => {}
        }
    }
}
