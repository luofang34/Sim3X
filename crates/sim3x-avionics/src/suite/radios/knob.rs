//! The knob of an audio panel that has its own keys: the volumes that are set nowhere else, and who
//! hears the telephone and the music (190-01134-12, "Intercom Volume and Squelch").

use libm::roundf;
use serde::{Deserialize, Serialize};

use super::intercom::is_on;
use super::keys::AudioKey;
use super::lamps::AudioLamp;
use super::mix::Seat;
use super::panel::{AudioPanel, turn};
use crate::suite::lamps::LampColour;

/// What a hand does with the knob.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioKnob {
    /// Turns the outer ring by so many clicks, clockwise above zero.
    Outer(i16),
    /// Turns the inner ring likewise.
    Inner(i16),
    /// Presses the inner ring.
    Press,
}

/// What the knob is at. It is told by the lamp above the key of that name, which flashes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Cursor {
    /// At nothing, which is ready for the volume of the pilot.
    #[default]
    Off,
    /// At a volume, for so many seconds since it was last moved.
    Volume(AudioKey, f64),
    /// At one of the sources that can be given to some and not to others, likewise.
    Distribution(AudioKey, f64),
}

/// The volumes that only the panel has, zero to one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelVolumes {
    /// Of the marker beacons.
    pub marker: f32,
    /// Of what is selected, over the speaker.
    pub speaker: f32,
    /// Of the auxiliary receiver, which the avionics have not.
    pub auxiliary: f32,
    /// Of the telephone.
    pub telephone: f32,
    /// Of each source of music.
    pub music: [f32; 2],
    /// How loud somebody has to be to be let onto the intercom while its squelch is set by hand.
    pub squelch: f32,
}

impl Default for PanelVolumes {
    fn default() -> Self {
        Self {
            marker: 0.7,
            speaker: 1.0,
            auxiliary: 0.7,
            telephone: 0.7,
            music: [0.7; 2],
            squelch: 0.5,
        }
    }
}

/// Which of the pilot, the copilot and the passengers are given the telephone and the music.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Distribution {
    /// The telephone.
    pub telephone: [bool; 3],
    /// Each source of music.
    pub music: [[bool; 3]; 2],
}

/// Everybody has everything, as in the figure of the guide.
impl Default for Distribution {
    fn default() -> Self {
        Self {
            telephone: [true; 3],
            music: [[true; 3]; 2],
        }
    }
}

const PILOT: AudioKey = AudioKey::Intercom(Seat::Pilot);

/// Where the cursor stops for a volume. The guide does not give the order: that of the keys is
/// assumed, one row after the other, and that the last is followed by the first.
const VOLUMES: [AudioKey; 10] = [
    AudioKey::Marker,
    AudioKey::Telephone,
    AudioKey::Music(0),
    AudioKey::Music(1),
    AudioKey::Squelch,
    AudioKey::Auxiliary,
    PILOT,
    AudioKey::Intercom(Seat::Copilot),
    AudioKey::Intercom(Seat::Passengers),
    AudioKey::Speaker,
];

/// Where it stops for what can be given to some and not to others.
const DISTRIBUTED: [AudioKey; 3] = [AudioKey::Telephone, AudioKey::Music(0), AudioKey::Music(1)];

/// Seconds without a hand after which the cursor goes: the guide has "a few".
const VOLUME_S: f64 = 5.0;
/// The same in "Blue-Select Mode", where it says about how many.
const DISTRIBUTION_S: f64 = 10.0;

/// Clicks of the inner ring from silence to the loudest, as many as the radios beside the panel
/// have: the guide does not count them.
const CLICKS: f32 = 20.0;

/// The bars of the scale beside the knob, by the figure of "Controls".
pub(super) const BARS: u8 = 8;

/// The place `clicks` after `at` among `stops`.
fn moved_on(stops: &[AudioKey], at: AudioKey, clicks: i16) -> AudioKey {
    let from = stops.iter().position(|stop| *stop == at);
    let from = from.and_then(|place| i64::try_from(place).ok());
    let count = i64::try_from(stops.len()).unwrap_or(1).max(1);
    let to = (from.unwrap_or_default() + i64::from(clicks)).rem_euclid(count);
    let to = usize::try_from(to).ok().and_then(|place| stops.get(place));
    to.copied().unwrap_or(at)
}

