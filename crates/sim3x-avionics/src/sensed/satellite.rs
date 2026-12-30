//! The satellites that a receiver listens for.

use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

/// The signal whose bar is full, dB-Hz. No guide tells how high a bar stands for a signal, so this
/// is assumed: a receiver that nobody disturbs hears a satellite with 40 to 46.
const FULL_BAR_DB_HZ: f32 = 50.0;
/// The numbers that satellites have of themselves which send corrections, and what is taken off
/// them where they are shown: the 33 to 64 of 190-02472-00 Rev. G, "Viewing GPS receiver status
/// information".
const SENDERS: core::ops::RangeInclusive<u8> = 120..=151;
const TAKEN_OFF: u8 = 87;
/// The last number of a satellite that sends no corrections.
const LAST_WITHOUT: u8 = 32;

/// How far a receiver has got with a satellite, in the order of what it has from it.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum Reception {
    /// It looks for the signal.
    #[default]
    Sought,
    /// It hears the satellite and still gathers what that sends of itself.
    Collecting,
    /// The satellite contradicts the others, and is left out.
    Excluded,
    /// It has all it needs, and makes no use of the satellite.
    Ready,
    /// The position rests on the satellite, or on the corrections that it sends.
    Used,
}

/// A satellite over the horizon. The receiver knows where it stands, whether it hears it or not.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Satellite {
    /// Its number as receivers [show](Self::shown) it: from 33 on it sends corrections.
    pub prn: u8,
    /// Elevation above the horizon, degrees.
    pub elevation_deg: f32,
    /// True azimuth, degrees.
    pub azimuth_deg: f32,
    /// How far its signal stands out of the noise, dB-Hz, while it is heard.
    pub signal_db_hz: Option<f32>,
    /// How far the receiver has got with it.
    pub reception: Reception,
    /// Corrections are used for what it gives.
    pub is_corrected: bool,
}

impl Satellite {
    /// The number under which receivers show the satellite that has the number `own` of itself.
    #[must_use]
    pub fn shown(own: u8) -> u8 {
        if SENDERS.contains(&own) {
            own - TAKEN_OFF
        } else {
            own
        }
    }

    /// How high the bar of its signal stands, zero to one.
    #[must_use]
    pub fn bar(&self) -> f32 {
        let signal = self.signal_db_hz.unwrap_or_default();
        (signal / FULL_BAR_DB_HZ).clamp(0.0, 1.0)
    }

    /// It sends corrections.
    #[must_use]
    pub const fn sends_corrections(&self) -> bool {
        self.prn > LAST_WITHOUT
    }

    /// The position rests on how far away it is. Assumed: what sends corrections gives no such
    /// distance.
    #[must_use]
    pub fn gives_distance(&self) -> bool {
        self.reception == Reception::Used && !self.sends_corrections()
    }

    /// The same for a receiver that uses no corrections.
    #[must_use]
    pub fn without_corrections(mut self) -> Self {
        self.is_corrected = false;
        if self.reception == Reception::Used && self.sends_corrections() {
            self.reception = Reception::Ready;
        }
        self
    }

    /// The same for a receiver that does not hear it.
    #[must_use]
    pub fn unheard(self) -> Self {
        Self {
            signal_db_hz: None,
            reception: Reception::Sought,
            is_corrected: false,
            ..self
        }
    }
}
