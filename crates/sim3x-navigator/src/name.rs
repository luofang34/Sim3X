//! A name from the keyboard.

use sim3x_lines::Refused;

use crate::text::Text;

/// Places of the name of an own frequency. Assumed, after the width of the field in the figure.
pub const NAME_PLACES: usize = 8;

/// A name that is being entered, of up to `N` signs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameEntry<const N: usize = NAME_PLACES> {
    text: Text<N>,
    is_changed: bool,
}

impl<const N: usize> NameEntry<N> {
    pub(crate) const fn new(before: Text<N>) -> Self {
        Self {
            text: before,
            is_changed: false,
        }
    }

    /// The name as it stands now.
    pub const fn text(&self) -> Text<N> {
        self.text
    }

    /// Whether anything was entered. Before that the whole name is highlighted.
    pub const fn is_changed(&self) -> bool {
        self.is_changed
    }

    /// The first sign takes the place of the name before. The keyboard has capitals, figures
    /// and the blank.
    pub(crate) fn sign(&mut self, sign: char) -> Result<(), Refused> {
        let is_known = sign.is_ascii_uppercase() || sign.is_ascii_digit() || sign == ' ';
        if !is_known {
            return Err(Refused::ValueOutOfRange);
        }
        let before = if self.is_changed {
            self.text
        } else {
            Text::EMPTY
        };
        self.text = before.with(sign as u8)?;
        self.is_changed = true;
        Ok(())
    }

    /// Takes the last sign back, or the whole name while it is highlighted.
    pub(crate) fn erase(&mut self) {
        self.text = if self.is_changed {
            self.text.without_last()
        } else {
            Text::EMPTY
        };
        self.is_changed = true;
    }
}
