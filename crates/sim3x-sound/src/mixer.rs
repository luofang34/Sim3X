//! What a loudspeaker is given: the sounds in the order of their urgency, over the tones
//! that are held.

use core::cmp::Reverse;

use sim3x_avionics::suite::alerts::Sound;

use crate::bank::Bank;
use crate::held::{Held, LetGo, Sounders, is_same};
use crate::radio::{Message, Voices};
use crate::urgency::Urgency;

/// Sounds that can wait for their turn, twice as many as the avionics keep.
const WAITING: usize = 32;
/// Seconds in which a sound that is cut short fades.
const FADE_S: f64 = 0.01;
/// Seconds between a sound and the next.
const PAUSE_S: f64 = 0.12;
/// Seconds after which held tones stop if they have not been ordered again: whoever orders
/// them has stopped, and a tone must not outlast its cause.
const RENEWED_S: f64 = 0.6;
/// What is left of the held tones while something is said over them.
const UNDER_A_VOICE: f64 = 0.3;

/// How loud it is, from zero to one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Levels {
    /// The alerts.
    pub alerts: f32,
    /// The tone of messages, as a part of that of the alerts.
    pub messages: f32,
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            alerts: 1.0,
            messages: 1.0,
        }
    }
}

/// What a mixer is told to do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Order {
    /// Plays a sound once, when its turn comes.
    Play(Sound),
    /// Holds these tones and this warning and lets go of the others. To be repeated while they
    /// hold.
    Hold(Held),
    /// Sets how loud it is.
    Level(Levels),
    /// A communication radio receives this message from here on, over and over, or nothing.
    Receive {
        /// The radio.
        radio: u8,
        /// The message.
        message: Option<Message>,
        /// Seconds since its beginning.
        from_s: f64,
    },
    /// Plays what was last received on the radio that is talked on once more; while it
    /// plays, what was received before that.
    PlayBack,
}

/// A sound that is heard now.
#[derive(Debug, Clone, Copy)]
struct Heard {
    sound: Sound,
    /// The next of its samples.
    at: usize,
    /// It is being cut short, and this much of it is left.
    fading: Option<f64>,
}

impl Heard {
    const fn begin(sound: Sound) -> Self {
        Self {
            sound,
            at: 0,
            fading: None,
        }
    }

    fn cut_short(&mut self) {
        self.fading = self.fading.or(Some(1.0));
    }

    /// The next of its samples until it has ended.
    fn next(&mut self, bank: &Bank, rate: f64) -> Option<f64> {
        let sample = bank.sample(self.sound, self.at)?;
        self.at = self.at.saturating_add(1);
        let left = self.fading.unwrap_or(1.0);
        if let Some(fading) = &mut self.fading {
            *fading -= 1.0 / (FADE_S * rate);
        }
        (left > 0.0).then_some(f64::from(sample) * left)
    }
}

/// The sounds that wait, in the order they came, and the free places after them.
#[derive(Debug, Clone, Default)]
struct Waiting([Option<Sound>; WAITING]);

impl Waiting {
    fn has_room(&self) -> bool {
        self.0.iter().any(Option::is_none)
    }

    fn push(&mut self, sound: Sound) {
        if let Some(place) = self.0.iter_mut().find(|place| place.is_none()) {
            *place = Some(sound);
        }
    }

    /// Keeps those that `which` names by their place, and moves them up.
    fn keep(&mut self, which: impl Fn(usize, Sound) -> bool) {
        let kept = self.0.into_iter().flatten().enumerate();
        let mut kept = kept.filter(|(place, sound)| which(*place, *sound));
        for place in &mut self.0 {
            *place = kept.next().map(|(_, sound)| sound);
        }
    }

    fn tells_of(&self, sound: Sound) -> bool {
        self.0.iter().flatten().any(|other| is_same(*other, sound))
    }

    /// Puts what `now` gives for each in its place, and lets go of those it gives nothing for.
    fn renew(&mut self, now: impl Fn(Sound) -> Option<Sound>) {
        let mut renewed = self.0.into_iter().flatten().filter_map(now);
        for place in &mut self.0 {
            *place = renewed.next();
        }
    }

