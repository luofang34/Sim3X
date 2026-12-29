//! The transponder as a unit of its own, beside the display.
//!
//! [`Transponder`] is the whole unit in one value: a copy goes on as the original does. Its
//! owner works its keys and brings the display's requests with [`Transponder::work`], and tells
//! it with [`Transponder::step`] what its lines carry and how much time has gone by. It has no
//! other source: it reads no clock, and what nobody tells it is missing and never zero.
//!
//! What comes out is
//! - on the lines to the display, [`Transponder::state`] and [`Transponder::data_link`],
//! - on the air, [`Transponder::answer`], [`Transponder::squitters`] and
//!   [`Transponder::broadcast`],
//! - on its own screen, [`Transponder::screen`], as values and not as a picture.
//!
//! Identifiers such as `XPW-001` name the requirements this follows. Where a comment says
//! "assumed", no document that was searched settles the point.
//!
//! The pages at the right of the screen follow 190-01499-00 Rev. H, sections 3 and 7.2.
//!
//! Not in it yet: the start screen, every failure of the unit itself and of its receivers, the
//! voice that the altitude monitor can have, and a line for the temperature, without which the
//! page of the outside air has dashes.
#![no_std]

mod answer;
mod entry;
mod flight;
mod inputs;
mod key;
mod memory;
mod message;
mod monitor;
mod page;
mod paging;
mod screen;
mod setup;
mod sign_entry;
mod time_entry;
mod timer;
mod transponder;

#[cfg(test)]
mod tests;

pub use answer::{Answer, Broadcast, BroadcastAltitude, Interrogation, Operation};
pub use flight::{FlightLimits, FlightSigns, Place};
pub use inputs::Inputs;
pub use key::{Key, Order};
pub use memory::{Memory, PageMemory};
pub use message::Message;
pub use monitor::MonitorLimits;
pub use screen::{Figures, Fix, FlightIdChoice, Level, Page, Screen, Watch};
pub use setup::{Limits, PageSetup, Setup};
pub use transponder::Transponder;
