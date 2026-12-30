//! The voice: a formant synthesizer of speech for the phrases an aircraft says.
//!
//! A phrase is a list of speech sounds with their lengths and the melody over them. From it
//! come the positions of the vocal tract's resonances from one millisecond to the next,
//! which pass through each other as the tongue would move them, and how loud the voice, the
//! breath and the hiss of a narrow place are. A pulse like that of the vocal folds then runs
//! through those resonances one after another, and noise through bands of its own beside
//! them: the arrangement D. H. Klatt described in "Software for a cascade/parallel formant
//! synthesizer" (J. Acoust. Soc. Am. 67, 1980).

mod consonants;
mod glide;
mod melody;
mod movement;
mod phone;
mod phrases;
mod resample;
mod source;
mod speaker;
#[cfg(test)]
mod tests;
mod tract;
mod vowels;
mod words;

use alloc::vec::Vec;

use sim3x_avionics::sensed::Word;
use sim3x_avionics::suite::alerts::Sound;

use crate::hiss::Band;
use crate::sentence::Piece;
use movement::Movement;
use phone::Say;
use phrases::phrase;
use source::{Folds, Hiss};
use speaker::ANNOUNCER;
use speaker::{SPEAKER, Speaker};
use tract::Tract;

/// Samples a second the voice is made at, whatever rate it is asked for: the resonances
/// then sound the same everywhere.
const RATE_HZ: u32 = 24_000;
/// Samples between two positions of the tract.
const STEP: usize = 24;
/// How loud a phrase is on average, the middle of the root of its mean square.
const LOUD: f64 = 0.16;

/// The words of a phrase.
type Phrase = &'static [&'static [Say]];

/// What is said of `sound`; nothing of one that is a tone.
fn said(sound: Sound) -> Vec<Say> {
    let words = || phrase(sound).iter().copied().flatten().copied();
    glide::said(sound).unwrap_or_else(|| words().collect())
}

/// The samples of the voice that says `sound`, at `rate_hz`.
pub(crate) fn alert(sound: Sound, rate_hz: u32) -> Vec<f32> {
    say(&SPEAKER, &[&said(sound)], rate_hz)
}

/// The samples of the voice alert "leaving altitude" at `rate_hz`
/// (190-01499-00 Rev. H, sec. 3.3).
#[must_use]
pub fn leaving_altitude(rate_hz: u32) -> Vec<f32> {
    say(&SPEAKER, phrases::LEAVING_ALTITUDE, rate_hz)
}

/// The samples of a `piece` of a sentence in the same voice, at `rate_hz`.
pub(crate) fn piece(piece: Piece, rate_hz: u32) -> Vec<f32> {
    say(&SPEAKER, &[&glide::piece(piece)], rate_hz)
}

/// The samples of `phrase` at `rate_hz`, as `speaker` says it.
fn say(speaker: &Speaker, phrase: &[&[Say]], rate_hz: u32) -> Vec<f32> {
    let said: Vec<Say> = phrase.iter().copied().flatten().copied().collect();
    let movement = Movement::of(&said, speaker);
    let mut tract = Tract::of(speaker);
    let mut folds = Folds::of(speaker);
    let mut hiss = Hiss::default();
    let mut samples = Vec::new();
    for position in movement.positions() {
        tract.take(&position);
        for _ in 0..STEP {
            let (pulse, open) = folds.next(position.pitch_hz);
            samples.push(tract.next(pulse, open, &mut hiss));
        }
    }
    even_out(&mut samples);
    resample::to_rate(&samples, RATE_HZ, rate_hz)
}

/// The samples of a `word` of an airport's broadcast at `rate_hz`, as a radio gives it.
pub(crate) fn broadcast(word: Word, rate_hz: u32) -> Vec<f32> {
    let sounds = words::sounds(word);
    if sounds.is_empty() {
        return Vec::new();
    }
    let mut samples = say(&ANNOUNCER, &[&sounds], rate_hz);
    let mut band = Band::default();
    for sample in &mut samples {
        *sample = band.next(f64::from(*sample), f64::from(rate_hz)) as f32;
    }
    samples
}

/// Makes the phrase as loud as the others, and rounds off its highest peaks: a voice that
/// is to be understood over an engine has few of them.
fn even_out(samples: &mut [f64]) {
    let sum: f64 = samples.iter().map(|s| s * s).sum();
    let spoken = samples.iter().filter(|s| s.abs() > 1.0e-4).count().max(1);
    let gain = LOUD / libm::sqrt(sum / spoken as f64).max(1.0e-9);
    for sample in samples {
        *sample = libm::tanh(*sample * gain * 1.2) / 1.2;
    }
}