    /// Takes out the most urgent of `which`, the first of them if there are several.
    fn take_most_urgent(&mut self, which: impl Fn(Sound) -> bool) -> Option<Sound> {
        let waiting = self.0.iter().flatten().copied().enumerate();
        let waiting = waiting.filter(|(_, sound)| which(*sound));
        let (next, sound) =
            waiting.min_by_key(|(place, sound)| (Reverse(Urgency::of(*sound)), *place))?;
        self.keep(|place, _| place != next);
        Some(sound)
    }
}

/// Mixes the sounds of a [`Bank`]. It neither allocates nor frees anything after it is made.
#[derive(Debug, Clone)]
pub struct Mixer {
    bank: Bank,
    rate: f64,
    levels: Levels,
    heard: Option<Heard>,
    /// The tone of the autopilot that the crew let go of, which is heard beside the rest.
    let_go: Option<Heard>,
    waiting: Waiting,
    /// Samples until the next sound may begin.
    pause: u32,
    held: Held,
    /// The warning that is held has been said since anything else was.
    is_after_a_pull_up: bool,
    /// Seconds since the held tones were ordered.
    unrenewed_s: f64,
    /// How much of the held tones is heard, which sinks under a voice.
    room: f64,
    sounders: Sounders,
    voices: Voices,
}

impl Mixer {
    /// A mixer for the sounds in `bank`, at the rate of the bank.
    #[must_use]
    pub fn new(bank: Bank) -> Self {
        Self {
            rate: f64::from(bank.rate_hz()),
            bank,
            levels: Levels::default(),
            heard: None,
            let_go: None,
            waiting: Waiting::default(),
            pause: 0,
            held: Held::default(),
            is_after_a_pull_up: false,
            unrenewed_s: 0.0,
            room: 1.0,
            sounders: Sounders::default(),
            voices: Voices::default(),
        }
    }

    /// Whether another sound can wait. While none can, orders are to be left where they are.
    #[must_use]
    pub fn has_room(&self) -> bool {
        self.waiting.has_room()
    }

    /// The sound being heard.
    #[must_use]
    pub fn heard(&self) -> Option<Sound> {
        self.heard.map(|heard| heard.sound)
    }

    /// Does what it is told.
    pub fn obey(&mut self, order: Order) {
        match order {
            Order::Play(sound) => self.play(sound),
            Order::Hold(held) => self.follow(held),
            Order::Level(levels) => self.levels = levels,
            Order::Receive {
                radio,
                message,
                from_s,
            } => self.voices.receive(radio, message, from_s, &self.bank),
            Order::PlayBack => self.voices.play(&self.bank),
        }
    }

    /// Falls silent and forgets what waits.
    pub fn hush(&mut self) {
        self.waiting = Waiting::default();
        self.hold_nothing();
        self.voices.hush();
        self.cut_short(|_| true);
    }

    /// Holds what `held` has, and begins and ends what begins and ends with it.
    fn follow(&mut self, held: Held) {
        let was = self.held;
        if held.pull_up.is_some() && was.pull_up.is_none() {
            self.is_after_a_pull_up = false;
            if let Some(heard) = self.heard
                && heard.fading.is_none()
                && Urgency::of(heard.sound) < Urgency::Warning
                && !self.waiting.tells_of(heard.sound)
            {
                // It will not have been told to its end.
                self.waiting.push(heard.sound);
            }
            self.cut_short(|heard| Urgency::of(heard) < Urgency::Warning);
        }
        if held.pull_up.or(was.pull_up).is_some() {
            // What waits is dropped with its cause. A warning was given to be said once.
            self.waiting.renew(|sound| match Urgency::of(sound) {
                Urgency::Warning => Some(sound),
                _ => held.standing.now(sound),
            });
        }
        let by_hand = |held: &Held| held.disconnect == Some(LetGo::ByHand);
        if by_hand(&held) && !by_hand(&was) {
            self.let_go = Some(Heard::begin(Sound::Disconnect));
        } else if !by_hand(&held) {
            self.let_go.iter_mut().for_each(Heard::cut_short);
        }
        self.held = held;
        self.unrenewed_s = 0.0;
    }

