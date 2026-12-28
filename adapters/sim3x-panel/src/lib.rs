//! The Sim3X panel in a window, whoever's window it is: the simulator's, over the outside
//! view, or the whole screen of a tablet beside it.
//!
//! [`Panel`] draws the display with its maps in its bezel and the autopilot's mode
//! controller above it, from the avionics it is shown. The fingers, the mouse and its wheel
//! come back as [`CrewAction`]s for whoever flies those avionics. To a panel on another
//! device go [`Published`] avionics, with the [`Ground`] around the aircraft: a host shows
//! them with a [`PanelLink`]. Its [`Storage`] is the unit's memory, and the card in its slot.

mod crew;
mod error;
#[cfg(not(target_arch = "wasm32"))]
mod link;
mod panel;
mod placement;
#[cfg(not(target_arch = "wasm32"))]
mod places;
mod remote;
#[cfg(not(target_arch = "wasm32"))]
mod storage;
#[cfg(test)]
mod tests;

pub use crew::{CrewAction, PicturePart};
pub use error::PanelError;
#[cfg(not(target_arch = "wasm32"))]
pub use link::{PanelLink, parts};
pub use panel::{Gpu, Panel, Shown};
pub use placement::{GlassSize, standard_margin_px};
#[cfg(not(target_arch = "wasm32"))]
pub use places::{navigation_data, unit_folder};
pub use remote::{Ground, PROTOCOL, Published, Received, Survey};
#[cfg(not(target_arch = "wasm32"))]
pub use storage::{
    DataLogError, MemoryFile, Storage, StorageError, asked_picture_blocking, pixels_blocking,
};
