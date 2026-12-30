//! The pictures on the screens of the units beside the display.
//!
//! A unit says what stands on its screen as values with their meaning; [`UnitFaces`] draws them
//! as a [`UnitFrame`](sim_glass::UnitFrame), with the painter and the letters of the display. It
//! holds nothing of a unit: the same values are the same picture, and a unit that says nothing has
//! none.
//!
//! The screens are as large as aircraft have them: [`SECOND_RADIO`], [`TRANSPONDER`],
//! [`NAVIGATOR`] and [`STANDBY`]. Where a unit lays its screen out in units of its own, the picture has them in the
//! middle of the screen at one pixel each.
//!
//! The screen of the navigator is touched: [`NavigatorFingers`] tells what fingers do there, by the
//! same table that the picture is drawn from.
//!
//! Places come from the layout a unit has, or from the figures of its guide, by section. Where a
//! comment says "assumed", no document that was searched settles the point.

mod faces;
mod navigator;
mod second_radio;
mod standby;
#[cfg(test)]
mod tests;
mod transponder;

pub use faces::UnitFaces;
pub use navigator::{MapSight, NavigatorFingers, Nearby, OnMap, SCREEN as NAVIGATOR};
pub use second_radio::SCREEN as SECOND_RADIO;
pub use standby::SCREEN as STANDBY;
pub use transponder::SCREEN as TRANSPONDER;
