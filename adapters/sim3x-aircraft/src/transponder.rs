//! The transponder's ear for the radars about.
//!
//! It answers those that the simulator has at the real airports, as far as they reach the
//! aircraft over the ground. Nobody there makes anything of the code or the height sent.

use sim_navaids::Listener;
use sim_rf::RfScene;
use sim_transponder::{Mode, Transponder};
use sim3x_avionics::suite::radios::Operation;
use tracing::warn;

/// The unit that answers.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Answering {
    unit: Transponder,
    /// The signals of a radar could not be worked out, and none has been answered since.
    silent: bool,
}

impl Answering {
    /// Whether the transponder, doing what `operation` says, has begun to answer radars since
    /// the last call, with its antenna at `antenna` in the world `around` it. One whose
    /// signals cannot be worked out is silent.
    pub(crate) fn begins(
        &mut self,
        operation: Operation,
        antenna: &Listener,
        around: RfScene<'_>,
    ) -> bool {
        let before = self.unit.replying(antenna.at);
        self.unit.mode = match operation {
            // On the ground it is left to surface radars, which the simulator has not.
            Operation::Standby | Operation::Ground => Mode::Standby,
            Operation::On => Mode::On,
            Operation::Altitude => Mode::Altitude,
        };
        let heard = self
            .unit
            .listen(antenna.at, &antenna.position, antenna.geoid_m, around);
        if let Err(error) = heard {
            if !self.silent {
                warn!(%error, "the transponder is silent");
            }
            self.silent = true;
            return false;
        }
        let begins = !before && self.unit.replying(antenna.at);
        // Between two sweeps nothing is worked out and nothing fails. Only an answer tells
        // that the signals are there again.
        self.silent &= !begins;
        begins
    }
}
