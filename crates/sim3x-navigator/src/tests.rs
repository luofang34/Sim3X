//! The unit on a bench.

extern crate std;

mod air;
mod checklists;
mod cleaning;
mod databases;
mod dead_reckoning;
mod descent;
mod emergency;
mod finding;
mod fuel;
mod fuel_plan;
mod home;
mod keys;
mod light;
mod logs;
mod map;
mod messages;
mod own;
mod plan;
mod position;
mod power;
mod prediction;
mod procedures;
mod receiving;
mod reminders;
mod settings;
mod sidetone;
mod speaking;
mod start;
mod system;
mod timers;
mod trip;
mod trip_plan;
mod tuning;

use std::borrow::ToOwned;
use std::format;
use std::string::{String, ToString};
use std::vec;
use std::vec::Vec;

use sim3x_lines::{
    ComChannel, ComSpacing, Direction, Latitude, Longitude, NavChannel, PositionReport,
    PressureAltitude, Refused, Seconds, StationIdent, Volume,
};

use super::*;

/// A step of the tests, seconds. Sums of it are exact.
const STEP_S: f64 = 0.25;
/// The 25th of December 2026.
const TODAY: Day = Day::new(20_812);

const PRODUCT: Product = Product {
    name: "Navigator",
    short_name: "NAV",
    copyright: "(c) somebody",
    software: "6.73",
    receiver_software: "5.2",
    serial: "12345",
    system: "ABCDE",
    parts: &[("COM", "2.1"), ("NAV", "6.0")],
};

fn com(khz: u32) -> ComChannel {
    ComChannel::new(khz).unwrap()
}

fn nav(khz: u32) -> NavChannel {
    NavChannel::new(khz).unwrap()
}

/// Radios on 118.000 with 124.850, and on 110.30 with 113.00.
fn memory() -> Memory {
    let half = Volume::new(0.5).unwrap();
    Memory::new(Radios::new(
        Pair {
            active: com(118_000),
            standby: com(124_850),
        },
        Pair {
            active: nav(110_300),
            standby: nav(113_000),
        },
        half,
        half,
    ))
}

fn setup() -> Setup {
    Setup {
        product: PRODUCT,
        ..Setup::default()
    }
}

fn report() -> PositionReport {
    PositionReport {
        latitude: Latitude::new(40.0).unwrap(),
        longitude: Longitude::new(-75.0).unwrap(),
        height: None,
        ground_speed: None,
        track: None,
        kind: None,
        accuracy: None,
        utc: None,
    }
}

/// Everything a healthy unit is told.
fn healthy() -> Inputs {
    Inputs {
        satellites: Satellites {
            report: Some(report()),
            are_too_few: false,
            clock: Seconds::new(20_812.5 * 86_400.0).ok(),
            ..Satellites::NONE
        },
        heading: Direction::new(90.0).ok(),
        pressure_altitude: PressureAltitude::new(3_000.0).ok(),
        ..Inputs::only(true)
    }
}

/// A unit with what reaches it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bench {
    unit: Navigator,
    inputs: Inputs,
}

impl Bench {
    fn of(memory: Memory, setup: Setup) -> Self {
        let mut bench = Self {
            unit: Navigator::remembered(memory, setup),
            inputs: healthy(),
        };
        bench.wait(STEP_S);
        bench
    }

    /// A unit that has been working all along.
    fn new() -> Self {
        Self::of(memory(), setup())
    }

    /// One whose supply has just come.
    fn starting(memory: Memory, card: Option<Card>) -> Self {
        let mut bench = Self::of(memory, setup());
        bench.inputs.card = card;
        bench.lose_supply();
        bench
    }

    /// One on the page of the self-test.
    fn testing() -> Self {
        let mut bench = Self::starting(memory(), None);
        bench.touch(Touch::Anywhere).unwrap();
        bench.touch(Touch::Continue).unwrap();
        bench
    }

    fn wait(&mut self, for_s: f64) {
        let mut left_s = for_s;
        while left_s > 0.0 {
            self.unit.step(&self.inputs, STEP_S);
            left_s -= STEP_S;
        }
    }

    /// Takes the supply away and gives it back.
    fn lose_supply(&mut self) {
        self.inputs.is_fed = false;
        self.wait(1.0);
        self.inputs.is_fed = true;
        self.wait(STEP_S);
    }

    fn touch(&mut self, touch: Touch) -> Result<(), Refused> {
        self.unit.act(Action::Touch(touch))
    }

    fn down(&mut self, key: Key) {
        self.unit.act(Action::Down(key)).unwrap();
    }

    fn up(&mut self, key: Key) -> Result<(), Refused> {
        self.unit.act(Action::Up(key))
    }

