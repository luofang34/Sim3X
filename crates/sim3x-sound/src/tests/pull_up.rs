//! A warning of the ground, which is said again and again for as long as it stands.

use std::borrow::ToOwned;
use std::vec;
use std::vec::Vec;

use sim3x_avionics::Command;
use sim3x_avionics::command::{AlertCommand, Select, Setting};
use sim3x_avionics::demo::{FIELD_FT, Flier, STEP_S};
use sim3x_avionics::sensed::{Sensed, Traffic};
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::alerts::{Away, Sound, WhereTo};
use sim3x_avionics::suite::settings::{HazardSetup, TerrainSetup};

use super::{amount, left};
use crate::{Bank, Held, LetGo, Listener, Mixer, Order, Standing};

/// Low, so that a test makes its voices quickly.
const RATE_HZ: u32 = 8_000;
/// How often the avionics are listened to: at every second of their steps, so that they fly for as
/// long as the sound lasts.
const FRAME_S: f64 = 2.0 * STEP_S;
/// The longest pause between a word and the next, with what is lost to the frames.
const NO_PAUSE_S: f64 = 0.13;

/// A word, when it began and how long it was heard, seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Word {
    sound: Sound,
    from_s: f64,
    for_s: f64,
}

/// A mixer, and what was heard of it.
struct Ear {
    mixer: Mixer,
    words: Vec<Word>,
    samples: Vec<f32>,
}

impl Ear {
    fn new() -> Self {
        Self {
            mixer: Mixer::new(Bank::full(RATE_HZ)),
            words: Vec::new(),
            samples: Vec::new(),
        }
    }

    /// Listens for the time between two orders.
    fn listen(&mut self) {
        let sample_s = 1.0 / f64::from(RATE_HZ);
        for _ in 0..(FRAME_S * f64::from(RATE_HZ)) as u32 {
            let before = self.mixer.heard();
            self.samples.push(left(&mut self.mixer));
            let now = self.mixer.heard();
            match (before, now, self.words.last_mut()) {
                (None, Some(sound), _) => self.words.push(Word {
                    sound,
                    from_s: self.samples.len() as f64 * sample_s,
                    for_s: 0.0,
                }),
                (Some(_), Some(_), Some(word)) => word.for_s += sample_s,
                _ => {}
            }
        }
    }

    /// Holds this for some seconds.
    fn hold(&mut self, held: Held, seconds: f64) {
        for _ in 0..libm::round(seconds / FRAME_S) as u32 {
            self.mixer.obey(Order::Hold(held));
            self.listen();
        }
    }

    fn sounds(&self) -> Vec<Sound> {
        self.words.iter().map(|word| word.sound).collect()
    }

    /// The seconds of silence after each word but the last.
    fn pauses(&self) -> Vec<f64> {
        let pairs = self.words.windows(2);
        let pause = |pair: &[Word]| pair[1].from_s - pair[0].from_s - pair[0].for_s;
        pairs.map(pause).collect()
    }
}

/// `pull_up` and nothing else.
fn saying(pull_up: Sound) -> Held {
    Held {
        pull_up: Some(pull_up),
        ..Held::default()
    }
}

/// How long a sound is when nothing follows it.
fn length_s(sound: Sound) -> f64 {
    let mut ear = Ear::new();
    ear.mixer.obey(Order::Play(sound));
    ear.hold(Held::default(), 6.0);
    assert_eq!(ear.sounds(), [sound]);
    ear.words[0].for_s
}

#[test]
fn it_is_said_without_a_pause_and_each_time_to_its_end() {
    let whole_s = length_s(Sound::TerrainPullUp);
    let mut ear = Ear::new();
    ear.hold(saying(Sound::TerrainPullUp), 2.5 * whole_s);
    assert_eq!(ear.words.len(), 3, "{:?}", ear.words);
    // Its cause ends in the middle of the third.
    ear.hold(Held::default(), 6.0);
    assert_eq!(ear.sounds(), [Sound::TerrainPullUp; 3]);
    for word in &ear.words {
        assert!((word.for_s - whole_s).abs() < 0.01, "{word:?} of {whole_s}");
    }
    for pause_s in ear.pauses() {
        assert!(pause_s < NO_PAUSE_S, "{pause_s}");
    }
}

#[test]
fn it_ends_when_nobody_orders_it_any_more() {
    let mut ear = Ear::new();
    ear.hold(saying(Sound::PullUp), 0.2);
    for _ in 0..(8.0 / FRAME_S) as u32 {
        ear.listen();
    }
    // The last word began before the orders were too old.
    let last = ear.words.last().unwrap();
    assert!(last.from_s < 0.2 + 0.6 + FRAME_S, "{last:?}");
    assert_eq!(last.sound, Sound::PullUp);
}