/// The volume that `at` stands for, of those of the `intercom` and the others.
const fn volume_of<'a>(
    at: AudioKey,
    intercom: &'a mut [f32; 3],
    volumes: &'a mut PanelVolumes,
) -> Option<&'a mut f32> {
    let [pilot, copilot, passengers] = intercom;
    let [first, second] = &mut volumes.music;
    Some(match at {
        AudioKey::Marker => &mut volumes.marker,
        AudioKey::Speaker => &mut volumes.speaker,
        AudioKey::Auxiliary => &mut volumes.auxiliary,
        AudioKey::Telephone => &mut volumes.telephone,
        AudioKey::Music(0) => first,
        AudioKey::Music(_) => second,
        AudioKey::Squelch => &mut volumes.squelch,
        AudioKey::Intercom(Seat::Pilot) => pilot,
        AudioKey::Intercom(Seat::Copilot) => copilot,
        AudioKey::Intercom(Seat::Passengers) => passengers,
        AudioKey::Microphone(_) | AudioKey::Radio(_) | AudioKey::Play => return None,
    })
}

impl Cursor {
    /// It `dt_s` seconds later, if no hand comes.
    fn after(self, dt_s: f64) -> Self {
        match self {
            Self::Volume(at, idle_s) if idle_s + dt_s < VOLUME_S => Self::Volume(at, idle_s + dt_s),
            Self::Distribution(at, idle_s) if idle_s + dt_s < DISTRIBUTION_S => {
                Self::Distribution(at, idle_s + dt_s)
            }
            _ => Self::Off,
        }
    }

    /// The lamp that tells where it is.
    pub(super) const fn lamp(self) -> Option<AudioLamp> {
        let (Self::Volume(at, _) | Self::Distribution(at, _)) = self else {
            return None;
        };
        Some(match at {
            AudioKey::Microphone(n) => AudioLamp::Microphone(n),
            AudioKey::Radio(id) => AudioLamp::Radio(id),
            AudioKey::Auxiliary => AudioLamp::Auxiliary,
            AudioKey::Marker => AudioLamp::MarkerAudio,
            AudioKey::Speaker => AudioLamp::Speaker,
            AudioKey::Intercom(seat) => AudioLamp::Intercom(seat),
            AudioKey::Telephone => AudioLamp::Telephone,
            AudioKey::Music(n) => AudioLamp::Music(n),
            AudioKey::Play => AudioLamp::Recording,
            AudioKey::Squelch => AudioLamp::Squelch,
        })
    }
}

impl AudioPanel {
    /// Follows the knob.
    pub(super) fn turn_knob(&mut self, moved: AudioKnob) {
        use AudioKnob::{Inner, Outer, Press};
        use Cursor::{Distribution, Off, Volume};
        self.cursor = match (self.cursor, moved) {
            (Off, Press) => Distribution(AudioKey::Telephone, 0.0),
            (Volume(..) | Distribution(..), Press) => Off,
            // The first click shows where the cursor is.
            (Off, Outer(clicks)) => Volume(
                moved_on(&VOLUMES, PILOT, clicks.saturating_sub(clicks.signum())),
                0.0,
            ),
            (Volume(at, _), Outer(clicks)) => Volume(moved_on(&VOLUMES, at, clicks), 0.0),
            (Off, Inner(clicks)) => {
                self.turn_volume(PILOT, clicks);
                Volume(PILOT, 0.0)
            }
            (Volume(at, _), Inner(clicks)) => {
                self.turn_volume(at, clicks);
                Volume(at, 0.0)
            }
            (Distribution(at, _), Outer(clicks)) => {
                Distribution(moved_on(&DISTRIBUTED, at, clicks), 0.0)
            }
            // Its lamp flashes there too, and the inner ring sets the volume of what that is above
            // ("Controls").
            (Distribution(at, _), Inner(clicks)) => {
                self.turn_volume(at, clicks);
                Distribution(at, 0.0)
            }
        };
    }

