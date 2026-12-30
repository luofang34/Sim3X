//! The two beeps of the audio panel's recorder, which say that it has nothing older
//! (190-02472-00, "PLAY BUTTON").

use crate::tone::timbre;

/// Their pitch, their loudness, and the seconds each of them and the silence between them take.
const PITCH_HZ: f64 = 880.0;
const LOUD: f64 = 0.4;
const PART_S: f64 = 0.12;

/// The beeps, so many samples after they began.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Beeps(u64);

impl Beeps {
    /// The next sample at `rate_hz`; none once they are over.
    pub(super) fn next(&mut self, rate_hz: f64) -> Option<f64> {
        let second = self.0 as f64 / rate_hz;
        self.0 = self.0.wrapping_add(1);
        let part = second / PART_S;
        // Each swells and fades.
        let within = part - libm::floor(part);
        let shape = (within.min(1.0 - within) * 20.0).min(1.0);
        let beeps = part < 1.0 || part >= 2.0;
        let note = libm::fmod(second * PITCH_HZ, 1.0);
        let sound = LOUD * shape * timbre(note, PITCH_HZ, rate_hz);
        (part < 3.0).then_some(if beeps { sound } else { 0.0 })
    }
}
