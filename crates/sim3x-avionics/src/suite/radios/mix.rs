//! What the audio panel puts into every headset and the speaker.
//!
//! The host plays the sounds. This says for each listener which of them, how loud, from
//! which direction, and which are held back at the moment.

use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use super::Radios;
use super::intercom::Intercom;
use super::panel::AudioPanel;
use crate::aircraft::AudioPanelKind;
use crate::sensed::Sensed;
use crate::suite::Suite;

/// A place somebody sits at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Seat {
    /// The left front seat.
    Pilot,
    /// The right front seat.
    Copilot,
    /// The seats behind, which share one channel.
    Passengers,
}

/// Something that can be heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioSource {
    /// The active frequency of a communication radio.
    Com(u8),
    /// The standby frequency a communication radio listens to as well.
    Monitored(u8),
    /// The noise of a communication radio whose squelch is off and that receives nobody.
    Noise(u8),
    /// The identification of a navigation receiver's station.
    Nav(u8),
    /// The marker beacon.
    Marker,
    /// Somebody on the intercom.
    Voice(Seat),
    /// The alerts and messages of the avionics.
    Alerts,
}

/// What holds a source back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MutedBy {
    /// Somebody is received on the radio's active frequency.
    ActiveFrequency,
    /// Somebody is received on the radio that is talked on.
    RadioInUse,
    /// The crew has silenced it.
    Crew,
    /// Somebody talks, into whose microphone it would come back.
    TalkKey,
}

/// A source as one listener hears it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heard {
    /// The source.
    pub source: AudioSource,
    /// How loud, zero to one, when nothing holds it back.
    pub volume: f32,
    /// What holds it back.
    pub muted: Option<MutedBy>,
    /// The direction it seems to come from, degrees right of straight ahead; none in the
    /// middle of the head.
    pub from_deg: Option<f32>,
}

impl Heard {
    /// How loud it is now.
    #[must_use]
    pub const fn level(&self) -> f32 {
        if self.muted.is_some() {
            0.0
        } else {
            self.volume
        }
    }
}

/// One headset.
#[derive(Debug, Clone, PartialEq)]
pub struct Headset {
    /// Who wears it.
    pub seat: Seat,
    /// What is in it.
    pub hears: Vec<Heard>,
    /// The communication radio its microphone keys.
    pub talks_on: Option<u8>,
}

impl Headset {
    /// How loud `source` is in it.
    #[must_use]
    pub fn level(&self, source: AudioSource) -> f32 {
        level(&self.hears, source)
    }
}

/// What everybody hears.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioMix {
    /// The pilot's headset, the copilot's and the passengers'.
    pub headsets: [Headset; 3],
    /// The cabin speaker.
    pub speaker: Vec<Heard>,
}

impl AudioMix {
    /// How loud `source` is over the speaker.
    #[must_use]
    pub fn speaker_level(&self, source: AudioSource) -> f32 {
        level(&self.speaker, source)
    }
}

fn level(among: &[Heard], source: AudioSource) -> f32 {
    let found = among.iter().find(|heard| heard.source == source);
    found.map_or(0.0, Heard::level)
}

impl Suite {
    /// What everybody in the aircraft hears now: the host plays the sounds by it.
    #[must_use]
    pub fn audio_mix(&self) -> AudioMix {
        let messages = self.settings.sound.messages;
        let kind = self.aircraft.fitted.audio_panel;
        self.radios
            .mix(&self.sensed, kind, messages.clamp(0.0, 1.0))
    }
}

/// Directions of the two radios when both are heard: eleven and one o'clock.
const BOTH_DEG: [f32; 2] = [-30.0, 30.0];

