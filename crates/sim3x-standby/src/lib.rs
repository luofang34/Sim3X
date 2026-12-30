//! The standby display as a unit of its own, beside the display.
//!
//! [`StandbyDisplay`] is the whole unit in one value: a copy goes on as the original does. Its
//! owner tells it with [`StandbyDisplay::step`] what its sensors measure, whether the bus feeds it
//! and how its key and its knob stand, and turns the knob with [`StandbyDisplay::turn`]. It has no
//! other source: it reads no clock, and what nobody tells it is missing and never zero.
//!
//! What stands on its screen comes out as [`StandbyDisplay::view`], as values and not as a picture.
//! While that is there the display hears it too, and has the same altimeter setting and the same
//! selected heading and altitude: either of them sets it for both (190-01115-01 Rev. BA, sec.
//! 2.1.1.24).
//!
//! It has a battery, so it goes on when the bus is dead, and is put out by its key. What it does
//! follows 190-01112-12 Rev. M, by section. Where a comment says "assumed", no document that was
//! searched settles the point.
//!
//! Not in it yet: the setup menu (sec. 1.5.1), vertical deviation indicators on the HSI page
//! (sec. 2.3.2 to 2.3.4), course/OBS editing from the standby knob (sec. 2.3.5), and autopilot
//! mode annunciations.
#![no_std]

mod alignment;
mod battery;
mod bugs;
mod hands;
mod inputs;
mod message;
mod nav;
mod setup;
mod standby;
mod trend;
mod view;
mod window;

#[cfg(test)]
mod tests;

pub use battery::BatteryView;
pub use bugs::AltitudeBug;
pub use inputs::{Air, Attitude, Ground, Heading, Inputs};
pub use message::Message;
pub use nav::{BearingKind, BearingPointer, Nav, NavKind, ToFrom, Wind};
pub use setup::{BatteryShown, Limits, REFERENCES, Reference, Setup, Speeds};
pub use standby::{Memory, StandbyDisplay};
pub use view::{AirView, Horizon, View};
pub use window::{LightLevel, MenuItem, Page, Window};
