//! The map: how much of the ground it shows, and the page that it fills (190-01004-03 Rev. P,
//! sec. 8).

mod page;
mod range;

pub(crate) use page::MapLook;
pub use page::{MapTouch, MapUp};
pub use range::{MapRange, Zoom};
