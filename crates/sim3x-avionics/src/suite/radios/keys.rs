//! The keys of an audio panel that has its own (190-01134-12, "Controls").

use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use super::mix::Seat;
use super::panel::{AudioPanel, turn};
use crate::command::TunerId;
use crate::refusal::Refusal;

/// A key of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioKey {
    /// Talks on a communication radio, 0 or 1. Both together split them.
    Microphone(u8),
    /// Listens to a radio, or no longer.
    Radio(TunerId),
    /// The auxiliary receiver, which the avionics have not.
    Auxiliary,
    /// Selects the marker beacons, and silences the one that is received.
    Marker,
    /// The cabin speaker.
    Speaker,
    /// Takes somebody on the intercom or off it.
    Intercom(Seat),
    /// The telephone.
    Telephone,
    /// A source of music, 0 or 1.
    Music(u8),
    /// Plays what was last received once more.
    Play,
    /// The squelch of the intercom set by hand, which the avionics have not.
    Squelch,
}

/// The keys that are held in.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HeldKeys(Vec<AudioKey>);

impl HeldKeys {
    /// Notes that `key` is pressed or let go.
    fn note(&mut self, key: AudioKey, is_in: bool) {
        self.0.retain(|held| *held != key);
        if is_in {
            self.0.push(key);
        }
    }

    /// Whether the key of a microphone other than that of radio `n` is among them.
    fn has_other_microphone(&self, n: u8) -> bool {
        let is_other = |key: &AudioKey| matches!(key, AudioKey::Microphone(other) if *other != n);
        self.0.iter().any(is_other)
    }
}

impl AudioPanel {
    /// Follows `key`, which is pressed or let go, while the beacon `marker` is received.
    pub(super) fn follow_key(
        &mut self,
        key: AudioKey,
        is_in: bool,
        marker: Option<u8>,
    ) -> Result<(), Refusal> {
        self.held.note(key, is_in);
        if is_in {
            self.press(key, marker)
        } else {
            Ok(())
        }
    }

    fn press(&mut self, key: AudioKey, marker: Option<u8>) -> Result<(), Refusal> {
        match key {
            // The keys of both microphones are held in ("Split-COM Mode").
            AudioKey::Microphone(n) if self.held.has_other_microphone(n) => self.split = true,
            AudioKey::Microphone(n) => self.talk_on(n)?,
            AudioKey::Radio(id) => self.hear(id, !self.hears(id))?,
            AudioKey::Marker => self.select_or_mute_marker(marker),
            AudioKey::Speaker => turn(&mut self.speaker),
            AudioKey::Intercom(seat) => {
                let [pilot, copilot, passengers] = &mut self.on_intercom;
                turn(match seat {
                    Seat::Pilot => pilot,
                    Seat::Copilot => copilot,
                    Seat::Passengers => passengers,
                });
            }
            AudioKey::Telephone => turn(&mut self.telephone_heard),
            AudioKey::Music(n) => {
                let heard = self.music_heard.get_mut(usize::from(n));
                turn(heard.ok_or(Refusal::NoSuchItem)?);
            }
            AudioKey::Play => self.played = self.played.wrapping_add(1),
            AudioKey::Auxiliary | AudioKey::Squelch => {}
        }
        Ok(())
    }
}
