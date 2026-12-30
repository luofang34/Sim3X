//! Numbers from the keypad.

use sim3x_lines::Refused;

/// The places of a direction, and of the miles along a track (fig. 4-16 and 5-2).
pub(crate) const COURSE_PLACES: [u32; 2] = [3, 0];

/// A number that is being entered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberEntry {
    /// What was there before the first figure.
    before: Option<f64>,
    typed: Option<Typed>,
    places: [u32; 2],
    is_time: bool,
}

/// What the crew entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Typed {
    whole: u32,
    /// How many figures `whole` is made of, a zero before it with them.
    count: u32,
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

impl Typed {
    const NOTHING: Self = Self {
        whole: 0,
        count: 0,
        part: Part::None,
    };
}

impl NumberEntry {
    /// One with so many `places` at most before the point and after it.
    pub(crate) const fn new(before: Option<f64>, places: [u32; 2]) -> Self {
        Self {
            before,
            typed: None,
            places,
            is_time: false,
        }
    }

    /// The figures of a time in a row, two for each of its parts: of hours, minutes and seconds,
    /// or of two of them.
    pub(crate) const fn of_time(before: Option<f64>, parts: u32) -> Self {
        Self {
            is_time: true,
            ..Self::new(before, [parts * 2, 0])
        }
    }

    /// How many figures it has room for before the point, and after it.
    pub const fn places(&self) -> [u32; 2] {
        self.places
    }

    /// Whether figures can follow a point.
    pub const fn has_point(&self) -> bool {
        let [_, after] = self.places;
        after > 0
    }

    /// Whether it is a time, whose places stand in pairs.
    pub const fn is_time(&self) -> bool {
        self.is_time
    }

    /// How many of its places the crew has filled, before the point and after it. None while the
    /// number that was there before waits as a whole to be replaced. Nought is no such number, but
    /// for a time (fig. 4-16; that it is so on the other keypads is assumed).
    pub fn filled(&self) -> Option<[u32; 2]> {
        match (self.typed, self.before) {
            (None, Some(before)) if before > 0.0 || self.is_time => None,
            (None, _) => Some([0; 2]),
            (Some(Typed { count, part, .. }), _) => Some(match part {
                Part::None | Part::Point => [count, 0],
                Part::Figures(after, _) => [count, after],
            }),
        }
    }

    /// The number that would be taken now.
    pub fn value(&self) -> Option<f64> {
        let Some(Typed { whole, count, part }) = self.typed else {
            return self.before;
        };
        let after = match part {
            Part::None if count == 0 => return None,
            Part::None | Part::Point => 0.0,
            Part::Figures(count, row) => f64::from(row) / f64::from(10_u32.pow(count)),
        };
        Some(f64::from(whole) + after)
    }

    /// Whether something was entered or erased.
    pub const fn is_changed(&self) -> bool {
        self.typed.is_some()
    }

    /// Another number is put there at once, as if it had been typed.
    pub(crate) fn fill(&mut self, value: f64) {
        let [_, after] = self.places;
        let one = 10_u32.pow(after);
        let row = (value * f64::from(one) + 0.5) as u32;
        let whole = row / one;
        self.typed = Some(Typed {
            whole,
            count: whole.checked_ilog10().unwrap_or(0) + 1,
            part: match row % one {
                0 => Part::None,
                part => Part::Figures(after, part),
            },
        });
    }

    /// The first figure takes the place of the number before.
    pub(crate) fn digit(&mut self, digit: u8) -> Result<(), Refused> {
        if digit > 9 {
            return Err(Refused::ValueOutOfRange);
        }
        let [before, after] = self.places;
        let typed = self.typed.unwrap_or(Typed::NOTHING);
        let digit = u32::from(digit);
        let next = match typed.part {
            Part::None => {
                let whole = typed.whole * 10 + digit;
                if whole >= 10_u32.pow(before) {
                    return Err(Refused::ValueOutOfRange);
                }
                Typed {
                    whole,
                    // More zeros than there are places change nothing.
                    count: before.min(typed.count + 1),
                    part: Part::None,
                }
            }
            Part::Point => Typed {
                part: Part::Figures(1, digit),
                ..typed
            },
            Part::Figures(count, row) if count < after => Typed {
                part: Part::Figures(count.saturating_add(1), row * 10 + digit),
                ..typed
            },
            Part::Figures(..) => return Err(Refused::ValueOutOfRange),
        };
        self.typed = Some(next);
        Ok(())
    }

    pub(crate) fn point(&mut self) -> Result<(), Refused> {
        let typed = self.typed.unwrap_or(Typed::NOTHING);
        if !self.has_point() || typed.part != Part::None {
            return Err(Refused::KeyInhibited);
        }
        self.typed = Some(Typed {
            part: Part::Point,
            ..typed
        });
        Ok(())
    }

    /// Takes the last sign back. A number that was there before goes as a whole; that is assumed.
    pub(crate) fn erase(&mut self) {
        let typed = self.typed.unwrap_or(Typed::NOTHING);
        self.typed = Some(match typed.part {
            Part::Figures(count, row) => Typed {
                part: match count {
                    0 | 1 => Part::Point,
                    _ => Part::Figures(count.saturating_sub(1), row / 10),
                },
                ..typed
            },
            Part::Point => Typed {
                part: Part::None,
                ..typed
            },
            Part::None => Typed {
                whole: typed.whole / 10,
                count: typed.count.saturating_sub(1),
                part: Part::None,
            },
        });
    }
}
