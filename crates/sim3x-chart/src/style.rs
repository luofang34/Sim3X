//! The lettering of a map.

use sim_glass::{FaceId, Rgba8, Text};

/// Identifiers and plates.
pub(crate) const fn bold(size: f32, colour: Rgba8) -> Text {
    Text::new(FaceId::Bold, size, colour)
}

/// Names.
pub(crate) const fn plain(size: f32, colour: Rgba8) -> Text {
    Text::new(FaceId::Regular, size, colour)
}

/// What must fit narrow places.
pub(crate) const fn narrow(size: f32, colour: Rgba8) -> Text {
    Text::new(FaceId::Condensed, size, colour)
}
