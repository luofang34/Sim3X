//! What every unit beside the display has in common, whatever it is for.
//!
//! A [`Supply`] says whether a unit is fed, and a [`Unit`] whether it is off, starting,
//! working or failed. A [`Line`] is judged where it is received, and a [`Key`] tells a press
//! from a key that is held. [`Notices`] are what a unit has to say, and what of that was read.
//!
//! Each of them is a small value that is stepped by its owner. It reads no clock: the length
//! of a step is given in seconds, and one that is negative or not finite counts as no time. Its
//! limits are given too, from the setup of the unit. What is not known never speaks for a unit:
//! with a limit that is not finite there are never enough volts, no start ends well, and no gap
//! is ridden through. Everything that is remembered lies in the value, so a copy goes on as the
//! original does.
//!
//! The units are built on this crate, and it knows none of them. What puts them together with
//! the display is not here. Where a rule is marked as assumed, no source for it was found.
#![no_std]

mod elapsed;
mod key;
mod line;
mod notices;
mod supply;
mod unit;

#[cfg(test)]
mod tests;

pub use key::Key;
pub use line::{Line, LineLimits};
pub use notices::Notices;
pub use supply::{Supply, SupplyLimits};
pub use unit::{Cause, Condition, Unit, UnitLimits, UnitState};
