//! The lamps of an audio panel that has keys of its own. That of a key is lit while what the key
//! selects is selected (190-01134-12, "Features and Operation").

use super::Radios;
use super::mix::Seat;
use crate::command::TunerId;
use crate::sensed::Sensed;
use crate::suite::Suite;
use crate::suite::lamps::{Lamps, dimmed_by, flashes, flashes_fast};

/// How long all lamps are lit as the power comes on, seconds: 190-01134-12, "Power-Up".
const SELF_TEST_S: f64 = 2.0;

/// A lamp of the panel: that of a key, or that of a marker beacon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioLamp {
    /// The communication radio that is talked on, 0 or 1. It flashes while a talk key is held.
    Microphone(u8),
    /// A radio that is listened to.
    Radio(TunerId),
    /// The auxiliary receiver, which the avionics have not.
    Auxiliary,
    /// The cabin speaker. It flashes fast while the talk keys lead to the passengers.
    Speaker,
    /// Somebody who is on the intercom.
    Intercom(Seat),
    /// The telephone. What is plugged in lights it, and nothing is linked without a wire.
    Telephone,
    /// A source of music, 0 or 1, lit likewise.
    Music(u8),
    /// What was received before is played.
    Recording,
    /// The squelch of the intercom is set by hand.
    Squelch,
    /// The marker beacons are listened to, also while the one that is received is silenced.
    MarkerAudio,
    /// The marker beacon being received: 0 outer, 1 middle, 2 inner.
    Marker(u8),
    /// A bar of the scale beside the knob, from 0 at the bottom to 7.
    Scale(u8),
}

/// The lamps of the panel.
pub const AUDIO_LAMPS: [AudioLamp; 28] = [
    AudioLamp::Microphone(0),
    AudioLamp::Microphone(1),
    AudioLamp::Radio(TunerId::Com(0)),
    AudioLamp::Radio(TunerId::Com(1)),
    AudioLamp::Radio(TunerId::Nav(0)),
    AudioLamp::Radio(TunerId::Nav(1)),
    AudioLamp::Auxiliary,
    AudioLamp::Speaker,
    AudioLamp::Intercom(Seat::Pilot),
    AudioLamp::Intercom(Seat::Copilot),
    AudioLamp::Intercom(Seat::Passengers),
    AudioLamp::Telephone,
    AudioLamp::Music(0),
    AudioLamp::Music(1),
    AudioLamp::Recording,
    AudioLamp::Squelch,
    AudioLamp::MarkerAudio,
    AudioLamp::Marker(0),
    AudioLamp::Marker(1),
    AudioLamp::Marker(2),
    AudioLamp::Scale(0),
    AudioLamp::Scale(1),
    AudioLamp::Scale(2),
    AudioLamp::Scale(3),
    AudioLamp::Scale(4),
    AudioLamp::Scale(5),
    AudioLamp::Scale(6),
    AudioLamp::Scale(7),
];

/// How the lamps of the audio panel are lit.
pub type AudioLamps = Lamps<AudioLamp, { AUDIO_LAMPS.len() }>;

impl Radios {
    /// Whether `lamp` is lit on a panel that works.
    fn lights(&self, lamp: AudioLamp, sensed: &Sensed) -> bool {
        let is_on = |of: [bool; 2], n: u8| of.get(usize::from(n)) == Some(&true);
        let audio = &self.audio;
        if let Some(is_lit) = audio.lit_by_knob(lamp, flashes(sensed.uptime_s)) {
            return is_lit;
        }
        match lamp {
            AudioLamp::Microphone(n) => {
                audio.keys(n) && (!sensed.is_talk_key_held(n) || flashes(sensed.uptime_s))
            }
            AudioLamp::Radio(TunerId::Com(n)) => is_on(audio.com_selected(), n),
            AudioLamp::Radio(TunerId::Nav(n)) => is_on(audio.nav_heard, n),
            AudioLamp::Speaker if audio.passenger_address => flashes_fast(sensed.uptime_s),
            AudioLamp::Speaker => audio.speaker,
            // The key of a copilot who goes by that of the passengers has no use, and its lamp is
            // taken to say so: the guide does not tell.
            AudioLamp::Intercom(Seat::Copilot) if audio.copilot_is_passenger => false,
            AudioLamp::Intercom(seat) => audio.is_on_intercom(seat),
            AudioLamp::MarkerAudio => audio.marker_heard,
            AudioLamp::Marker(beacon) => sensed.marker == Some(beacon),
            AudioLamp::Telephone => audio.telephone_heard,
            AudioLamp::Music(n) => is_on(audio.music_heard, n),
            AudioLamp::Squelch => audio.manual_squelch,
            AudioLamp::Scale(n) => audio.has_bar(n),
            AudioLamp::Recording => audio.recorder.playing.is_some(),
            AudioLamp::Auxiliary => false,
        }
    }
}

impl Suite {
    /// How the lamps of the audio panel are lit while the avionics have power. All of them are
    /// for a moment after its own came on. A photocell dims them (190-01134-12, "Features and
    /// Operation"), which has the light on the panel, as those of the units around it have.
    #[must_use]
    pub fn audio_lamps(&self) -> AudioLamps {
        let on_for_s = self.sensed.uptime_s - self.audio_panel_dark_s;
        let lights = |lamp| self.radios.lights(lamp, &self.sensed);
        let lamps = Lamps::new(AUDIO_LAMPS, lights, dimmed_by(self.sensed.cockpit_lux))
            .coloured(|lamp| self.radios.audio.colour(lamp));
        let is_fitted = self.aircraft.fitted.audio_panel.is_fitted();
        if !is_fitted || !self.sensed.audio_panel_works() {
            lamps.dark()
        } else if (0.0..SELF_TEST_S).contains(&on_for_s) {
            lamps.all_lit()
        } else {
            lamps
        }
    }

    /// Notes when the audio panel has no power.
    pub(in crate::suite) fn watch_audio_panel(&mut self) {
        if self.sensed.units.audio_panel_silent {
            self.audio_panel_dark_s = self.sensed.uptime_s;
        }
    }
}
