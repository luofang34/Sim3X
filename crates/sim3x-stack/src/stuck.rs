//! Talk keys that are held too long.

use sim3x_avionics::sensed::units::ComFault;
use sim3x_lines::ComState;

/// What the display reads of them, as the radio tells it in `state`.
pub(crate) fn stuck(state: &ComState) -> Option<ComFault> {
    match (state.pilot_key.is_some(), state.copilot_key.is_some()) {
        (true, true) => Some(ComFault::BothKeysStuck),
        (true, false) => Some(ComFault::PilotKeyStuck),
        (false, true) => Some(ComFault::CopilotKeyStuck),
        (false, false) => None,
    }
}
