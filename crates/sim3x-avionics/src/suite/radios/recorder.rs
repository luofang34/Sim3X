//! The recorder of the audio panel: it keeps what was received last on the radio that is talked on,
//! and plays it once more (190-02472-00, "PLAY BUTTON"; 190-01134-12, "Clearance Recorder and
//! Player").
//!
//! A message that is known by its words need not be kept as sound: when it was received says the
//! same.

use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::aircraft::RecorderKind;
use crate::sensed::Word;

/// Receptions that are kept at most. The time decides what is recorded over; this only guards the
/// memory where one comes and goes at every step, as at the edge of its range.
const KEPT: usize = 64;

/// Something that was received without a break.
#[derive(Debug, Clone, PartialEq)]
struct Reception {
    /// What was said, over and over.
    words: Vec<Word>,
    /// Seconds of the avionics' time from which on it is kept, and at which it ended.
    from_s: f64,
    to_s: f64,
}

/// A reception that is heard once more.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playing {
    /// What was said, over and over.
    pub words: Vec<Word>,
    /// How many seconds later than then it is heard now.
    pub late_s: f64,
    /// When it comes to its end, seconds of the avionics' time.
    pub until_s: f64,
    /// How many receptions came after it.
    back: usize,
}

/// What the recorder has, and what it plays.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Recorder {
    /// The last first. It is with the panel alone.
    #[serde(skip)]
    kept: Vec<Reception>,
    /// The radio whose reception the first of them still is.
    #[serde(skip)]
    receiving: Option<u8>,
    /// The radios on which somebody was heard at the last step.
    #[serde(skip)]
    calls: [bool; 2],
    /// What it plays.
    pub playing: Option<Playing>,
    /// How often the crew has asked for an older reception than it has, which it answers with two
    /// beeps.
    pub beeps: u32,
}

/// What the panel receives at a step.
#[derive(Debug, Clone, Copy)]
pub(super) struct Received<'a> {
    /// The radio that is talked on.
    pub(super) radio: u8,
    /// What is said on it; nothing while nobody is received whose words are known.
    pub(super) words: &'a [Word],
    /// Whether somebody is received on each of the radios that are heard.
    pub(super) calls: [bool; 2],
}

impl Recorder {
    /// Records what is `received` in the `dt_s` seconds until `now_s`, as a recorder of this `kind`
    /// of panel does.
    pub(super) fn step(
        &mut self,
        received: Received<'_>,
        kind: RecorderKind,
        now_s: f64,
        dt_s: f64,
    ) {
        if self
            .playing
            .as_ref()
            .is_some_and(|playing| now_s >= playing.until_s)
        {
            self.playing = None;
        }
        let begins = self.record(received, now_s, dt_s);
        self.forget_before(f64::from(kind.holds_s));
        let mut calls = received.calls.iter().zip(self.calls);
        let comes_in = begins || calls.any(|(now, before)| *now && !before);
        self.calls = received.calls;
        if comes_in && kind.gives_way {
            self.stop();
        }
    }

    /// Records the step until `now_s`, and answers whether a reception began with it.
    fn record(&mut self, received: Received<'_>, now_s: f64, dt_s: f64) -> bool {
        let Received { radio, words, .. } = received;
        if words.is_empty() {
            self.receiving = None;
            return false;
        }
        let last = self.kept.first_mut().filter(|last| last.words == words);
        if let Some(last) = last.filter(|_| self.receiving == Some(radio)) {
            last.to_s = now_s;
            return false;
        }
        self.receiving = Some(radio);
        self.kept.truncate(KEPT - 1);
        self.kept.insert(
            0,
            Reception {
                words: words.to_vec(),
                from_s: now_s - dt_s,
                to_s: now_s,
            },
        );
        // What is being played is now one further back.
        if let Some(playing) = &mut self.playing {
            playing.back = playing.back.saturating_add(1);
        }
        true
    }

    /// Records over what is older than the last `holds_s` seconds of reception.
    fn forget_before(&mut self, holds_s: f64) {
        let mut left_s = holds_s;
        self.kept.retain_mut(|reception| {
            reception.from_s = reception.from_s.max(reception.to_s - left_s);
            let is_kept = left_s > 0.0;
            left_s -= reception.to_s - reception.from_s;
            is_kept
        });
    }

    /// Plays the last reception, or the one before that which is playing. When there is none it
    /// beeps, and begins with the last again at the next press.
    pub(super) fn play(&mut self, now_s: f64) {
        let back = self.playing.as_ref().map(|playing| playing.back);
        let back = back.map_or(0, |back| back.saturating_add(1));
        let reception = self.kept.get(back);
        self.playing = reception.map(|reception| Playing {
            words: reception.words.clone(),
            late_s: now_s - reception.from_s,
            until_s: now_s + reception.to_s - reception.from_s,
            back,
        });
        if self.playing.is_none() {
            self.beeps = self.beeps.wrapping_add(1);
        }
    }

    /// Plays no longer. False if it did not.
    pub(super) fn stop(&mut self) -> bool {
        self.playing.take().is_some()
    }

    /// Has nothing any more.
    pub(super) fn erase(&mut self) {
        *self = Self {
            beeps: self.beeps,
            ..Self::default()
        };
    }
}
