//! Short words, kept in place.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sim3x_lines::{Refused, StationIdent, read_text};

/// Up to `N` visible ASCII signs, with blanks between them. The places behind the last are
/// zero, so that equal words are equal values.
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

    /// The words `text`.
    ///
    /// # Errors
    ///
    /// Returns [`Refused::ValueOutOfRange`] if there are too many signs or any other one.
    pub fn new(text: &str) -> Result<Self, Refused> {
        let mut signs = [0; N];
        let count = text.len();
        let places = signs.get_mut(..count).ok_or(Refused::ValueOutOfRange)?;
        let is_known = |sign: u8| sign == b' ' || sign.is_ascii_graphic();
        if !text.bytes().all(is_known) {
            return Err(Refused::ValueOutOfRange);
        }
        places.copy_from_slice(text.as_bytes());
        Ok(Self { signs, count })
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

    /// The same words with room for more.
    pub(crate) fn widened<const M: usize>(&self) -> Text<M> {
        Text::of(self.as_str().bytes())
    }

    /// `signs` without the blanks at both ends. One that cannot be written is left out.
    pub(crate) fn trimmed(signs: &[u8; N]) -> Self {
        Self::of(signs.trim_ascii().iter().copied().filter(u8::is_ascii))
    }

    /// As many of `signs` as there is room for.
    fn of(signs: impl Iterator<Item = u8>) -> Self {
        let mut text = Self::EMPTY;
        for (place, sign) in text.signs.iter_mut().zip(signs) {
            *place = sign;
            text.count = text.count.saturating_add(1);
        }
        text
    }
}

/// Signs of what stands under a frequency: the name of a station, a blank, its service, and a
/// sign that there are others.
pub const LABEL: usize = 18;

/// How `service` of `station` is written under a frequency. `has_others`: more than this one
/// has the frequency (190-02766-02, "Reverse Frequency Look-up").
pub fn label(station: StationIdent, service: Text<8>, has_others: bool) -> Text<LABEL> {
    let blank = (!service.is_empty()).then_some(b' ');
    let name = station.as_str().bytes().chain(blank);
    let more = has_others.then_some(b'+');
    Text::of(name.chain(service.as_str().bytes()).chain(more))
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
