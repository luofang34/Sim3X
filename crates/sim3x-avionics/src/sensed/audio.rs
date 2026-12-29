//! What the radios give to the audio panel. That goes over wires of its own, so a radio is heard
//! by what it does and not by what the display knows of it.

use alloc::string::String;
use serde::{Deserialize, Serialize};

use super::Sensed;
use super::units::ComFault;

/// What a radio that tells it itself gives to the audio panel.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RadioAudio {
    /// Of its part for communication; none if nothing at all comes of that.
    pub speech: Option<Speech>,
    /// Of its part for navigation, likewise.
    pub morse: Option<Morse>,
}

/// What a communication radio gives.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Speech {
    /// How loud the radio is set, zero to one.
    pub volume: f32,
    /// Somebody is received on the active frequency.
    pub receives: bool,
    /// The standby frequency is let through as well.
    pub monitors: bool,
    /// The noise of the receiver is let through.
    pub has_noise: bool,
}

/// What a navigation receiver gives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Morse {
    /// How loud the receiver is set, zero to one.
    pub volume: f32,
    /// The station whose identification is let through.
    pub ident: Option<String>,
}

impl Sensed {
    /// Whether a talk key that leads to the communication radio `n`, counted from zero, is held:
    /// also one that is held for so long that the radio ignores it.
    pub(crate) fn is_talk_key_held(&self, n: u8) -> bool {
        let n = usize::from(n);
        let fault = self.units.com.get(n).copied().flatten();
        fault.is_some_and(ComFault::is_key_stuck) || self.com_transmitting.get(n) == Some(&true)
    }

    /// The station whose identification comes to the audio panel from the navigation receiver
    /// `n`, counted from zero.
    #[must_use]
    pub fn identified(&self, n: u8) -> Option<&str> {
        let n = usize::from(n);
        match self.audio.get(n)? {
            Some(told) => told.morse.as_ref()?.ident.as_deref(),
            None => self.nav.get(n)?.as_ref().map(|signal| &*signal.ident),
        }
    }
}
