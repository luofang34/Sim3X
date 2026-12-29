//! What is heard for as long as a state of the avionics holds.

use core::mem::discriminant;

use libm::{floor, fmod};

use sim3x_avionics::suite::alerts::Sound;

use crate::ears::Ears;
use crate::hiss::Hiss;
use crate::radio::Radio;
use crate::station::{Keyer, Station};
use crate::tone::timbre;

/// Seconds a tone takes to come and to go.
const EDGE_S: f64 = 0.004;
/// Beeps a second where the angle of attack begins to be told.
const SLOWEST_HZ: f64 = 2.5;
/// Beeps a second just before the stall.
const FASTEST_HZ: f64 = 10.0;

/// A marker beacon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    /// Four to seven miles from the runway.
    Outer,
    /// At the decision height.
    Middle,
    /// Before the runway's threshold.
    Inner,
}

/// How near the wing is to its stall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stalling {
    /// From zero, where the tone begins, to one, where it no longer pauses.
    Near(f64),
    /// So near that the tone does not pause.
    Now,
}

/// How the autopilot let go of the controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LetGo {
    /// By itself, and nobody has acknowledged it: its tone goes on and on.
    ByItself,
    /// By the hand of the crew: its tone is as long as the sound for it.
    ByHand,
}

/// How many sounds have a place in [`Standing`].
const STANDING: usize = 12;

/// Sounds whose causes hold, as they would be given now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Standing([Option<Sound>; STANDING]);

impl Standing {
    /// These sounds. There is room for all that can hold at the same time.
    #[must_use]
    pub fn of(sounds: impl Iterator<Item = Sound>) -> Self {
        let mut sounds = sounds.fuse();
        Self(core::array::from_fn(|_| sounds.next()))
    }

    /// What `sound` has become, if its cause still holds: an airport is elsewhere by now.
    pub(crate) fn now(&self, sound: Sound) -> Option<Sound> {
        let standing = self.0.iter().flatten().copied();
        standing.into_iter().find(|other| is_same(*other, sound))
    }
}

/// Whether two sounds tell of the same, whatever the figures in them.
pub(crate) fn is_same(one: Sound, other: Sound) -> bool {
    discriminant(&one) == discriminant(&other)
}

/// The states with a tone that hold now, and the warning that does.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Held {
    /// The warning of the ground, which is said again and again.
    pub pull_up: Option<Sound>,
    /// What may still be told once that warning is over.
    pub standing: Standing,
    /// The autopilot has let go.
    pub disconnect: Option<LetGo>,
    /// The marker beacon the aircraft is above, if it is listened to.
    pub marker: Option<Marker>,
    /// The wing nears its stall.
    pub stalling: Option<Stalling>,
    /// The stations the navigation receivers receive, where their identification is listened
    /// to.
    pub stations: [Option<Station>; 2],
    /// The two communication radios.
    pub radios: [Radio; 2],
    /// The one of them that is talked on, with which the beeps of the recorder come.
    pub talked_on: Option<u8>,
}

/// A tone that repeats.
#[derive(Debug, Clone, Copy)]
struct Pattern {
    /// Its pitch in the first and in the second half of each turn.
    hz: [f64; 2],
    /// How often it repeats in a second.
    turns_hz: f64,
    /// The parts of a turn it is heard in.
    keyed: [(f64, f64); 2],
    /// How loud it is beside a voice that is heard alone.
    loud: f64,
}

const ALWAYS: [(f64, f64); 2] = [(0.0, 1.0), (1.0, 1.0)];

impl Pattern {
    /// High and low without a pause.
    const DISCONNECT: Self = Self {
        hz: [1_150.0, 820.0],
        turns_hz: 2.0,
        keyed: ALWAYS,
        loud: 0.5,
    };

    fn of_marker(marker: Marker) -> Self {
        let (hz, turns_hz, keyed) = match marker {
            // Two dashes a second.
            Marker::Outer => (400.0, 2.0, [(0.0, 0.75), (1.0, 1.0)]),
            // Ninety-five pairs of a dot and a dash a minute.
            Marker::Middle => (
                1_300.0,
                95.0 / 60.0,
                [(0.0, 1.0 / 6.0), (2.0 / 6.0, 5.0 / 6.0)],
            ),
            // Six dots a second.
            Marker::Inner => (3_000.0, 6.0, [(0.0, 0.5), (1.0, 1.0)]),
        };
        Self {
            hz: [hz; 2],
            turns_hz,
            keyed,
            loud: 0.35,
        }
    }

