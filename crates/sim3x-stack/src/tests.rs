//! The units and the display together, as a host steps them.

mod checklists;
mod hazards;
mod map;
mod minimums;
mod navigator;
mod one_truth;
mod plan;
mod power;
mod second_radio_course;
mod second_radio_light;
mod second_radio_search;
mod sky;
mod sound;
mod standby;
mod stations;
mod transponder;
mod without;

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::c172s;
use sim3x_avionics::command::{Command, RadioCommand, TunerId};
use sim3x_avionics::demo::{Flier, World};
use sim3x_avionics::refusal::Refusal;
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::sensed::failures::{Failure, Failures};
use sim3x_lines::{Radio, SupplyInput};
use sim3x_second_radio::{Action, Key};

use crate::aircraft::n642sp;
use crate::{Feeds, Fitting, Kept, Listening, Stack, Told};

const STEP_S: f64 = 0.1;
const LIVE: SupplyInput = SupplyInput::Volts(28.0);
const DEAD: SupplyInput = SupplyInput::Volts(0.0);
const COM2: TunerId = TunerId::Com(1);
const NAV2: TunerId = TunerId::Nav(1);

/// An aircraft in the air with its display and its units.
#[derive(Clone)]
struct Bench {
    suite: Suite,
    stack: Stack,
    told: Told,
    failures: Failures,
    /// What the sensors give at every step.
    readings: Sensed,
}

impl Bench {
    fn fitted(fitting: &Fitting) -> Self {
        let suite = Suite::new(c172s("N12345"));
        let stack = Stack::new(fitting, &Kept::default(), &suite.radios).unwrap();
        let mut bench = Self {
            suite,
            stack,
            told: Told::only(Feeds::all(LIVE)),
            failures: Failures::default(),
            readings: Flier::touring().suite.sensed,
        };
        bench.step();
        bench
    }

    fn new() -> Self {
        Self::fitted(&n642sp())
    }

    fn step(&mut self) {
        let mut sensed = self.readings.clone();
        self.failures.apply(&mut sensed);
        self.stack
            .step(&self.told, &self.failures, &mut sensed, STEP_S);
        self.readings.uptime_s += STEP_S;
        self.suite
            .step_with(sensed, STEP_S, &World::default(), &mut self.stack);
    }

    fn wait(&mut self, seconds: f64) {
        for _ in 0..(seconds / STEP_S).round() as usize {
            self.step();
        }
    }

    /// The bus that feeds the display and the units is dead for so many seconds, and then live.
    fn go_dark(&mut self, seconds: f64) {
        self.told.feeds = Feeds::all(DEAD);
        for _ in 0..(seconds / STEP_S).round() as usize {
            let mut sensed = Sensed {
                display_unpowered: true,
                ..Sensed::default()
            };
            self.stack
                .step(&self.told, &self.failures, &mut sensed, STEP_S);
        }
        self.told.feeds = Feeds::all(LIVE);
        self.suite = self.suite.restarted();
    }

    /// The crew asks for `command` at the display.
    fn ask(&mut self, command: RadioCommand) -> Result<(), Refusal> {
        let (command, world) = (Command::Radio(command), World::default());
        self.suite.command_with(command, &world, &mut self.stack)
    }

    /// The hand works the second radio.
    fn work(&mut self, action: Action) {
        self.stack.second_radio_mut().unwrap().act(action).unwrap();
    }

    /// What the display has in use and waiting on the second radio, for speech and for
    /// navigation.
    fn shown(&self) -> [u32; 4] {
        let ([_, com], [_, nav]) = (&self.suite.radios.com, &self.suite.radios.nav);
        [
            com.active_khz,
            com.standby_khz,
            nav.active_khz,
            nav.standby_khz,
        ]
    }

    /// What it is on itself.
    fn tuned(&self) -> [u32; 4] {
        let memory = self.stack.second_radio().unwrap().memory();
        let (com, nav) = (memory.com.channels, memory.nav.channels);
        [
            com.active.khz(),
            com.standby.khz(),
            nav.active.khz(),
            nav.standby.khz(),
        ]
    }

    fn listening(&self) -> Listening {
        self.stack.listening(Radio::Second, &self.suite.radios)
    }
}
