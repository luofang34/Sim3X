//! What comes to the audio panel from each radio.

use super::Radios;
use crate::sensed::{Sensed, Speech};

impl Radios {
    /// What comes from the communication radio `n`; none if nothing at all does.
    pub(super) fn speech(&self, sensed: &Sensed, n: u8) -> Option<Speech> {
        let n = usize::from(n);
        if let Some(told) = sensed.audio.get(n)? {
            return told.speech;
        }
        if *sensed.units.com_unpowered.get(n)? {
            return None;
        }
        let tuner = self.com.get(n)?;
        let receives = *sensed.com_receiving.get(n)?;
        Some(Speech {
            volume: tuner.volume,
            receives,
            monitors: tuner.monitoring,
            has_noise: tuner.squelch_open && !receives,
        })
    }

    /// How loud the identification of a station comes from the navigation receiver `n`; none if
    /// it lets none through.
    pub(super) fn morse_volume(&self, sensed: &Sensed, n: u8) -> Option<f32> {
        let n = usize::from(n);
        if let Some(told) = sensed.audio.get(n)? {
            let morse = told.morse.as_ref()?;
            return morse.ident.is_some().then_some(morse.volume);
        }
        if *sensed.units.nav_unpowered.get(n)? {
            return None;
        }
        self.nav.get(n).map(|tuner| tuner.volume)
    }
}
