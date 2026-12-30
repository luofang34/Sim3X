//! The units beside the display, put together with it.
//!
//! A [`Stack`] has those units that an aircraft is [fitted](Fitting) with, each with a supply of
//! its own. What such a unit is tuned to or set to is its own, and the display has what it last
//! heard of it: a step of the avionics that is lent the stack brings that up to date, and a
//! command to a unit goes to the unit. What an aircraft has no unit for stays as the display has
//! it within itself, so one can be taken without the others.
//!
//! A host steps the stack before the avionics, with what the sensors gave in that step:
//!
//! 1. The receivers listen where [`Stack::listening`] says.
//! 2. [`Stack::step`] gives the units what reaches them, and writes into the readings what they
//!    say of themselves. One that says nothing is one the display does not hear.
//! 3. [`sim3x_avionics::Suite::step_with`] is lent the stack, as is every command.
//!
//! It reads no clock and is a plain value: a copy goes on as the original does.
#![no_std]

extern crate alloc;

pub mod aircraft;
mod broken;
mod fitting;
mod heard;
mod light;
mod listening;
mod navigator;
mod plan;
mod preview;
mod procedures;
mod second_radio;
mod settings;
mod stack;
mod standby;
mod stations;
mod stuck;
mod transponder;

#[cfg(test)]
extern crate std;
#[cfg(test)]
mod tests;

pub use fitting::{Feeds, Fitting, Kept, ToNavigator, ToSecondRadio, ToStandby, Told};
pub use listening::Listening;
pub use plan::PlanOnMap;
pub use stack::Stack;
pub use stations::{Area, MapRules, SecondStations, Stations};
