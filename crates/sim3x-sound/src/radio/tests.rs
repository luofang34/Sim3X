//! What is spoken on the radios.

use std::vec::Vec;

use sim3x_avionics::sensed::{Saying, Word};

use crate::bank::{place_of, words};
use crate::tests::{left, loudness};
use crate::{Bank, Held, Message, Mixer, Order, Radio};

/// Low, so that a test makes its voices quickly.
const RATE_HZ: u32 = 8_000;

const FIRST: [Word; 4] = [
    Word::Letter('K'),
    Word::Digit(3),
    Word::Saying(Saying::Wind),
    Word::Pause,
];

struct Cabin {
    mixer: Mixer,
    held: Held,
}

impl Cabin {
    /// Both radios at full volume, the first of them talked on.
    fn new() -> Self {
        let radio = Radio {
            voice: 1.0,
            ..Radio::default()
        };
        Self {
            mixer: Mixer::new(Bank::full(RATE_HZ)),
            held: Held {
                radios: [radio; 2],
                talked_on: Some(0),
                ..Held::default()
            },
        }
    }

    fn receive(&mut self, radio: u8, words: &[Word]) {
        self.mixer.obey(Order::Receive {
            radio,
            message: Message::of(words),
            from_s: 0.0,
        });
    }

    /// What both ears hear in `seconds`, the tones ordered as often as a display does.
    fn hear(&mut self, seconds: f64) -> Vec<[f32; 2]> {
        let frames = (seconds * f64::from(RATE_HZ)) as usize;
        let frame = |index: usize| {
            if index.is_multiple_of(800) {
                self.mixer.obey(Order::Hold(self.held));
            }
            self.mixer.next_frame()
        };
        (0..frames).map(frame).collect()
    }

    fn left(&mut self, seconds: f64) -> Vec<f32> {
        self.hear(seconds).into_iter().map(|[l, _]| l).collect()
    }
}

/// Whether anything is heard in `samples`.
fn sounds(samples: &[f32]) -> bool {
    samples.iter().any(|sample| sample.abs() > 0.01)
}

#[test]
fn every_word_is_known_by_its_sounds_and_is_like_no_other() {
    let bank = Bank::full(RATE_HZ);
    let mut said: Vec<&[f32]> = Vec::new();
    for word in words() {
        let samples = bank.word(place_of(word));
        let seconds = samples.len() as f64 / f64::from(RATE_HZ);
        assert!((0.15..4.0).contains(&seconds), "{word:?}: {seconds} s");
        let loud = loudness(samples, RATE_HZ, 50);
        let most = loud.iter().copied().fold(0.0, f64::max);
        assert!((0.03..0.5).contains(&most), "{word:?}: {most}");
        assert!(!said.contains(&samples), "{word:?}");
        said.push(samples);
    }
    assert_eq!(said.len(), 66);
    let places: Vec<usize> = words().map(|word| place_of(word).into()).collect();
    assert_eq!(places, (0..66).collect::<Vec<_>>());
    for silent in [Word::Pause, Word::Digit(10), Word::Letter('a')] {
        assert!(bank.word(place_of(silent)).is_empty(), "{silent:?}");
    }
}

#[test]
fn a_message_is_said_word_by_word_and_over_again() {
    let mut cabin = Cabin::new();
    assert!(!sounds(&cabin.left(0.5)), "nobody is received");
    cabin.receive(0, &FIRST);
    let bank = Bank::full(RATE_HZ);
    let words: usize = FIRST
        .iter()
        .map(|word| bank.word(place_of(*word)).len())
        .sum();
    // The words, three gaps, the end of the sentence, and the silence before it begins again.
    let round = words + (RATE_HZ as f64 * (3.0 * 0.05 + 0.4 + 2.0)) as usize;
    let twice = cabin.left(2.0 * round as f64 / f64::from(RATE_HZ));
    let (first, again) = twice.split_at(round);
    assert!(sounds(first));
    // The volume comes up at the beginning.
    let settled = 200;
    let same = first.iter().zip(again).skip(settled);
    assert!(same.clone().all(|(a, b)| (a - b).abs() < 0.01));
    // Whoever tunes later hears it from the middle.
    let mut later = Cabin::new();
    later.mixer.obey(Order::Receive {
        radio: 0,
        message: Message::of(&FIRST),
        from_s: 1.0,
    });
    let middle = later.left(0.5);
    let there = &twice[RATE_HZ as usize..];
    let same = middle.iter().zip(there).skip(settled);
    assert!(same.clone().all(|(a, b)| (a - b).abs() < 0.01));
    cabin.receive(0, &[]);
    assert!(!sounds(&cabin.left(1.0)));
}

#[test]
fn a_radio_from_the_right_is_heard_there_first_and_louder() {
    let mut cabin = Cabin::new();
    cabin.held.radios[1].from_deg = Some(30.0);
    cabin.receive(1, &FIRST);
    let heard = cabin.hear(1.0);
    let ear = |side: usize| -> Vec<f32> { heard.iter().map(|ears| ears[side]).collect() };
    let power = |samples: &[f32]| loudness(samples, RATE_HZ, 900)[0];
    let [left_ear, right_ear] = [ear(0), ear(1)];
    assert!(power(&right_ear) > 1.2 * power(&left_ear));
    // A sound needs about a quarter of a millisecond to reach the other ear.
    let alike = |late: usize| -> f32 {
        let pairs = left_ear.iter().skip(late).zip(&right_ear);
        pairs.map(|(l, r)| l * r).sum()
    };
    assert!(alike(2) > alike(0));
    // Without a direction both ears hear the same.
    cabin.held.radios[1].from_deg = None;
    let middle = cabin.hear(1.0);
    assert!(middle.iter().skip(800).all(|[l, r]| l == r));
}

/// 190-02472-00, "PLAY BUTTON".
#[test]
fn two_beeps_say_that_there_is_no_older_recording() {
    let mut cabin = Cabin::new();
    // The radio is silent, which the recorder is not.
    cabin.held.radios[0].voice = 0.0;
    cabin.mixer.obey(Order::Beeps(0.8));
    let beeps = cabin.left(1.0);
    let loud = loudness(&beeps, RATE_HZ, 20);
    let begins = loud
        .windows(2)
        .filter(|pair| pair[0] < 0.05 && pair[1] >= 0.05);
    let begins = begins.count() + usize::from(loud[0] >= 0.05);
    assert_eq!(begins, 2, "{loud:?}");
    cabin.mixer.obey(Order::Beeps(0.4));
    let softer = cabin.left(1.0);
    let half = beeps.iter().zip(&softer);
    assert!(
        half.clone()
            .all(|(loud, soft)| (loud - 2.0 * soft).abs() < 1e-3)
    );
}

#[test]
fn what_was_received_is_forgotten_when_the_line_is_hushed() {
    let mut cabin = Cabin::new();
    cabin.receive(0, &FIRST);
    assert!(sounds(&cabin.left(0.5)));
    cabin.mixer.hush();
    assert!(!sounds(&cabin.left(1.0)));
    assert_eq!(left(&mut cabin.mixer), 0.0);
}