    /// Presses `key` and lets it go at once.
    fn press(&mut self, key: Key) -> Result<(), Refused> {
        self.down(key);
        self.up(key)
    }

    fn turn(&mut self, knob: Knob, clicks: i32) -> Result<(), Refused> {
        self.unit.act(Action::Turn(knob, clicks))
    }

    /// The active and the standby channel of `side`, kilohertz.
    fn khz(&self, side: Side) -> [u32; 2] {
        let channels = self.unit.memory().radios.channels(side);
        [channels.active.khz(), channels.standby.khz()]
    }

    fn window(&self) -> RadioWindow {
        self.view().radio
    }

    fn digits(&mut self, digits: &[u8]) {
        for digit in digits {
            self.touch(Touch::Digit(*digit)).unwrap();
        }
    }

    fn view(&self) -> View {
        match self.unit.screen() {
            Some(Screen::Page(view)) => view,
            other => panic!("{other:?}"),
        }
    }

    fn page(&self) -> PageView {
        self.view().page
    }

    fn is_home(&self) -> bool {
        matches!(self.page(), PageView::Home(_))
    }

    /// What the unit tells of itself, in the list of messages.
    fn messages(&self) -> Vec<Message> {
        let lines = self.listed().into_iter();
        let of_the_unit = lines.filter_map(|line| match line {
            MessageLine::Unit(message) => Some(message),
            MessageLine::Crew(_) => None,
        });
        of_the_unit.collect()
    }

    /// Opens the list of messages, reads it from its beginning to its end, and leaves it.
    fn listed(&self) -> Vec<MessageLine> {
        let mut copy = *self;
        copy.touch(Touch::Messages).unwrap();
        let mut read = Vec::new();
        loop {
            let PageView::Messages(list) = copy.page() else {
                panic!("{:?}", copy.page());
            };
            for message in list.lines.into_iter().flatten() {
                if !read.contains(&message) {
                    read.push(message);
                }
            }
            if copy.touch(Touch::Down).is_err() {
                return read;
            }
        }
    }
}

#[test]
fn a_copy_in_the_middle_goes_on_as_the_original_does() {
    let work = |bench: &mut Bench| {
        bench.wait(1.0);
        bench.up(Key::Home).unwrap_or_default();
        bench.touch(Touch::Messages).unwrap();
        bench.inputs.satellites = Satellites::NONE;
        bench.wait(7.0);
    };
    let mut original = Bench::new();
    original.inputs.faults.fan = true;
    original.wait(1.0);
    original.down(Key::Home);
    let mut copy = original;
    work(&mut original);
    assert_ne!(copy, original);
    work(&mut copy);
    assert_eq!(copy, original);
    assert_eq!(copy.unit.screen(), original.unit.screen());
}

#[test]
fn a_step_that_is_no_time_counts_as_none() {
    let mut bench = Bench::new();
    bench.down(Key::Home);
    let before = bench;
    for step_s in [0.0, -5.0, f64::NAN, f64::INFINITY] {
        bench.unit.step(&bench.inputs, step_s);
        assert_eq!(bench, before, "{step_s}");
    }
}

// NUN-001, NUN-002
#[test]
fn the_parts_of_the_front_stand_on_their_sides_in_order() {
    assert_eq!(SCREEN, [600, 266]);
    let on = |edge| {
        Part::ALL
            .into_iter()
            .filter(move |part| part.edge() == edge)
    };
    let left = [Part::VolumeKnob, Part::CardSlot, Part::LightSensor];
    let right = [Part::HomeKey, Part::DirectToKey, Part::DoubleKnob];
    assert!(on(Edge::Left).eq(left));
    assert!(on(Edge::Right).eq(right));
}

#[test]
fn a_name_takes_visible_signs_and_no_more_than_its_places() {
    assert_eq!(Text::<4>::new("AB 1").unwrap().as_str(), "AB 1");
    assert!(Text::<4>::new("").unwrap().is_empty());
    for bad in ["ABCDE", "A\n", "\u{e4}"] {
        assert_eq!(
            Text::<4>::new(bad),
            Err(Refused::ValueOutOfRange),
            "{bad:?}"
        );
    }
}

#[test]
fn a_day_is_written_with_its_month_also_at_the_ends_of_months_and_years() {
    let days = [
        (0, "01-JAN-70"),
        (11_016, "29-FEB-00"),
        (11_017, "01-MAR-00"),
        (16_975, "23-JUN-16"),
        (20_818, "31-DEC-26"),
        (20_819, "01-JAN-27"),
    ];
    for (since, written) in days {
        assert_eq!(Day::new(since).to_string(), written);
    }
    let late = Seconds::new(86_399.9).unwrap();
    assert_eq!(Day::of(late), Day::new(0));
}
