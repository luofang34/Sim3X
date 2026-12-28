//! The unit from one step to the next.

mod power;
mod readings;

use crate::{Air, Attitude, Heading, Inputs, Limits, Memory, Setup, StandbyDisplay, View};

/// The step of the tests, seconds.
const STEP_S: f64 = 0.1;

/// A unit and what reaches it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bench {
    unit: StandbyDisplay,
    inputs: Inputs,
}

impl Bench {
    /// One in level flight on a bus that is `fed`, before its first step.
    fn on(is_fed: bool) -> Self {
        let inputs = Inputs {
            is_fed,
            attitude: Some(Attitude::default()),
            heading: Some(Heading {
                deg: 78.0,
                is_doubtful: false,
            }),
            air: Some(Air {
                ias_kt: 100.0,
                pressure_alt_ft: 3_000.0,
                vertical_fpm: 0.0,
            }),
            ..Inputs::default()
        };
        Self {
            unit: StandbyDisplay::new(Setup::default(), Memory::default()),
            inputs,
        }
    }

    /// One that comes on now.
    fn coming_on() -> Self {
        let mut bench = Self::on(false);
        bench.wait(STEP_S);
        bench.inputs.is_fed = true;
        bench
    }

    /// Lets `seconds` go by.
    fn wait(&mut self, seconds: f64) {
        for _ in 0..(seconds / STEP_S).round() as u32 {
            self.unit.step(&self.inputs, STEP_S);
        }
    }

    /// Holds the key for `seconds` and lets go of it.
    fn hold(&mut self, seconds: f64) {
        self.inputs.power_is_down = true;
        self.wait(seconds);
        self.inputs.power_is_down = false;
        self.wait(STEP_S);
    }

    fn view(&self) -> View {
        self.unit.view().unwrap()
    }

    fn is_lit(&self) -> bool {
        self.unit.view().is_some()
    }
}

/// The limits that a unit has if nobody sets others.
fn limits() -> Limits {
    Limits::default()
}