impl Radios {
    /// What everybody hears by a panel of this `kind`, with alerts and messages at the volume
    /// `alerts`.
    fn mix(&self, sensed: &Sensed, kind: AudioPanelKind, alerts: f32) -> AudioMix {
        if !sensed.audio_panel_works() {
            return self.without_panel(sensed, alerts);
        }
        let audio = &self.audio;
        let intercom = Intercom::of(audio, kind);
        let [first, second] = audio.com_heard;
        let behind = intercom.radios_behind(audio);
        // Radios each pilot hears, and the one they talk on.
        let (pilots, copilots) = if audio.split {
            (([true, false], Some(0)), ([false, true], Some(1)))
        } else {
            let common = ([first, second], Some(audio.mic));
            let copilots = match intercom.place(Seat::Copilot) {
                Seat::Passengers => (behind, None),
                seat if intercom.has_radios(seat) => common,
                _ => ([false; 2], None),
            };
            (common, copilots)
        };
        let alert = Heard {
            source: AudioSource::Alerts,
            volume: alerts,
            muted: None,
            from_deg: None,
        };
        let headset = |seat, (radios, talks_on): ([bool; 2], Option<u8>)| {
            let mut hears = self.received(sensed, radios, talks_on);
            if intercom.has_radios(seat) {
                self.add_stations(&mut hears, sensed);
            }
            self.add_voices(&mut hears, sensed, (seat, talks_on), intercom);
            // The pilots alone hear the alerts (190-01134-12, "Intercom Modes"). One who is kept off
            // everything else is taken to keep them: no guide says so.
            if seat != Seat::Passengers {
                hears.push(alert);
            }
            Headset {
                seat,
                hears,
                talks_on,
            }
        };
        let mut speaker = self.speaker(sensed, kind);
        speaker.push(alert);
        AudioMix {
            headsets: [
                headset(Seat::Pilot, pilots),
                headset(Seat::Copilot, copilots),
                headset(Seat::Passengers, (behind, None)),
            ],
            speaker,
        }
    }

    /// What is selected, over the speaker if that is on. A panel with keys of its own holds it back
    /// while somebody talks (190-01134-12, "Speaker").
    fn speaker(&self, sensed: &Sensed, kind: AudioPanelKind) -> Vec<Heard> {
        let audio = &self.audio;
        if !audio.speaker {
            return Vec::new();
        }
        let mut hears = self.received(sensed, audio.com_selected(), Some(audio.mic));
        self.add_stations(&mut hears, sensed);
        let talks = [0, 1].into_iter().any(|n| sensed.is_talk_key_held(n));
        let held = talks && kind == AudioPanelKind::OwnKeys;
        for heard in &mut hears {
            heard.from_deg = None;
            heard.muted = heard.muted.or(held.then_some(MutedBy::TalkKey));
        }
        hears
    }

    /// What is left when the audio panel has failed: its relays fall back to the wires that
    /// lead from the first radio to the pilot's headset, and nothing else is connected.
    fn without_panel(&self, sensed: &Sensed, alerts: f32) -> AudioMix {
        let first = Radios {
            audio: AudioPanel::default(),
            ..self.clone()
        };
        let mut hears = first.received(sensed, [true, false], Some(0));
        hears.push(Heard {
            source: AudioSource::Alerts,
            volume: alerts,
            muted: None,
            from_deg: None,
        });
        let nothing = |seat| Headset {
            seat,
            hears: Vec::new(),
            talks_on: None,
        };
        AudioMix {
            headsets: [
                Headset {
                    seat: Seat::Pilot,
                    hears,
                    talks_on: Some(0),
                },
                nothing(Seat::Copilot),
                nothing(Seat::Passengers),
            ],
            speaker: Vec::new(),
        }
    }

