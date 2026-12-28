//! The standby display as a unit of its own, beside the display.
//!
//! [`StandbyDisplay`] is the whole unit in one value: a copy goes on as the original does. Its
//! owner tells it with [`StandbyDisplay::step`] what its sensors measure, whether the bus feeds it
//! and how its key stands, and turns its knob with [`StandbyDisplay::turn`]. It has no other
//! source: it reads no clock, and what nobody tells it is missing and never zero.
//!
//! What stands on its screen comes out as [`StandbyDisplay::view`], as values and not as a picture.
//! While that is there the display hears it too.
//!
//! It has a battery, so it goes on when the bus is dead, and is put out by its key. What it does
//! follows 190-01112-12 Rev. M, by section. Where a comment says "assumed", no document that was
//! searched settles the point.
//!
//! Not in it yet: the menu and what is set there, the page of the compass, the page for the
//! backlight, messages, and all that comes from an autopilot or from navigation.
#![no_std]

mod alignment;
mod battery;
mod inputs;
mod setup;
mod standby;
mod trend;
mod view;

#[cfg(test)]
mod tests;

pub use battery::BatteryView;
pub use inputs::{Air, Attitude, Ground, Heading, Inputs};
pub use setup::{BatteryShown, Limits, REFERENCES, Reference, Setup, Speeds};
pub use standby::{Memory, StandbyDisplay};
pub use view::{AirView, Horizon, View};
