//! Numbers from the keypad.

use sim3x_lines::Refused;

/// Whole numbers have at most five figures. Assumed: the figures show up to four.
const TOO_LARGE: u32 = 100_000;
/// Hours, minutes and seconds have two figures each.
const NO_TIME: u32 = 1_000_000;

/// A number that is being entered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberEntry {
    /// What was there before the first figure.
    before: Option<f64>,
    typed: Option<Typed>,
    /// The least whole number with too many figures.
    too_large: u32,
    /// How many figures can follow the point.
    places: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Typed {
    /// None once every figure is erased.
    whole: Option<u32>,
    part: Part,
}

/// What follows the point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    None,
    Point,
    /// So many figures, and the number that they are in a row.
    Figures(u32, u32),
}

impl NumberEntry {
    pub(crate) const fn new(before: Option<f64>) -> Self {
        Self {
            before,
            typed: None,
            too_large: TOO_LARGE,
            places: 1,
        }
    }

    /// One with so many figures at most before the point and after it.
    pub(crate) const fn limited(before: Option<f64>, [whole, places]: [u32; 2]) -> Self {
        Self {
            before,
            typed: None,
            too_large: 10_u32.pow(whole),
            places,
        }
    }

    /// Whether figures can follow a point.
    pub const fn has_point(&self) -> bool {
        self.places > 0
    }

    /// A time, with the figures of its hours, minutes and seconds in a row.
    pub(crate) const fn of_time(before: f64) -> Self {
        Self {
            too_large: NO_TIME,
            places: 0,
            ..Self::new(Some(before))
        }
    }

    /// The same with the hours and the minutes alone.
    pub(crate) const fn of_clock(before: f64) -> Self {
        Self::limited(Some(before), [4, 0])
    }

    /// The number that would be taken now.
    pub fn value(&self) -> Option<f64> {
        let Some(Typed { whole, part }) = self.typed else {
            return self.before;
        };
        let after = match part {
            Part::None | Part::Point => 0.0,
            Part::Figures(count, row) => f64::from(row) / f64::from(10_u32.pow(count)),
        };
        whole.map(|whole| f64::from(whole) + after)
    }

    /// Whether something was entered or erased: before that the whole number is highlighted.
    pub const fn is_changed(&self) -> bool {
        self.typed.is_some()
    }

    /// Another number is put there at once, as if it had been typed.
    pub(crate) fn fill(&mut self, value: f64) {
        let tenths = (value * 10.0 + 0.5) as u32;
        self.typed = Some(Typed {
            whole: Some(tenths / 10),
            part: match tenths % 10 {
                0 => Part::None,
                tenth => Part::Figures(1, tenth),
            },
        });
    }

    /// The first figure takes the place of the number before.
    pub(crate) fn digit(&mut self, digit: u8) -> Result<(), Refused> {
        if digit > 9 {
            return Err(Refused::ValueOutOfRange);
        }
        let typed = self.typed.unwrap_or(Typed {
            whole: None,
            part: Part::None,
        });
        let next = match typed.part {
            Part::None => {
                let whole = typed.whole.unwrap_or(0) * 10 + u32::from(digit);
                if whole >= self.too_large {
                    return Err(Refused::ValueOutOfRange);
                }
                Typed {
                    whole: Some(whole),
                    part: Part::None,
                }
            }
            Part::Point => Typed {
                part: Part::Figures(1, u32::from(digit)),
                ..typed
            },
            Part::Figures(count, row) if count < self.places => Typed {
                part: Part::Figures(count.saturating_add(1), row * 10 + u32::from(digit)),
                ..typed
            },
            Part::Figures(..) => return Err(Refused::ValueOutOfRange),
        };
        self.typed = Some(next);
        Ok(())
    }

    pub(crate) fn point(&mut self) -> Result<(), Refused> {
        let whole = self.typed.and_then(|typed| typed.whole);
        match self.typed.map_or(Part::None, |typed| typed.part) {
            Part::None => {
                self.typed = Some(Typed {
                    whole: Some(whole.unwrap_or(0)),
                    part: Part::Point,
                });
                Ok(())
            }
            Part::Point | Part::Figures(..) => Err(Refused::KeyInhibited),
        }
    }

    /// Takes the last sign back. A number that is still highlighted goes as a whole; that is
    /// assumed.
    pub(crate) fn erase(&mut self) {
        let next = match self.typed {
            Some(Typed {
                whole,
                part: Part::Figures(count, row),
            }) => Typed {
                whole,
                part: match count {
                    0 | 1 => Part::Point,
                    _ => Part::Figures(count.saturating_sub(1), row / 10),
                },
            },
            Some(Typed {
                whole,
                part: Part::Point,
            }) => Typed {
                whole,
                part: Part::None,
            },
            Some(Typed { whole, .. }) => Typed {
                whole: whole.filter(|whole| *whole > 9).map(|whole| whole / 10),
                part: Part::None,
            },
            None => Typed {
                whole: None,
                part: Part::None,
            },
        };
        self.typed = Some(next);
    }
}
