//! The audio panel: who talks on which radio and what is listened to.

use serde::{Deserialize, Serialize};

use super::intercom::is_on;
use super::keys::HeldKeys;
use super::knob::{Cursor, Distribution, PanelVolumes};
use super::mix::Seat;
use super::recorder::Recorder;
use crate::aircraft::AudioPanelKind;
use crate::command::{AudioSwitch, TunerId};
use crate::refusal::Refusal;

/// Who is kept off the common intercom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Isolation {
    /// Everybody talks with everybody.
    #[default]
    None,
    /// The pilot is alone with the radios.
    Pilot,
    /// The pilots are alone with the radios.
    Crew,
}

/// The audio panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioPanel {
    /// The radio the microphones key, 0 or 1.
    pub mic: u8,
    /// The first radio is the pilot's and the second the copilot's, whatever else is
    /// selected.
    pub split: bool,
    /// Each communication radio is heard.
    pub com_heard: [bool; 2],
    /// The identification of each navigation receiver is heard.
    pub nav_heard: [bool; 2],
    /// The cabin speaker is on.
    pub speaker: bool,
    /// The talk keys lead to the passengers and not to a radio.
    #[serde(default)]
    pub passenger_address: bool,
    /// The marker beacon is heard.
    pub marker_heard: bool,
    /// The marker beacon receiver is on high sensitivity.
    pub marker_high: bool,
    /// The radio that is only listened to falls silent while the other is received.
    pub monitor_mute: bool,
    /// Who is kept off the common intercom.
    pub isolation: Isolation,
    /// Volume of the intercom for the pilot, the copilot and the passengers, zero to one.
    pub intercom_volume: [f32; 3],
    /// The passengers fall silent for the crew while the radio in use is received.
    pub radio_mutes_intercom: bool,
    /// Each radio is heard from a direction of its own.
    pub radio_3d: bool,
    /// Each voice of the intercom is heard from its seat.
    pub intercom_3d: bool,
    /// The pilot, the copilot and the passengers are on the intercom, each by a key of its own on
    /// the panel. A panel that is worked at the display has the `isolation` instead.
    #[serde(default = "crew_on_intercom")]
    pub on_intercom: [bool; 3],
    /// Whoever sits in the copilot's place is a passenger to the intercom, by a key of the panel.
    #[serde(default)]
    pub copilot_is_passenger: bool,
    /// The beacon that the crew has silenced: 0 outer, 1 middle, 2 inner. The next is heard.
    #[serde(default)]
    pub marker_muted: Option<u8>,
    /// What is plugged in as a telephone is heard. Nothing is.
    #[serde(default)]
    pub telephone_heard: bool,
    /// What is plugged in as each source of music is heard. Nothing is.
    #[serde(default)]
    pub music_heard: [bool; 2],
    /// The telephone falls silent while a radio is received.
    #[serde(default)]
    pub telephone_gives_way: bool,
    /// Each source of music falls silent likewise.
    #[serde(default)]
    pub music_gives_way: [bool; 2],
    /// The recorder of the radio that is talked on.
    #[serde(default)]
    pub recorder: Recorder,
    /// The volumes that only the knob of the panel sets.
    #[serde(default)]
    pub volumes: PanelVolumes,
    /// Who is given the telephone and the music.
    #[serde(default)]
    pub distribution: Distribution,
    /// The squelch of the intercom is set by hand and not by the panel. The avionics hear nobody
    /// speak, so nothing goes by it.
    #[serde(default)]
    pub manual_squelch: bool,
    /// What the knob is at. No hand is on it any more when it is read back.
    #[serde(skip)]
    pub cursor: Cursor,
    /// The keys of the panel that are held in. No hand is on them any more when it is read back.
    #[serde(skip)]
    pub held: HeldKeys,
}

/// Who is on the intercom of a panel on which nobody has chosen it yet, or that does not
/// remember: the pilots.
const fn crew_on_intercom() -> [bool; 3] {
    [true, true, false]
}

impl Default for AudioPanel {
    fn default() -> Self {
        Self {
            mic: 0,
            split: false,
            com_heard: [true, false],
            nav_heard: [false; 2],
            speaker: false,
            passenger_address: false,
            marker_heard: false,
            marker_high: false,
            monitor_mute: false,
            isolation: Isolation::None,
            intercom_volume: [0.6; 3],
            radio_mutes_intercom: false,
            radio_3d: false,
            intercom_3d: false,
            on_intercom: crew_on_intercom(),
            copilot_is_passenger: false,
            marker_muted: None,
            telephone_heard: false,
            music_heard: [false; 2],
            telephone_gives_way: false,
            music_gives_way: [false; 2],
            recorder: Recorder::default(),
            volumes: PanelVolumes::default(),
            distribution: Distribution::default(),
            manual_squelch: false,
            cursor: Cursor::Off,
            held: HeldKeys::default(),
        }
    }
}