    /// The communication radios of `selected` for somebody who talks on `talks_on`.
    fn received(&self, sensed: &Sensed, selected: [bool; 2], talks_on: Option<u8>) -> Vec<Heard> {
        let audio = &self.audio;
        let mut hears = Vec::new();
        // Passengers talk on no radio: the one the crew talks on goes first for them too.
        let in_use = talks_on.unwrap_or(audio.mic);
        let busy = self.receives(sensed, in_use);
        for (n, chosen) in (0_u8..).zip(selected) {
            let Some(speech) = self.speech(sensed, n).filter(|_| chosen) else {
                continue;
            };
            let from_deg = audio.radio_3d.then(|| {
                let both = selected == [true; 2];
                let side = BOTH_DEG.get(usize::from(n)).filter(|_| both);
                side.copied().unwrap_or(0.0)
            });
            let held = audio.monitor_mute && busy && in_use != n;
            let muted = held.then_some(MutedBy::RadioInUse);
            let heard = |source, muted| Heard {
                source,
                volume: speech.volume,
                muted,
                from_deg,
            };
            hears.push(heard(AudioSource::Com(n), muted));
            if speech.monitors {
                let active = speech.receives.then_some(MutedBy::ActiveFrequency);
                hears.push(heard(AudioSource::Monitored(n), active.or(muted)));
            }
            if speech.has_noise {
                hears.push(heard(AudioSource::Noise(n), muted));
            }
        }
        hears
    }

    /// The navigation stations and the marker beacon.
    fn add_stations(&self, hears: &mut Vec<Heard>, sensed: &Sensed) {
        let audio = &self.audio;
        let heard = |source, volume| Heard {
            source,
            volume,
            muted: None,
            from_deg: None,
        };
        for (n, on) in (0_u8..).zip(audio.nav_heard) {
            if let Some(volume) = self.morse_volume(sensed, n).filter(|_| on) {
                hears.push(heard(AudioSource::Nav(n), volume));
            }
        }
        if audio.marker_heard {
            hears.push(Heard {
                muted: audio.marker_muted.map(|_| MutedBy::Crew),
                ..heard(AudioSource::Marker, MARKER_VOLUME)
            });
        }
    }

    /// The others on the intercom.
    fn add_voices(
        &self,
        hears: &mut Vec<Heard>,
        sensed: &Sensed,
        (listener, talks_on): (Seat, Option<u8>),
        intercom: Intercom,
    ) {
        let audio = &self.audio;
        let [pilot, copilot, passengers] = audio.intercom_volume;
        let volume = match listener {
            Seat::Pilot => pilot,
            Seat::Copilot => copilot,
            Seat::Passengers => passengers,
        };
        for speaking in [Seat::Pilot, Seat::Copilot, Seat::Passengers] {
            if !intercom.connects(listener, speaking) {
                continue;
            }
            let quiet = audio.radio_mutes_intercom
                && intercom.place(speaking) == Seat::Passengers
                && intercom.place(listener) != Seat::Passengers
                && self.receives(sensed, talks_on.unwrap_or(audio.mic));
            hears.push(Heard {
                source: AudioSource::Voice(speaking),
                volume,
                muted: quiet.then_some(MutedBy::RadioInUse),
                from_deg: audio.intercom_3d.then(|| direction(listener, speaking)),
            });
        }
    }

    /// Whether somebody is received on radio `n`.
    fn receives(&self, sensed: &Sensed, n: u8) -> bool {
        self.speech(sensed, n).is_some_and(|speech| speech.receives)
    }
}

/// The marker beacon has no volume of its own on the panel.
const MARKER_VOLUME: f32 = 0.7;

/// Where `speaking` sits, degrees right of straight ahead of `listener`.
const fn direction(listener: Seat, speaking: Seat) -> f32 {
    use Seat::{Copilot, Passengers, Pilot};
    match (listener, speaking) {
        (Pilot, Copilot) => 90.0,
        (Copilot, Pilot) => -90.0,
        (Pilot, Passengers) => 150.0,
        (Copilot, Passengers) => -150.0,
        (Passengers, Pilot) => -30.0,
        (Passengers, Copilot) => 30.0,
        (Pilot, Pilot) | (Copilot, Copilot) | (Passengers, Passengers) => 0.0,
    }
}
