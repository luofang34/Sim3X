//! What the display and the units beside it say to each other.
//!
//! [`UnitId`] names the units for good, and [`SupplyInput`] is what a host tells of a supply.
//! What stands on a line is a plain value that its sender has filled in: a [`RadioState`], a
//! [`TransponderState`], a [`DataLinkState`] or a [`PositionReport`]. What one unit asks of
//! another is a [`RadioRequest`], and the answer may be a reason why not, [`Refused`].
//!
//! Three rules hold for all of them:
//! - What a sender may not know is an `Option`, and none is never zero. The other fields are
//!   what a unit always knows of itself while it speaks at all.
//! - A unit that is not heard has no fault that says so: there is then no value at all, and
//!   whoever listens judges the line.
//! - A value that cannot exist, such as a frequency outside the band or a number that is not
//!   finite, is refused where somebody tries to make it. Only the volts of a supply are taken
//!   as they come, since the supply judges them.
//!
//! These are the values inside one program, and their form for a wire is not fixed. What a unit
//! keeps without power can be written into a file as well, and is refused as it is read if it
//! cannot exist.
#![no_std]

mod channel;
mod file;
mod id;
mod letters;
mod position;
mod quantity;
mod radio;
mod receivers;
mod refused;
mod request;
mod supply;
mod transponder;

#[cfg(test)]
mod tests;

pub use channel::{ComChannel, NavChannel};
pub use file::read_text;
pub use id::UnitId;
pub use letters::{FlightId, StationIdent};
pub use position::{PositionKind, PositionReport};
pub use quantity::{
    Accuracy, Direction, GroundSpeed, Height, Latitude, Longitude, Miles, Offset, PressureAltitude,
    Seconds, SlopeOffset, Volume,
};
pub use radio::{
    ComFault, ComSpacing, ComState, Guidance, NavFault, NavSignal, NavState, RadioState, StuckKey,
};
pub use receivers::{DataLinkState, Passes, ReceiverState};
pub use refused::Refused;
pub use request::{ComRequest, NavRequest, Radio, RadioRequest, TransponderRequest};
pub use supply::SupplyInput;
pub use transponder::{Code, ToTransponder, TransponderFault, TransponderMode, TransponderState};