impl AudioPanel {
    /// A panel of this `kind` on which nobody has selected anything yet. With keys of its own it
    /// has the radio that is only listened to give way (190-01134-12, "Transceivers").
    #[must_use]
    pub fn first_of(kind: AudioPanelKind) -> Self {
        Self {
            monitor_mute: kind == AudioPanelKind::OwnKeys,
            ..Self::default()
        }
    }

    /// The communication radios that are heard: in a split both, each by one pilot.
    #[must_use]
    pub const fn com_selected(&self) -> [bool; 2] {
        if self.split {
            [true; 2]
        } else {
            self.com_heard
        }
    }

    /// The communication radio that is recorded: the one that is talked on, in a split that of the
    /// pilot, which is assumed.
    #[must_use]
    pub const fn recorded_radio(&self) -> u8 {
        if self.split { 0 } else { self.mic }
    }

    /// Forgets what does not outlast the power: the hands on its keys and its knob, what it has
    /// recorded ("Clearance Recorder and Player"), and that the crew spoke to the passengers. The
    /// guide has most of what is set come back and does not list that address ("Power-Up"); that
    /// nobody finds the radios cut off is assumed.
    pub(super) fn lose_power(&mut self) {
        self.held = HeldKeys::default();
        self.cursor = Cursor::Off;
        self.passenger_address = false;
        self.recorder.erase();
    }

    /// It as its power comes on again.
    pub(in crate::suite) fn restarted(mut self) -> Self {
        self.lose_power();
        self
    }

    /// Whether the talk key of `seat`, which leads to a radio otherwise, leads to the passengers. In
    /// a split that of the copilot does alone (190-01134-12, "Split-PA Mode").
    pub(super) const fn addresses(&self, seat: Seat) -> bool {
        self.passenger_address && (!self.split || matches!(seat, Seat::Copilot))
    }

    /// Whether `id` is among the radios that are chosen to be heard.
    pub(super) fn hears(&self, id: TunerId) -> bool {
        let (heard, n) = match id {
            TunerId::Com(n) => (self.com_heard, n),
            TunerId::Nav(n) => (self.nav_heard, n),
        };
        heard.get(usize::from(n)) == Some(&true)
    }

    /// Whether communication radio `n` is one a microphone keys.
    #[must_use]
    pub const fn keys(&self, n: u8) -> bool {
        self.split || self.mic == n
    }

    /// Whether `seat` is on the intercom by its key.
    #[must_use]
    pub const fn is_on_intercom(&self, seat: Seat) -> bool {
        is_on(self.on_intercom, seat)
    }

    /// Talks on radio `n`. It is always heard; the one before it only when both were.
    pub(super) fn talk_on(&mut self, n: u8) -> Result<(), Refusal> {
        let [first, second] = self.com_heard;
        self.com_heard = match n {
            0 => [true, first && second],
            1 => [first && second, true],
            _ => return Err(Refusal::NoSuchRadio),
        };
        self.mic = n;
        self.split = false;
        Ok(())
    }

    /// Listens to a radio, or no longer. The radio that is talked on is always heard.
    pub(super) fn hear(&mut self, id: TunerId, on: bool) -> Result<(), Refusal> {
        let place = match id {
            TunerId::Com(n) => {
                let heard = self.com_heard.get_mut(usize::from(n));
                let heard = heard.ok_or(Refusal::NoSuchRadio)?;
                if self.split || (n == self.mic && !on) {
                    return Err(Refusal::KeyInhibited);
                }
                heard
            }
            TunerId::Nav(n) => {
                let heard = self.nav_heard.get_mut(usize::from(n));
                heard.ok_or(Refusal::NoSuchRadio)?
            }
        };
        *place = on;
        Ok(())
    }

    /// Follows the beacon that is `received`: with its signal the silence ends.
    pub(super) fn follow_marker(&mut self, received: Option<u8>) {
        if self.marker_muted != received {
            self.marker_muted = None;
        }
    }

    /// Selects the markers. While `received` is heard the first press silences that beacon, and the
    /// next deselects them all (190-01134-12, "Marker Beacon Receiver").
    pub(super) fn select_or_mute_marker(&mut self, received: Option<u8>) {
        let is_heard = self.marker_heard && self.marker_muted.is_none();
        if is_heard && received.is_some() {
            self.marker_muted = received;
        } else {
            self.work(AudioSwitch::Marker);
        }
    }

    /// Turns a switch over.
    pub(super) const fn work(&mut self, switch: AudioSwitch) {
        turn(match switch {
            AudioSwitch::Split => &mut self.split,
            AudioSwitch::Speaker => &mut self.speaker,
            AudioSwitch::Marker => {
                self.marker_muted = None;
                &mut self.marker_heard
            }
            AudioSwitch::MarkerHigh => &mut self.marker_high,
            AudioSwitch::MonitorMute => &mut self.monitor_mute,
            AudioSwitch::RadioMutesIntercom => &mut self.radio_mutes_intercom,
            AudioSwitch::Radio3d => &mut self.radio_3d,
            AudioSwitch::Intercom3d => &mut self.intercom_3d,
        });
    }
}

/// Turns what can be `on` over.
pub(super) const fn turn(on: &mut bool) {
    *on = !*on;
}
