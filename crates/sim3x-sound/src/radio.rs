//! What is spoken on the communication radios.

mod beeps;
mod message;
#[cfg(test)]
mod tests;

pub use message::Message;

use crate::bank::Bank;
use beeps::Beeps;
use message::Speech;

/// Seconds the voice takes to come and to go with its volume.
const EDGE_S: f64 = 0.01;

/// How one communication radio is heard.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Radio {
    /// The volume of whoever is received, from zero to one.
    pub voice: f32,
    /// The volume of its noise, while its squelch is open and nobody is received.
    pub noise: f32,
    /// The direction it seems to come from, degrees right of straight ahead; none in the
    /// middle of the head.
    pub from_deg: Option<f32>,
}

/// The voices of the two radios.
#[derive(Debug, Clone, Default)]
pub(crate) struct Voices {
    speaking: [Option<Speech>; 2],
    /// How loud each is now, which follows its volume.
    loud: [f64; 2],
    /// The recorder's beeps, and how loud they are.
    beeps: Option<(Beeps, f64)>,
}

impl Voices {
    /// Lets a radio receive `message` from `from_s` seconds after its beginning, over and
    /// over, or nothing.
    pub(crate) fn receive(
        &mut self,
        radio: u8,
        message: Option<Message>,
        from_s: f64,
        bank: &Bank,
    ) {
        if let Some(speaking) = self.speaking.get_mut(usize::from(radio)) {
            *speaking = message.map(|message| Speech::from(message, from_s, bank));
        }
    }

    /// Beeps twice, at this `volume`.
    pub(crate) fn beep(&mut self, volume: f32) {
        self.beeps = Some((Beeps::default(), f64::from(volume.clamp(0.0, 1.0))));
    }

    /// Forgets what is received and what was.
    pub(crate) fn hush(&mut self) {
        *self = Self::default();
    }

    /// The next sample of each radio. The beeps come with the one that is `talked_on`.
    pub(crate) fn next(
        &mut self,
        radios: [Radio; 2],
        talked_on: Option<u8>,
        bank: &Bank,
    ) -> [f64; 2] {
        let rate_hz = f64::from(bank.rate_hz());
        let step = 1.0 / (EDGE_S * rate_hz);
        let mut heard = [0.0; 2];
        let parts = heard.iter_mut().zip(&mut self.speaking);
        for (((heard, speaking), loud), radio) in parts.zip(&mut self.loud).zip(radios) {
            *loud += (f64::from(radio.voice.clamp(0.0, 1.0)) - *loud).clamp(-step, step);
            let live = speaking.as_mut().map_or(0.0, |speech| speech.next(bank));
            *heard = f64::from(live) * *loud;
        }
        let beeps = self.beeps.as_mut();
        let beep = beeps.and_then(|(beeps, loud)| Some(beeps.next(rate_hz)? * *loud));
        if beep.is_none() {
            self.beeps = None;
        }
        let comes_with = heard.get_mut(usize::from(talked_on.unwrap_or_default()));
        if let Some((heard, beep)) = comes_with.zip(beep) {
            *heard += beep;
        }
        heard
    }
}