/// What stands beside `pull_up`: the causes of these.
fn beside(pull_up: Option<Sound>, standing: &[Sound]) -> Held {
    Held {
        pull_up,
        standing: Standing::of(standing.iter().copied()),
        ..Held::default()
    }
}

#[test]
fn it_cuts_short_what_is_less_urgent() {
    let mut ear = Ear::new();
    ear.mixer.obey(Order::Play(Sound::CautionTerrainAhead));
    ear.hold(Held::default(), 0.3);
    ear.hold(saying(Sound::TerrainPullUp), 6.0);
    let caution = ear.words[0];
    assert_eq!(caution.sound, Sound::CautionTerrainAhead);
    assert!(caution.for_s < 0.35, "{caution:?}");
    ear.hold(Held::default(), 6.0);
    let after = ear.sounds().split_off(1);
    assert!(after.iter().all(|sound| *sound == Sound::TerrainPullUp));
}

/// Traffic, the tone of the altitude and that of the yaw damper wait for its end, whether they
/// were being told as it began or came while it was said. Whose cause has gone by then is not
/// told any more, and none is told twice.
#[test]
fn what_still_holds_when_it_ends_is_told_then_and_once() {
    let pull_up = Some(Sound::TerrainPullUp);
    let word_s = length_s(Sound::TerrainPullUp);
    for (standing, told) in [
        ([Sound::Traffic, Sound::YawDamper].as_slice(), 2),
        (&[Sound::Altitude], 1),
        (&[], 0),
    ] {
        let mut ear = Ear::new();
        let all = [Sound::Traffic, Sound::Altitude, Sound::YawDamper];
        ear.mixer.obey(Order::Play(Sound::Traffic));
        ear.hold(beside(None, &all), 0.3);
        assert_eq!(ear.sounds(), [Sound::Traffic]);
        for _ in 0..3 {
            ear.hold(beside(pull_up, &all), word_s);
            for sound in all {
                ear.mixer.obey(Order::Play(sound));
            }
        }
        // Heights are passed in a moment, and not told later.
        ear.mixer.obey(Order::Play(Sound::Minimums));
        ear.hold(beside(pull_up, standing), word_s);
        let began = ear.words.len();
        let during = &ear.sounds()[1..];
        assert!(during.iter().all(|sound| Some(*sound) == pull_up));
        ear.hold(beside(None, standing), 8.0);
        assert_eq!(ear.sounds()[began..], *standing);
        assert_eq!(standing.len(), told);
    }
}

/// An airport is told of where it is then, not where it was.
#[test]
fn what_is_told_after_it_is_told_as_it_is_then() {
    let [before, now] = [(3, Away::HalfMiles(14)), (4, Away::HalfMiles(12))]
        .map(|(hour, away)| Sound::AirportAt(WhereTo { hour, away }));
    let pull_up = Some(Sound::PullUp);
    let mut ear = Ear::new();
    ear.hold(beside(pull_up, &[before]), 0.1);
    ear.mixer.obey(Order::Play(before));
    ear.hold(beside(pull_up, &[now]), 2.0);
    ear.hold(beside(None, &[now]), 6.0);
    assert_eq!(ear.sounds().last(), Some(&now));
    assert!(!ear.sounds().contains(&before));
}

/// Letting the autopilot go by hand is what the crew does at that voice, and its tone tells them
/// that it worked.
#[test]
fn the_tone_of_an_autopilot_let_go_by_hand_is_heard_under_it_at_once() {
    let voice = saying(Sound::TerrainTwicePullUp);
    let [alone, with_tone] = [None, Some(LetGo::ByHand)].map(|disconnect| {
        let mut ear = Ear::new();
        ear.hold(voice, 1.0);
        ear.hold(
            Held {
                disconnect,
                ..voice
            },
            6.0,
        );
        ear
    });
    assert_eq!(alone.words, with_tone.words, "the voice goes on as before");
    let both = with_tone.samples.iter().zip(&alone.samples);
    let tone: Vec<f32> = both.map(|(with, without)| with - without).collect();
    let at = |seconds: f64| (seconds * f64::from(RATE_HZ)) as usize;
    let quiet = |from, to| tone[at(from)..at(to)].iter().all(|s| s.abs() < 1.0e-6);
    assert!(quiet(0.0, 1.0));
    // High and then low, from the frame it is held in.
    let [high, low] = [1_150.0, 820.0];
    for (from, note, other) in [(1.0, high, low), (1.5, low, high)] {
        let heard = &tone[at(from)..at(from + 0.25)];
        let [heard, other] = [note, other].map(|hz| amount(heard, hz, RATE_HZ));
        assert!(heard > 0.05 && heard > 5.0 * other, "{heard} {other}");
    }
    // As long as the sound for it, though it is held on.
    assert!(!quiet(3.7, 3.9));
    assert!(quiet(4.1, 7.0));
}

