//! The rims of the letters: the same letters grown all round, to be drawn beneath them.
//!
//! A letter drawn in eight directions round itself makes a rim as well, at eight times what
//! the letter costs. A rim that is a face of its own costs a fraction of its letter. The
//! letters that stand on rims are the face's own in fewer pieces: a map has thousands of
//! them, too small to show the difference.

use indicate_instrument_glyphs::typeface::{Face, TextStyle, Typeface};
use indicate_instrument_scene::FaceSlot;

use crate::{FaceId, GlassError};

#[cfg(test)]
mod tests;

/// How wide the rims are, of the height of a capital. Each is a fifth wider than the one
/// before it, so one of them is within a tenth of any width between.
pub const RIMS: [f32; 10] = [
    0.06, 0.071, 0.084, 0.1, 0.119, 0.142, 0.169, 0.201, 0.239, 0.284,
];

/// How much the condensed faces are narrowed.
pub const CONDENSED: f32 = 0.82;

/// The first slot of the rims, with room before it for more faces.
pub(crate) const FIRST: usize = 16;
/// The slots of the letters that stand on the rims.
const LEAN: usize = FIRST + 2 * RIMS.len();
/// The slots of the letters and the rims.
pub(crate) const SLOTS: usize = LEAN + 2;

static LEAN_BOLD: &[u8] = include_bytes!("../assets/faces/rims/b612-bold-lean.idtf");

static BOLD: [&[u8]; RIMS.len()] = [
    include_bytes!("../assets/faces/rims/b612-bold-rim-060.idtf"),
    include_bytes!("../assets/faces/rims/b612-bold-rim-071.idtf"),
    include_bytes!("../assets/faces/rims/b612-bold-rim-084.idtf"),
    include_bytes!("../assets/faces/rims/b612-bold-rim-100.idtf"),
    include_bytes!("../assets/faces/rims/b612-bold-rim-119.idtf"),
    include_bytes!("../assets/faces/rims/b612-bold-rim-142.idtf"),
    include_bytes!("../assets/faces/rims/b612-bold-rim-169.idtf"),
    include_bytes!("../assets/faces/rims/b612-bold-rim-201.idtf"),
    include_bytes!("../assets/faces/rims/b612-bold-rim-239.idtf"),
    include_bytes!("../assets/faces/rims/b612-bold-rim-284.idtf"),
];
static CONDENSED_BOLD: [&[u8]; RIMS.len()] = [
    include_bytes!("../assets/faces/rims/b612-condensed-rim-060.idtf"),
    include_bytes!("../assets/faces/rims/b612-condensed-rim-071.idtf"),
    include_bytes!("../assets/faces/rims/b612-condensed-rim-084.idtf"),
    include_bytes!("../assets/faces/rims/b612-condensed-rim-100.idtf"),
    include_bytes!("../assets/faces/rims/b612-condensed-rim-119.idtf"),
    include_bytes!("../assets/faces/rims/b612-condensed-rim-142.idtf"),
    include_bytes!("../assets/faces/rims/b612-condensed-rim-169.idtf"),
    include_bytes!("../assets/faces/rims/b612-condensed-rim-201.idtf"),
    include_bytes!("../assets/faces/rims/b612-condensed-rim-239.idtf"),
    include_bytes!("../assets/faces/rims/b612-condensed-rim-284.idtf"),
];

/// Whether what is lettered in this slot is a rim, and not words of its own: the same words
/// follow it.
#[must_use]
pub fn is_rim(slot: FaceSlot) -> bool {
    (FIRST..LEAN).contains(&usize::from(slot.0))
}

/// Puts the rims in their slots.
pub(crate) fn load(slots: &mut [Face<'static>; SLOTS]) -> Result<(), GlassError> {
    let condensed = TextStyle {
        condense: CONDENSED,
        ..TextStyle::REGULAR
    };
    let bold = BOLD.iter().map(|bytes| (bytes, TextStyle::REGULAR));
    let rims = bold.chain(CONDENSED_BOLD.iter().map(|bytes| (bytes, condensed)));
    let lean = [(&LEAN_BOLD, TextStyle::REGULAR), (&LEAN_BOLD, condensed)];
    let rims = rims.chain(lean);
    for (slot, (bytes, style)) in slots.iter_mut().skip(FIRST).zip(rims) {
        *slot = Face::typeface(Typeface::parse(bytes)?, style)?;
    }
    Ok(())
}

impl FaceId {
    /// The face that `slot` letters in, on a rim or without one. The rims themselves are no
    /// face.
    #[must_use]
    pub fn in_slot(slot: FaceSlot) -> Option<Self> {
        let at = usize::from(slot.0);
        if at == LEAN {
            return Some(Self::Bold);
        } else if at == LEAN + 1 {
            return Some(Self::Condensed);
        }
        let faces = [
            Self::Bold,
            Self::Regular,
            Self::Flight,
            Self::Condensed,
            Self::FlightBold,
            Self::FlightEdge,
        ];
        faces.into_iter().find(|face| face.slot() == slot)
    }

    /// The slot of the rim of this face that is nearest to `share` of the height of its
    /// capitals wide, and that of the letters to stand on it. Only the faces that names on a
    /// map are lettered in have rims.
    pub(crate) fn rim(self, share: f32) -> Option<[FaceSlot; 2]> {
        let (first, letters) = match self {
            Self::Bold => (FIRST, LEAN),
            Self::Condensed => (FIRST + RIMS.len(), LEAN + 1),
            Self::Regular | Self::Flight | Self::FlightBold | Self::FlightEdge => return None,
        };
        let off = |width: &f32| (width / share).ln().abs();
        let nearest = RIMS.iter().enumerate();
        let nearest = nearest.min_by(|(_, a), (_, b)| off(a).total_cmp(&off(b)));
        let (step, _) = nearest?;
        let slot = |slot: usize| u8::try_from(slot).ok().map(FaceSlot);
        Some([slot(first + step)?, slot(letters)?])
    }
}