    fn hold_nothing(&mut self) {
        self.held = Held::default();
        self.let_go.iter_mut().for_each(Heard::cut_short);
    }

    /// Has `sound` wait for its turn. Under a warning that goes on and on it waits once, however
    /// often it is given.
    fn wait(&mut self, sound: Sound) {
        if self.held.pull_up.is_none() || !self.waiting.tells_of(sound) {
            self.waiting.push(sound);
        }
    }

    fn play(&mut self, sound: Sound) {
        self.wait(sound);
        if Urgency::of(sound) == Urgency::Warning {
            self.cut_short(|heard| Urgency::of(heard) < Urgency::Warning);
        }
    }

    fn cut_short(&mut self, which: impl Fn(Sound) -> bool) {
        if let Some(heard) = self.heard.as_mut().filter(|heard| which(heard.sound)) {
            heard.cut_short();
        }
    }

    /// The next samples for the left and the right ear, between minus one and one.
    pub fn next_frame(&mut self) -> [f32; 2] {
        if self.heard.is_none() {
            self.begin_next();
        }
        let sound = self.sample_of_sound();
        self.unrenewed_s += 1.0 / self.rate;
        if self.unrenewed_s > RENEWED_S {
            self.hold_nothing();
        }
        let aim = if self.heard.is_some() {
            UNDER_A_VOICE
        } else {
            1.0
        };
        let step = 1.0 / (0.05 * self.rate);
        self.room += (aim - self.room).clamp(-step, step);
        let held = &self.held;
        let voices = self.voices.next(held.radios, held.talked_on, &self.bank);
        let tones = self.sounders.next(held, voices, self.rate);
        let let_go = self.let_go.as_mut();
        let let_go = let_go.and_then(|tone| tone.next(&self.bank, self.rate));
        if let_go.is_none() {
            self.let_go = None;
        }
        let tones = tones.map(|tones| tones + let_go.unwrap_or(0.0));
        let alerts = f64::from(self.levels.alerts);
        tones.map(|tones| ((sound + tones * self.room) * alerts).clamp(-1.0, 1.0) as f32)
    }

    /// What is to be heard next: the most urgent of the sounds that wait, the first of them if
    /// there are several.
    ///
    /// A warning that is held is said again and again. Another one comes before it, and of what
    /// may speak between its words one after each. All else waits for its end.
    fn take_next(&mut self) -> Option<Sound> {
        let Some(pull_up) = self.held.pull_up else {
            return self.waiting.take_most_urgent(|_| true);
        };
        let may_come_between = self.is_after_a_pull_up;
        let next = self.waiting.take_most_urgent(|sound| {
            Urgency::of(sound) == Urgency::Warning
                || may_come_between && Urgency::speaks_between(sound)
        });
        self.is_after_a_pull_up = next.is_none();
        next.or(Some(pull_up))
    }

    /// Begins the next sound once the pause after the last is over.
    fn begin_next(&mut self) {
        if self.pause > 0 {
            self.pause -= 1;
            return;
        }
        let Some(sound) = self.take_next() else {
            return;
        };
        self.heard = Some(Heard::begin(sound));
    }

    fn sample_of_sound(&mut self) -> f64 {
        let Some(heard) = &mut self.heard else {
            return 0.0;
        };
        let loud = match heard.sound {
            Sound::Chime => f64::from(self.levels.messages),
            _ => 1.0,
        };
        if let Some(sample) = heard.next(&self.bank, self.rate) {
            return sample * loud;
        }
        // What cuts a sound short does not wait.
        self.pause = if heard.fading.is_some() {
            0
        } else {
            (PAUSE_S * self.rate) as u32
        };
        self.heard = None;
        0.0
    }
}