/// There is nothing above a warning of the ground but another.
#[test]
fn another_warning_comes_between_two_repetitions() {
    let mut ear = Ear::new();
    let (terrain, sink) = (Sound::TerrainPullUp, Sound::SinkRatePullUp);
    ear.hold(saying(terrain), 0.5);
    ear.mixer.obey(Order::Play(Sound::ObstaclePullUp));
    ear.hold(
        saying(terrain),
        length_s(terrain) + length_s(Sound::ObstaclePullUp),
    );
    // Another one stands now: the word that is being said is finished first.
    ear.hold(saying(sink), length_s(terrain) + 1.5 * length_s(sink));
    let mut sounds = ear.sounds();
    sounds.dedup();
    assert_eq!(sounds, [terrain, Sound::ObstaclePullUp, terrain, sink]);
    let whole = ear.words.iter().rev().skip(1);
    for word in whole {
        assert!((word.for_s - length_s(word.sound)).abs() < 0.01, "{word:?}");
    }
}

/// The speed that is lost and a warning of the aircraft's own each wait for one word of it more
/// than those before them, and are finished.
#[test]
fn what_the_order_of_the_ground_does_not_name_speaks_between_two_words() {
    let pull_up = Sound::TerrainTwicePullUp;
    let mut ear = Ear::new();
    ear.mixer.obey(Order::Play(Sound::Airspeed));
    ear.hold(Held::default(), 0.2);
    ear.hold(beside(Some(pull_up), &[Sound::Airspeed]), 0.5);
    for sound in [Sound::Airspeed, Sound::Minimums, Sound::Warning] {
        ear.mixer.obey(Order::Play(sound));
    }
    let standing = [Sound::Airspeed, Sound::Warning];
    ear.hold(beside(Some(pull_up), &standing), 5.0 * length_s(pull_up));
    let between = [pull_up, Sound::Airspeed, pull_up, Sound::Warning, pull_up];
    // The first of all was cut short as the warning came, and is told between its words.
    assert_eq!(ear.sounds()[0], Sound::Airspeed);
    assert_eq!(ear.sounds()[1..6], between);
    assert!(ear.words[0].for_s < 0.25, "{:?}", ear.words[0]);
    for word in &ear.words[1..6] {
        assert!((word.for_s - length_s(word.sound)).abs() < 0.01, "{word:?}");
    }
    let waited_s = ear.words[2].from_s - ear.words[1].from_s;
    assert!(waited_s < length_s(pull_up) + NO_PAUSE_S, "{waited_s}");
}

/// Over flat land and far from any airport, with every alert of the ground on.
fn over_the_land() -> Flier {
    let mut flier = Flier::at(270.0, 25.0, 270.0);
    flier.world.relief = Some(|_| FIELD_FT);
    flier.send(Command::Set(Setting::Hazards(HazardSetup {
        terrain: TerrainSetup::default(),
        ..HazardSetup::default()
    })));
    flier
}

/// A flight that is listened to.
struct Flight {
    flier: Flier,
    listener: Listener,
    ear: Ear,
}

/// Sinking so near the land that it is warned of; level there, which is a caution; and high above.
const NEAR: [f64; 2] = [1_550.0, 350.0];
const LEVEL: [f64; 2] = [0.0, 350.0];
const HIGH: [f64; 2] = [0.0, 2_500.0];

impl Flight {
    fn new() -> Self {
        let mut flight = Self {
            flier: over_the_land(),
            listener: Listener::default(),
            ear: Ear::new(),
        };
        flight.fly(HIGH, 3.0);
        assert_eq!(flight.ear.words, []);
        flight
    }

    /// Flies some seconds held at a sink and at a height above the land. Gives what was ordered.
    fn fly(&mut self, [fpm, up_ft]: [f64; 2], seconds: f64) -> Vec<Order> {
        let mut orders = Vec::new();
        for _ in 0..libm::round(seconds / FRAME_S) as u32 {
            (self.flier.altitude_ft, self.flier.vs_fpm) = (FIELD_FT + up_ft, -fpm);
            self.flier.fly(FRAME_S);
            let mixer = &mut self.ear.mixer;
            self.listener.hear(1, &self.flier.suite, 1.0, |order| {
                orders.push(order);
                mixer.obey(order);
                true
            });
            self.ear.listen();
        }
        orders
    }

    /// What was heard from the word number `from` on.
    fn since(&self, from: usize) -> Vec<Sound> {
        self.ear.sounds().split_off(from)
    }
}

