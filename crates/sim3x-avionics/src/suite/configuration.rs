//! What whoever installs the display sets up in its configuration mode (190-01115-01 Rev. BA,
//! sec. 31.2), in which it shows no flight.

use core::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use super::Suite;
use super::load::Balance;
use super::status::DisplayPower;
use crate::aircraft::MassLayout;
use crate::refusal::Refusal;

/// What is set up, which the display goes by once it is saved.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Configuration {
    /// The aircraft with nothing aboard.
    pub empty: Balance,
    /// Whether SD-card flight data logging is enabled (190-02472-00 Rev. F, sec. 8.8).
    pub data_logging: bool,
}

/// Something done in the configuration mode, or to get there.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ConfigurationCommand {
    /// Has the display begin with this mode instead of the flight: its key is held while it
    /// starts.
    Enter,
    /// The weight of the empty aircraft, pounds.
    EmptyWeight(f64),
    /// The arm of the empty aircraft, inches.
    EmptyArm(f64),
    /// Both as the papers of the aircraft have them.
    RestoreEmpty,
    /// Enables or disables SD-card flight data logging (190-02472-00 Rev. F, sec. 8.8).
    DataLogging(bool),
    /// Keeps what is set up, and starts the display again for the flight.
    SaveAndReboot,
}

impl Suite {
    /// What is in force, to be changed.
    pub(in crate::suite) fn configuration(&self) -> Configuration {
        Configuration {
            empty: self.load.empty_aircraft(&self.aircraft.mass),
            data_logging: self.logs.data_logging,
        }
    }

    pub(in crate::suite) fn configure(
        &mut self,
        command: ConfigurationCommand,
    ) -> Result<(), Refusal> {
        if command == ConfigurationCommand::Enter {
            self.enter_configuration();
            return Ok(());
        }
        let mass = &self.aircraft.mass;
        let DisplayPower::Configuring(set_up) = &mut self.status.display else {
            return Err(Refusal::NotArmed);
        };
        let within = |spanned: RangeInclusive<f64>, value: f64| {
            let there = spanned.contains(&value).then_some(value);
            there.ok_or(Refusal::ValueOutOfRange)
        };
        match command {
            ConfigurationCommand::Enter => {}
            ConfigurationCommand::EmptyWeight(lb) => {
                set_up.empty.weight_lb = within(mass.empty_weights_lb(), lb)?;
            }
            ConfigurationCommand::EmptyArm(inches) => {
                set_up.empty.arm_in = within(mass.empty_arms_in(), inches)?;
            }
            ConfigurationCommand::RestoreEmpty => set_up.empty = mass.empty_aircraft(),
            ConfigurationCommand::DataLogging(on) => set_up.data_logging = on,
            ConfigurationCommand::SaveAndReboot => {
                // One that is as the papers have it follows them.
                let is_other = !is_alike(set_up.empty, mass.empty_aircraft());
                self.load.empty = is_other.then_some(set_up.empty);
                self.logs.data_logging = set_up.data_logging;
                self.restart_display();
            }
        }
        Ok(())
    }
}

/// Whether nobody can read a difference between two empty aircraft: they are entered to the
/// hundredth, and in kilograms too.
fn is_alike(one: Balance, other: Balance) -> bool {
    let near = |one: f64, other: f64| (one - other).abs() < 0.02;
    near(one.weight_lb, other.weight_lb) && near(one.arm_in, other.arm_in)
}

/// The manual has no limits for what is entered. These keep a slip of the finger out: the empty
/// aircraft weighs what an aircraft of its type can, and balances where one may.
impl MassLayout {
    /// The aircraft with nothing aboard, as its papers have it.
    #[must_use]
    pub const fn empty_aircraft(&self) -> Balance {
        Balance {
            weight_lb: self.empty_lb,
            arm_in: self.empty_arm_in,
        }
    }

    /// What it can weigh empty, pounds: from the foot of its envelopes to its greatest weight at
    /// takeoff. Nothing for an aircraft without an envelope.
    #[must_use]
    pub fn empty_weights_lb(&self) -> RangeInclusive<f64> {
        let least = self.corners().map(|[_, lb]| lb);
        least.fold(f64::INFINITY, f64::min)..=self.max_takeoff_lb
    }

    /// Where it can balance empty, inches: over the whole width of its envelopes. Nothing for an
    /// aircraft without one.
    #[must_use]
    pub fn empty_arms_in(&self) -> RangeInclusive<f64> {
        let arms = || self.corners().map(|[inches, _]| inches);
        arms().fold(f64::INFINITY, f64::min)..=arms().fold(f64::NEG_INFINITY, f64::max)
    }

    /// Whether `empty` is an aircraft that can be entered.
    pub(in crate::suite) fn can_be_empty(&self, empty: Balance) -> bool {
        self.empty_weights_lb().contains(&empty.weight_lb)
            && self.empty_arms_in().contains(&empty.arm_in)
    }

    fn corners(&self) -> impl Iterator<Item = [f64; 2]> {
        let envelopes = self.categories.iter();
        envelopes.flat_map(|category| category.envelope.iter().copied())
    }
}
