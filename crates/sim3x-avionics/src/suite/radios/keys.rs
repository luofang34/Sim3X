//! The keys of an audio panel that has its own (190-01134-12, "Controls").

use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use super::mix::Seat;
use super::panel::{AudioPanel, turn};
use crate::command::TunerId;
use crate::refusal::Refusal;
use crate::sensed::Sensed;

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
    /// Has the squelch of the intercom set by hand, or by the panel.
    Squelch,
}

impl AudioKey {
    /// Whether it does something else when it is held.
    const fn has_second_use(self) -> bool {
        match self {
            Self::Radio(TunerId::Com(_))
            | Self::Speaker
            | Self::Intercom(_)
            | Self::Telephone
            | Self::Music(_) => true,
            Self::Microphone(_)
            | Self::Radio(TunerId::Nav(_))
            | Self::Auxiliary
            | Self::Marker
            | Self::Play
            | Self::Squelch => false,
        }
    }
}

/// How long a key is held in before it does its second thing, seconds. For the speaker, the
/// telephone and the music the guide says so ("Passenger Address Mode", "Telephone and Entertainment
/// Muting"), and for the others it is assumed.
const HOLD_S: f64 = 2.0;

/// The keys that are held in.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HeldKeys(Vec<HeldKey>);

/// One of them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct HeldKey {
    key: AudioKey,
    /// For how long, seconds.
    for_s: f64,
    /// It has done its second thing.
    is_done: bool,
}

impl HeldKeys {
    fn press(&mut self, key: AudioKey) {
        self.0.push(HeldKey {
            key,
            for_s: 0.0,
            is_done: false,
        });
    }

    /// Takes `key` out, if it was held in.
    fn let_go(&mut self, key: AudioKey) -> Option<HeldKey> {
        let held = self.0.iter().copied().find(|held| held.key == key);
        self.0.retain(|held| held.key != key);
        held
    }

    /// Whether the key of a microphone other than that of radio `n` is among them.
    fn has_other_microphone(&self, n: u8) -> bool {
        let is_other =
            |held: &HeldKey| matches!(held.key, AudioKey::Microphone(other) if other != n);
        self.0.iter().any(is_other)
    }

    /// Those that have been held for long enough after another `dt_s` seconds, once each.
    fn grown_old(&mut self, dt_s: f64) -> Vec<AudioKey> {
        let grown_old = self.0.iter_mut().filter_map(|held| {
            held.for_s += dt_s;
            let is_due = held.key.has_second_use() && held.for_s >= HOLD_S && !held.is_done;
            held.is_done |= is_due;
            is_due.then_some(held.key)
        });
        grown_old.collect()
    }
}

impl AudioPanel {
    /// Follows `key`, which is pressed or let go while this is `sensed`.
    ///
    /// One that does something else when it is held waits until it is let go, or it would do the
    /// one thing before the other. The guide does not say when it acts.
    pub(super) fn follow_key(
        &mut self,
        key: AudioKey,
        is_in: bool,
        sensed: &Sensed,
    ) -> Result<(), Refusal> {
        let was_held = self.held.let_go(key);
        if is_in && self.distribute(key) {
            return Ok(());
        }
        if is_in {
            self.held.press(key);
        }
        let acts = if key.has_second_use() {
            !is_in && was_held.is_some_and(|held| !held.is_done)
        } else {
            is_in
        };
        if acts {
            self.press(key, sensed)
        } else {
            Ok(())
        }
    }

    /// Follows the keys that are held in for another `dt_s` seconds.
    pub(super) fn hold_keys(&mut self, dt_s: f64) {
        for key in self.held.grown_old(dt_s) {
            self.hold(key);
        }
    }

    /// Does what `key` is for when it is held.
    fn hold(&mut self, key: AudioKey) {
        match key {
            // "Enabling/Disabling Monitored COM Muting": either of the two, for both.
            AudioKey::Radio(TunerId::Com(_)) => turn(&mut self.monitor_mute),
            // It ends as it begins, which is assumed: only of the spoken command does the guide say
            // that it does both ("Voice Recognition").
            AudioKey::Speaker => turn(&mut self.passenger_address),
            // "Enabling 3D Audio": for radios and voices together.
            AudioKey::Intercom(Seat::Pilot) => {
                let on = !(self.radio_3d && self.intercom_3d);
                (self.radio_3d, self.intercom_3d) = (on, on);
            }
            AudioKey::Intercom(Seat::Copilot) => turn(&mut self.copilot_is_passenger),
            AudioKey::Intercom(Seat::Passengers) => turn(&mut self.radio_mutes_intercom),
            AudioKey::Telephone => turn(&mut self.telephone_gives_way),
            AudioKey::Music(n) => {
                if let Some(gives_way) = self.music_gives_way.get_mut(usize::from(n)) {
                    turn(gives_way);
                }
            }
            _ => {}
        }
    }

    fn press(&mut self, key: AudioKey, sensed: &Sensed) -> Result<(), Refusal> {
        match key {
            // The keys of both microphones are held in ("Split-COM Mode").
            AudioKey::Microphone(n) if self.held.has_other_microphone(n) => self.split = true,
            AudioKey::Microphone(n) => self.talk_on(n)?,
            AudioKey::Radio(id) => self.hear(id, !self.hears(id))?,
            AudioKey::Marker => {
                // While the recorder plays, the key ends that ("Clearance Recorder and Player"). It is
                // taken to leave the markers as they are then.
                if !self.recorder.stop() {
                    self.select_or_mute_marker(sensed.marker);
                }
            }
            AudioKey::Speaker => turn(&mut self.speaker),
            // The key has no use then ("Copilot Configured as Crew or Passenger").
            AudioKey::Intercom(Seat::Copilot) if self.copilot_is_passenger => {}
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
            AudioKey::Play => self.recorder.play(sensed.uptime_s),
            AudioKey::Squelch => turn(&mut self.manual_squelch),
            AudioKey::Auxiliary => {}
        }
        Ok(())
    }
}
