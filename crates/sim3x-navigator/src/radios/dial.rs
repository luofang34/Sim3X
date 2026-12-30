//! A frequency from the keypad.

use sim3x_lines::{ComSpacing, Refused};

use crate::frequency::{Frequency, Side};
use crate::radios::channels::{Ring, turned};

/// Figures of a frequency in kilohertz.
const FIGURES: u8 = 6;

/// A frequency that is being entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrequencyEntry {
    side: Side,
    spacing: ComSpacing,
    content: Content,
    is_changed: bool,
    is_doubtful: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Content {
    /// A whole frequency, highlighted.
    Whole(Option<Frequency>),
    /// Figures.
    Typed(Typed),
}

/// Figures as one number, and how many they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Typed {
    number: u32,
    count: u8,
}

impl FrequencyEntry {
    /// An entry for `side` that begins with `before`.
    pub(crate) const fn new(side: Side, before: Option<Frequency>, spacing: ComSpacing) -> Self {
        Self {
            side,
            spacing,
            content: Content::Whole(before),
            is_changed: false,
            is_doubtful: false,
        }
    }

    /// The radio it is for.
    pub const fn side(&self) -> Side {
        self.side
    }

    /// The frequency that would be taken now, which is the one that is shown (NTN-021). None
    /// once everything is erased.
    pub fn frequency(&self) -> Option<Frequency> {
        match self.content {
            Content::Whole(frequency) => frequency,
            Content::Typed(typed) => typed.lowest(self.side, self.spacing),
        }
    }

    /// Whether anything was entered.
    pub const fn is_changed(&self) -> bool {
        self.is_changed
    }

    /// How many figures of the frequency the crew has typed, the 1 before them with them if it
    /// was left out. None while a whole one stands there, which is highlighted (NTN-014).
    pub fn filled(&self) -> Option<usize> {
        match self.content {
            Content::Whole(Some(_)) => None,
            Content::Whole(None) => Some(0),
            Content::Typed(typed) => {
                let leads = typed.literal(self.side, self.spacing).is_none();
                Some(usize::from(typed.count) + usize::from(leads))
            }
        }
    }

    /// Whether a figure was typed that is not possible at its place. It is left out, and the
    /// crew is asked before the frequency is taken (NTN-022).
    pub const fn is_doubtful(&self) -> bool {
        self.is_doubtful
    }

    pub(crate) fn digit(&mut self, digit: u8) -> Result<(), Refused> {
        if digit > 9 {
            return Err(Refused::ValueOutOfRange);
        }
        let before = match self.content {
            Content::Whole(_) => Typed {
                number: 0,
                count: 0,
            },
            Content::Typed(typed) => typed,
        };
        let typed = Typed {
            number: before.number.saturating_mul(10) + u32::from(digit),
            count: before.count.saturating_add(1),
        };
        self.is_changed = true;
        if typed.lowest(self.side, self.spacing).is_some() {
            self.content = Content::Typed(typed);
        } else {
            self.is_doubtful = true;
        }
        Ok(())
    }

    /// Takes the last figure back, first one that was not possible. A frequency that is still
    /// highlighted goes as a whole; both are assumed.
    pub(crate) fn erase(&mut self) {
        self.is_changed = true;
        if self.is_doubtful {
            self.is_doubtful = false;
            return;
        }
        self.content = match self.content {
            Content::Typed(Typed { number, count }) if count > 1 => Content::Typed(Typed {
                number: number / 10,
                count: count.saturating_sub(1),
            }),
            Content::Typed(_) | Content::Whole(_) => Content::Whole(None),
        };
    }

    /// The knobs work here too, as the hint beside them says. An empty field begins at the
    /// lower end of the band; that is assumed.
    pub(crate) fn turn(&mut self, ring: Ring, clicks: i32) {
        let [first, _] = self.side.band();
        let from = self
            .frequency()
            .or_else(|| Frequency::tunable(self.side, first, self.spacing));
        let after = from.map(|from| turned(from, ring, clicks, self.spacing));
        self.content = Content::Whole(after);
        self.is_changed = true;
        self.is_doubtful = false;
    }
}

impl Typed {
    /// The lowest frequency that begins with these figures: what is not typed yet counts as
    /// zeros. The leading 1 may have been left out (NTN-020).
    fn lowest(self, side: Side, spacing: ComSpacing) -> Option<Frequency> {
        self.literal(side, spacing)
            .or_else(|| self.with_leading_one().with_zeros(side, spacing))
    }

    /// The same with no figure left out before them.
    fn literal(self, side: Side, spacing: ComSpacing) -> Option<Frequency> {
        (self.number.checked_ilog10() == Some(u32::from(self.count) - 1))
            .then(|| self.with_zeros(side, spacing))
            .flatten()
    }

    const fn with_leading_one(self) -> Self {
        Self {
            number: self.number + 10_u32.saturating_pow(self.count as u32),
            count: self.count + 1,
        }
    }

    fn with_zeros(self, side: Side, spacing: ComSpacing) -> Option<Frequency> {
        let missing = FIGURES.checked_sub(self.count)?;
        let range = 10_u32.saturating_pow(u32::from(missing));
        let [first, _] = side.band();
        let from = self.number.saturating_mul(range);
        let to = from.saturating_add(range - 1);
        (from.max(first)..=to)
            .step_by(if missing == 0 { 1 } else { 5 })
            .find_map(|khz| Frequency::tunable(side, khz, spacing))
    }
}