    fn of_stalling(stalling: Stalling) -> Self {
        let (turns_hz, keyed) = match stalling {
            Stalling::Near(part) => {
                let part = part.clamp(0.0, 1.0);
                let turns_hz = SLOWEST_HZ + (FASTEST_HZ - SLOWEST_HZ) * part;
                (turns_hz, [(0.0, 0.5), (1.0, 1.0)])
            }
            Stalling::Now => (FASTEST_HZ, ALWAYS),
        };
        Self {
            hz: [1_600.0; 2],
            turns_hz,
            keyed,
            loud: 0.45,
        }
    }

    fn is_keyed(&self, turn: f64) -> bool {
        self.keyed
            .iter()
            .any(|(from, to)| (*from..*to).contains(&turn))
    }
}

/// Makes the samples of a tone that repeats.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Sounder {
    /// Turns of its note, less the whole ones.
    note: f64,
    /// How far it is into the pattern, from zero to one.
    turn: f64,
    /// How loud it is now, which follows the key.
    loud: f64,
    /// The last pitch, in which it fades.
    hz: f64,
}

impl Sounder {
    fn next(&mut self, pattern: Option<Pattern>, rate: f64) -> f64 {
        let key = pattern.map(|pattern| {
            let [first, second] = pattern.hz;
            let hz = if self.turn < 0.5 { first } else { second };
            let keyed = pattern.is_keyed(self.turn);
            self.turn = fmod(self.turn + pattern.turns_hz / rate, 1.0);
            (hz, if keyed { pattern.loud } else { 0.0 })
        });
        self.follow(key, rate)
    }

    /// Follows the pitch and the loudness of `key` without a click, and fades when there is
    /// none.
    pub(crate) fn follow(&mut self, key: Option<(f64, f64)>, rate: f64) -> f64 {
        let aim = match key {
            Some((hz, loud)) => {
                self.hz = hz;
                loud
            }
            None if self.loud <= 0.0 => {
                *self = Self::default();
                return 0.0;
            }
            None => 0.0,
        };
        let step = 0.5 / (EDGE_S * rate);
        self.loud += (aim - self.loud).clamp(-step, step);
        self.note += self.hz / rate;
        self.note -= floor(self.note);
        self.loud * timbre(self.note, self.hz, rate)
    }
}

/// Makes the samples of every tone that is held.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Sounders {
    disconnect: Sounder,
    marker: Sounder,
    stalling: Sounder,
    stations: [Keyer; 2],
    noise: [Hiss; 2],
    ears: [Ears; 2],
}

impl Sounders {
    /// The next sample at `rate` for the left and the right ear, with the `voices` that the
    /// radios receive.
    pub(crate) fn next(&mut self, held: &Held, voices: [f64; 2], rate: f64) -> [f64; 2] {
        let disconnect = (held.disconnect == Some(LetGo::ByItself)).then_some(Pattern::DISCONNECT);
        let marker = held.marker.map(Pattern::of_marker);
        let stalling = held.stalling.map(Pattern::of_stalling);
        let stations = self.stations.iter_mut().zip(held.stations);
        let stations: f64 = stations
            .map(|(keyer, station)| keyer.next(station, rate))
            .sum();
        let middle = self.disconnect.next(disconnect, rate)
            + self.marker.next(marker, rate)
            + self.stalling.next(stalling, rate)
            + stations;
        let mut both = [middle; 2];
        let radios = held.radios.iter().zip(voices);
        let radios = radios.zip(self.noise.iter_mut().zip(&mut self.ears));
        for ((radio, voice), (hiss, ears)) in radios {
            let sample = voice + hiss.next(radio.noise, rate);
            let placed = ears.place(sample, radio.from_deg, rate);
            for (ear, sample) in both.iter_mut().zip(placed) {
                *ear += sample;
            }
        }
        both
    }
}
