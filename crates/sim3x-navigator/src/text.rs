//! Short names, kept in place.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sim3x_lines::{Refused, read_text};

/// Up to `N` visible ASCII signs, with blanks between them. The places behind the last are
/// zero, so that equal names are equal values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Text<const N: usize> {
    signs: [u8; N],
    count: usize,
}

impl<const N: usize> Text<N> {
    /// No signs at all.
    pub const EMPTY: Self = Self {
        signs: [0; N],
        count: 0,
    };

    /// The name `text`.
    ///
    /// # Errors
    ///
    /// Returns [`Refused::ValueOutOfRange`] if it is too long or has any other sign.
    pub fn new(text: &str) -> Result<Self, Refused> {
        let mut signs = [0; N];
        let count = text.len();
        let places = signs.get_mut(..count).ok_or(Refused::ValueOutOfRange)?;
        if !text
            .bytes()
            .all(|sign| sign == b' ' || sign.is_ascii_graphic())
        {
            return Err(Refused::ValueOutOfRange);
        }
        places.copy_from_slice(text.as_bytes());
        Ok(Self { signs, count })
    }

    /// It with one more sign.
    pub(crate) fn with(self, sign: u8) -> Result<Self, Refused> {
        let mut longer = self;
        let place = longer.signs.get_mut(self.count);
        *place.ok_or(Refused::ValueOutOfRange)? = sign;
        longer.count = self.count.saturating_add(1);
        Ok(longer)
    }

    /// It without its last sign.
    pub(crate) fn without_last(self) -> Self {
        let mut shorter = self;
        shorter.count = self.count.saturating_sub(1);
        if let Some(place) = shorter.signs.get_mut(shorter.count) {
            *place = 0;
        }
        shorter
    }

    /// Its signs.
    pub fn as_str(&self) -> &str {
        let signs = self.signs.get(..self.count).unwrap_or_default();
        str::from_utf8(signs).unwrap_or_default()
    }

    /// Whether it has none.
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// In a file it stands as a text, and is refused there as anywhere.
impl<const N: usize> Serialize for Text<N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de, const N: usize> Deserialize<'de> for Text<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        read_text(deserializer, Self::new)
    }
}
