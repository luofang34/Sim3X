//! The faces a panel letters in, and the face slots that name them in a scene.

use indicate_instrument_glyphs::typeface::{Face, FaceTable, TextStyle, Typeface, TypefaceError};
use indicate_instrument_scene::FaceSlot;

use crate::GlassError;
use crate::rims::{self, CONDENSED};

static BOLD: &[u8] = include_bytes!("../assets/faces/b612-bold.idtf");
static REGULAR: &[u8] = include_bytes!("../assets/faces/b612-regular.idtf");
static FLIGHT: &[u8] = include_bytes!("../assets/faces/sim-flight.idtf");

/// The stroke of [`FaceId::FlightBold`] and that of [`FaceId::FlightEdge`], of the cap height.
const BOLD_PEN: f32 = 0.17;
const EDGE_PEN: f32 = 0.33;

/// A face a panel letters in. Its discriminant is its slot in a scene.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FaceId {
    /// Labels, buttons and pages.
    Bold = 1,
    /// Running text.
    Regular = 2,
    /// Flight instrument numerals and annunciations: a constant-width stroke.
    Flight = 3,
    /// [`Self::Bold`] narrowed, for tables and long names.
    Condensed = 4,
    /// [`Self::Flight`] with a heavier stroke, for what stands on the sky and the ground
    /// without a plate.
    FlightBold = 5,
    /// [`Self::FlightBold`] with a stroke that reaches past it all round: its edge.
    FlightEdge = 6,
}

impl FaceId {
    /// The slot that names this face in a scene.
    #[must_use]
    pub const fn slot(self) -> FaceSlot {
        FaceSlot(self as u8)
    }

    /// The face that letters the edge of this one, if it has one.
    #[must_use]
    pub const fn edge(self) -> Option<Self> {
        match self {
            Self::FlightBold => Some(Self::FlightEdge),
            _ => None,
        }
    }
}

/// The faces, read once and bound to their slots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Faces {
    slots: [Face<'static>; rims::SLOTS],
}

impl Faces {
    /// The smallest cap height, pixels, at which [`FaceId::Flight`] keeps a 5 from an S and
    /// an 8 from a B. Nothing letters it smaller.
    pub const SMALLEST_FLIGHT: f32 = crate::FlightCaps::FINE;

    /// Reads the embedded faces and checks their hashes.
    pub fn load() -> Result<Self, GlassError> {
        let bold = Typeface::parse(BOLD)?;
        let flight = Typeface::parse(FLIGHT)?;
        let condensed = TextStyle {
            condense: CONDENSED,
            ..TextStyle::REGULAR
        };
        let stroke = |pen: f32| TextStyle {
            pen: Some(pen),
            ..TextStyle::REGULAR
        };
        let letters = [
            Face::Reference,
            Face::typeface(bold, TextStyle::REGULAR)?,
            Face::typeface(Typeface::parse(REGULAR)?, TextStyle::REGULAR)?,
            Face::typeface(flight, TextStyle::REGULAR)?,
            Face::typeface(bold, condensed)?,
            Face::typeface(flight, stroke(BOLD_PEN))?,
            Face::typeface(flight, stroke(EDGE_PEN))?,
        ];
        let mut slots = [Face::Reference; rims::SLOTS];
        for (slot, face) in slots.iter_mut().zip(letters) {
            *slot = face;
        }
        rims::load(&mut slots)?;
        Ok(Self { slots })
    }

    /// The slot table a backend draws a panel's scenes with.
    #[must_use]
    pub const fn table(&self) -> FaceTable<'_> {
        FaceTable::new(&self.slots)
    }

    /// The advance width of `text` at the cap height `size`.
    pub fn width(&self, face: FaceId, size: f32, text: &str) -> Result<f32, TypefaceError> {
        self.table().face(face as u8).advance_width(size, text)
    }

    /// Whether `face` can letter `ch`.
    #[must_use]
    pub fn has(&self, face: FaceId, ch: char) -> bool {
        let mut buffer = [0_u8; 4];
        self.width(face, 1.0, ch.encode_utf8(&mut buffer)).is_ok()
    }
}

#[cfg(test)]
mod tests;