const PULL_UP: Sound = Sound::TerrainTwicePullUp;

#[test]
fn it_is_heard_from_the_avionics_for_as_long_as_it_stands() {
    let mut flight = Flight::new();
    let orders = flight.fly(NEAR, 20.0);
    let once = |order: &Order| matches!(order, Order::Play(_));
    assert!(!orders.iter().any(once), "none waits in a queue");
    let said = flight.since(0);
    assert_eq!(said, [PULL_UP].repeat(said.len()));
    assert!(said.len() >= 6, "{said:?}");
    let first = flight.ear.words[0].from_s;
    assert!(first < 3.0 + 1.2, "{first}");
    assert!(flight.ear.pauses().iter().all(|s| *s < NO_PAUSE_S));

    // The crew silences it: at most the word that is being said is finished.
    let silence = Command::Alert(AlertCommand::SilenceTerrain);
    flight.flier.send(silence);
    flight.fly(NEAR, 10.0);
    assert!(flight.ear.words.len() <= said.len() + 1);
    assert!(flight.flier.suite.hazards.terrain.is_some());

    // It is gone, and comes back.
    flight.fly(HIGH, 3.0);
    let before = flight.ear.words.len();
    flight.fly(NEAR, 10.0);
    assert!(flight.ear.words.len() >= before + 3);
    flight.fly(HIGH, 6.0);
    let after = flight.ear.words.len();
    flight.fly(HIGH, 6.0);
    assert_eq!(flight.ear.words.len(), after);
}

/// Another aircraft, right ahead at the same height.
fn traffic_ahead(sensed: &mut Sensed) {
    let Some((fix, air)) = sensed.gps.zip(sensed.air) else {
        return;
    };
    sensed.traffic = Some(vec![Traffic {
        ident: "N1".to_owned(),
        at: fix.at.moved(fix.track_deg, 0.3),
        altitude_ft: Some(air.pressure_alt_ft),
        track_deg: Some(fix.track_deg + 180.0),
        ground_speed_kt: 100.0,
        ..Traffic::default()
    }]);
}

/// It comes near the selected altitude and meets traffic while it is warned of the ground. Of the
/// two is told afterwards what is still so.
#[test]
fn traffic_and_the_selected_altitude_are_told_after_it_while_they_still_hold() {
    for (stays, wanted) in [
        (true, [Sound::Traffic, Sound::Altitude].as_slice()),
        (false, &[Sound::Altitude]),
    ] {
        let mut flight = Flight::new();
        // Wait for the terrain scan before crossing the altitude threshold or meeting
        // traffic. Otherwise a call can finish before the warning even starts.
        flight.fly(NEAR, 2.0);
        assert_eq!(flight.flier.suite.hazards.pull_up(), Some(PULL_UP));
        flight
            .flier
            .send(Command::Select(Select::Altitude(FIELD_FT + 170.0)));
        flight.fly([1_550.0, 395.0], 0.5);
        flight.flier.fault = traffic_ahead;
        let mut orders = flight.fly(NEAR, 3.0);
        assert!(flight.flier.suite.hazards.traffic_alert().is_some());
        if !stays {
            flight.flier.fault = |_| {};
        }
        orders.extend(flight.fly(NEAR, 1.0));
        for sound in [Sound::Traffic, Sound::Altitude] {
            assert!(orders.contains(&Order::Play(sound)), "{sound:?}");
        }

        let said = flight.since(0);
        let first = said.iter().position(|sound| *sound == PULL_UP).unwrap();
        let during = &said[first..];
        assert!(during.iter().all(|sound| *sound == PULL_UP), "{said:?}");
        flight.fly(LEVEL, 6.0);
        let mut after = flight.since(said.len());
        after.retain(|sound| *sound != PULL_UP);
        assert_eq!(after, wanted, "traffic stays: {stays}");
    }
}

#[test]
fn the_autopilot_is_let_go_by_hand_under_it() {
    let mut flight = Flight::new();
    flight.flier.send(Command::Afcs(AfcsKey::Autopilot));
    flight.fly(HIGH, 1.0);
    flight.fly(NEAR, 4.0);
    assert!(flight.flier.suite.afcs.is_engaged());
    flight.flier.send(Command::Afcs(AfcsKey::Disconnect));
    let orders = flight.fly(NEAR, FRAME_S);
    let held = orders.iter().find_map(|order| match order {
        Order::Hold(held) => Some((held.pull_up, held.disconnect)),
        _ => None,
    });
    assert_eq!(held, Some((Some(PULL_UP), Some(LetGo::ByHand))));
    assert!(!orders.contains(&Order::Play(Sound::Disconnect)));
}
