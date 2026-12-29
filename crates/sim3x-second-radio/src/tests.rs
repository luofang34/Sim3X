extern crate std;

mod com_settings;
mod course;
mod keys;
mod knobs;
mod lines;
mod lookup;
mod memory;
mod messages;
mod navigation;
mod owned;
mod power;
mod screen;
mod search;
mod speech;
mod timer;

use std::vec::Vec;

use sim3x_lines::{ComChannel, NavChannel, Refused, Volume};

use super::*;

/// A step of the tests, seconds. Sums of it are exact.
const STEP_S: f64 = 0.25;

fn com(khz: u32) -> ComChannel {
    ComChannel::new(khz).unwrap()
}

fn nav(khz: u32) -> NavChannel {
    NavChannel::new(khz).unwrap()
}

fn pair<T>(active: T, standby: T) -> Pair<T> {
    Pair { active, standby }
}

/// What the unit of the tests has kept.
fn kept() -> Memory {
    Memory::new(
        pair(com(119_100), com(121_900)),
        pair(nav(117_400), nav(115_400)),
        Volume::new(0.5).unwrap(),
        Volume::new(0.4).unwrap(),
    )
}

/// A unit with what reaches it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bench {
    radio: SecondRadio,
    inputs: Inputs,
}

impl Bench {
    fn of(memory: Memory, setup: Setup) -> Self {
        let mut bench = Self {
            radio: SecondRadio::remembered(memory, setup),
            inputs: Inputs::default(),
        };
        bench.wait(STEP_S);
        bench
    }

    /// A unit that has been working all along.
    fn new() -> Self {
        Self::of(kept(), Setup::default())
    }

    /// One whose line to the display is there.
    fn on_line() -> Self {
        let setup = Setup {
            hears_display: true,
            ..Setup::default()
        };
        Self::of(kept(), setup)
    }

    /// One that shows `function` below the active frequency for navigation.
    fn with(function: Function) -> Self {
        let memory = Memory { function, ..kept() };
        Self::of(memory, Setup::default())
    }

    fn wait(&mut self, for_s: f64) {
        let mut left_s = for_s;
        while left_s > 0.0 {
            self.radio.step(&self.inputs, STEP_S);
            left_s -= STEP_S;
        }
    }

    fn act(&mut self, action: Action) -> Result<(), Refused> {
        self.radio.act(action)
    }

    /// Presses `key` and lets it go at once.
    fn press(&mut self, key: Key) -> Result<(), Refused> {
        let down = self.act(Action::Down(key));
        self.act(Action::Up(key)).and(down)
    }

    /// Takes the supply away for `for_s`, and waits until the unit works again.
    fn lose_supply(&mut self, for_s: f64) {
        self.inputs.is_fed = false;
        self.wait(for_s);
        self.inputs.is_fed = true;
        while !self.radio.is_working() {
            self.wait(STEP_S);
        }
    }

    fn view(&self) -> View {
        self.radio.view().unwrap()
    }

    fn nav_view(&self) -> NavView {
        match self.view().side {
            Side::Nav(nav) => nav,
            Side::Page(page) => panic!("{page:?} is open"),
        }
    }

    fn page(&self) -> Option<PageView> {
        match self.view().side {
            Side::Nav(_) => None,
            Side::Page(page) => Some(page),
        }
    }

    /// The radio whose search is open.
    fn searches(&self) -> Option<Band> {
        match self.page() {
            Some(PageView::Search(search)) => Some(search.band),
            _ => None,
        }
    }

    /// What the list of messages has, from above.
    fn told(&self) -> Vec<Message> {
        self.radio.messages().into_iter().flatten().collect()
    }

    /// The channels of the radio for speech, kilohertz.
    fn com(&self) -> [u32; 2] {
        let channels = self.radio.memory().com.channels;
        [channels.active.khz(), channels.standby.khz()]
    }

    /// The channels of the receiver for navigation, kilohertz.
    fn nav(&self) -> [u32; 2] {
        let channels = self.radio.memory().nav.channels;
        [channels.active.khz(), channels.standby.khz()]
    }

    /// The names of the soft keys.
    fn names(&self) -> [&'static str; 2] {
        self.view()
            .soft_keys
            .map(|key| key.map_or("", SoftKey::as_str))
    }

    /// The words for the double knob: outer, inner and push. One word for both parts of it
    /// stands first.
    fn double(&self) -> [&'static str; 3] {
        words(self.view().bar.double)
    }

    /// The words for the small knob.
    fn small(&self) -> [&'static str; 3] {
        words(self.view().bar.small)
    }
}

fn words(words: Option<Words>) -> [&'static str; 3] {
    match words {
        None => [""; 3],
        Some(Words::Hold(what)) => [what, "", ""],
        Some(Words::Does { turn, push }) => {
            let [outer, inner] = match turn {
                Turn::Whole(both) => [both, ""],
                Turn::Each { outer, inner } => [outer, inner],
            };
            [outer, inner, push.unwrap_or_default()]
        }
    }
}

const SQUELCH: [&str; 3] = ["COM VOL", "", "Push SQ"];
const NOTHING: [&str; 3] = [""; 3];

/// Everything a crew does in a short while, half of it before and half after `between`.
fn work_through(bench: &mut Bench, between: impl FnOnce(&mut Bench)) {
    let turned = [
        Action::Outer(2),
        Action::Inner(3),
        Action::Small(-7),
        Action::Down(Key::SmallKnob),
    ];
    for action in turned {
        assert_eq!(bench.act(action), Ok(()));
        bench.wait(STEP_S);
    }
    between(bench);
    bench.wait(2.0);
    assert_eq!(bench.act(Action::Up(Key::SmallKnob)), Ok(()));
    assert_eq!(bench.press(Key::DoubleKnob), Ok(()));
    assert_eq!(bench.act(Action::Inner(-1)), Ok(()));
    bench.wait(31.0);
    assert_eq!(bench.act(Action::PastStop), Ok(()));
    bench.wait(1.5);
}

#[test]
fn a_copy_in_the_middle_goes_on_as_the_original_does() {
    let mut original = Bench::new();
    let mut copy = None;
    work_through(&mut original, |bench| copy = Some(*bench));
    let mut copy = copy.unwrap();
    assert_ne!(copy, original);
    // The second half once more, from the copy.
    copy.wait(2.0);
    copy.act(Action::Up(Key::SmallKnob)).unwrap();
    copy.press(Key::DoubleKnob).unwrap();
    copy.act(Action::Inner(-1)).unwrap();
    copy.wait(31.0);
    copy.act(Action::PastStop).unwrap();
    copy.wait(1.5);
    assert_eq!(copy, original);
    assert_eq!(copy.radio.view(), original.radio.view());
}

#[test]
fn a_step_that_is_no_time_counts_as_none() {
    let mut bench = Bench::new();
    bench.act(Action::Down(Key::Transfer)).unwrap();
    let before = bench;
    for step_s in [0.0, -5.0, f64::NAN, f64::INFINITY] {
        bench.radio.step(&bench.inputs, step_s);
        assert_eq!(bench, before, "{step_s}");
    }
}