    /// Turns the volume that `at` stands for.
    fn turn_volume(&mut self, at: AudioKey, clicks: i16) {
        if let Some(volume) = volume_of(at, &mut self.intercom_volume, &mut self.volumes) {
            let turned = roundf(*volume * CLICKS) + f32::from(clicks);
            *volume = (turned / CLICKS).clamp(0.0, 1.0);
        }
    }

    /// Whether the bar `n` of the scale is lit, counted from zero at the bottom. It shows the volume
    /// of the source whose lamp flashes, and nothing without one, which is assumed.
    pub(super) fn has_bar(&self, n: u8) -> bool {
        let (Cursor::Volume(at, _) | Cursor::Distribution(at, _)) = self.cursor else {
            return false;
        };
        let (mut intercom, mut volumes) = (self.intercom_volume, self.volumes);
        let volume = volume_of(at, &mut intercom, &mut volumes);
        volume.is_some_and(|volume| *volume * f32::from(BARS) > f32::from(n))
    }

    /// Lets the cursor go after a while without a hand, of which another `dt_s` seconds went by.
    pub(super) fn rest_knob(&mut self, dt_s: f64) {
        self.cursor = self.cursor.after(dt_s);
    }

    /// Has a pressed `key` do what it is for while it is chosen who hears something. False if it is
    /// to do what it always does.
    pub(super) fn distribute(&mut self, key: AudioKey) -> bool {
        let Cursor::Distribution(at, _) = self.cursor else {
            return false;
        };
        let is_choice = matches!(key, AudioKey::Intercom(_));
        // They have what the passengers are given then ("Copilot Configured as Crew or Passenger").
        let has_no_use = self.copilot_is_passenger && key == AudioKey::Intercom(Seat::Copilot);
        self.cursor = if is_choice || DISTRIBUTED.contains(&key) {
            Cursor::Distribution(at, 0.0)
        } else {
            Cursor::Off
        };
        if let (AudioKey::Intercom(seat), Some(given), false) =
            (key, self.given_mut(at), has_no_use)
        {
            let [pilot, copilot, passengers] = given;
            match seat {
                Seat::Pilot => turn(pilot),
                Seat::Copilot => turn(copilot),
                Seat::Passengers => turn(passengers),
            }
        }
        is_choice
    }

    /// Whether `seat` is given what the cursor is at, while it is chosen who hears that.
    fn is_given(&self, seat: Seat) -> bool {
        let given = match self.cursor {
            Cursor::Distribution(AudioKey::Telephone, _) => Some(&self.distribution.telephone),
            Cursor::Distribution(AudioKey::Music(n), _) => {
                self.distribution.music.get(usize::from(n))
            }
            _ => None,
        };
        let has_key = !(self.copilot_is_passenger && seat == Seat::Copilot);
        has_key && given.is_some_and(|given| is_on(*given, seat))
    }

    /// Whether `lamp` is lit by the knob, if that has a say in it. There is one lamp above each key,
    /// so where the cursor is it flashes whether the key is selected or not, and does not tell which
    /// for as long: the guide knows the cursor by nothing else ("Controls").
    pub(super) fn lit_by_knob(&self, lamp: AudioLamp, flashes: bool) -> Option<bool> {
        match (self.cursor, lamp) {
            (cursor, _) if cursor.lamp() == Some(lamp) => Some(flashes),
            (Cursor::Distribution(..), AudioLamp::Intercom(seat)) => Some(self.is_given(seat)),
            _ => None,
        }
    }

    /// The colour of `lamp`: blue for those that tell who hears the telephone or the music
    /// ("Blue-Select Mode").
    pub(super) fn colour(&self, lamp: AudioLamp) -> LampColour {
        let tells = matches!(lamp, AudioLamp::Intercom(_)) || self.cursor.lamp() == Some(lamp);
        match self.cursor {
            Cursor::Distribution(..) if tells => LampColour::Blue,
            _ => LampColour::White,
        }
    }

    fn given_mut(&mut self, at: AudioKey) -> Option<&mut [bool; 3]> {
        match at {
            AudioKey::Telephone => Some(&mut self.distribution.telephone),
            AudioKey::Music(n) => self.distribution.music.get_mut(usize::from(n)),
            _ => None,
        }
    }
}
