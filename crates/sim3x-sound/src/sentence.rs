//! Sentences with figures in them, put together from words that are ready.

#[cfg(test)]
mod tests;

use sim3x_avionics::suite::alerts::{Away, Sound, WhereTo};

/// A piece of a sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Piece {
    /// "Maneuver and land."
    ManeuverAndLand,
    /// "Airport."
    Airport,
    /// "O'clock."
    OClock,
    /// "Mile."
    Mile,
    /// "Miles."
    Miles,
    /// "And a half."
    AndAHalf,
    /// "More than."
    MoreThan,
    /// "Less than."
    LessThan,
    /// A number up to twenty, or thirty.
    Number(u8),
    /// The pause of a comma.
    Comma,
}

/// Seconds of a comma.
pub(crate) const COMMA_S: f64 = 0.17;

/// The pieces that are no numbers, in the order they are kept in.
const WORDS: [Piece; 8] = [
    Piece::ManeuverAndLand,
    Piece::Airport,
    Piece::OClock,
    Piece::Mile,
    Piece::Miles,
    Piece::AndAHalf,
    Piece::MoreThan,
    Piece::LessThan,
];

/// Every piece that has to be made.
pub(crate) fn pieces() -> impl Iterator<Item = Piece> {
    let numbers = (1..=20).chain([30]);
    WORDS.into_iter().chain(numbers.map(Piece::Number))
}

impl Piece {
    /// Where it is among [`pieces`]; a comma is not.
    pub(crate) const fn place(self) -> Option<usize> {
        Some(match self {
            Self::ManeuverAndLand => 0,
            Self::Airport => 1,
            Self::OClock => 2,
            Self::Mile => 3,
            Self::Miles => 4,
            Self::AndAHalf => 5,
            Self::MoreThan => 6,
            Self::LessThan => 7,
            Self::Number(number @ 1..=20) => 7 + number as usize,
            Self::Number(_) => 28,
            Self::Comma => return None,
        })
    }
}

/// A sentence, whose empty places are left out.
pub(crate) type Sentence = [Option<Piece>; 12];

/// The pieces of `sound`; none of one that is said or sounded as a whole.
pub(crate) fn sentence(sound: Sound) -> Option<Sentence> {
    let (first, to) = match sound {
        Sound::Land(to) => (Some(Piece::ManeuverAndLand), to),
        Sound::AirportAt(to) => (None, to),
        _ => return None,
    };
    let WhereTo { hour, away } = to;
    let (than, halves) = match away {
        Away::Nearer => (Some(Piece::LessThan), 2),
        Away::HalfMiles(halves) => (None, halves.clamp(2, 60)),
        Away::Farther => (Some(Piece::MoreThan), 60),
    };
    let miles = halves / 2;
    let [tens, ones] = match miles {
        0..=20 | 30 => [None, Some(miles)],
        _ => [Some(20), Some(miles % 10)],
    };
    let half = (!halves.is_multiple_of(2)).then_some(Piece::AndAHalf);
    let unit = if halves == 2 {
        Piece::Mile
    } else {
        Piece::Miles
    };
    Some([
        first,
        first.map(|_| Piece::Comma),
        Some(Piece::Airport),
        Some(Piece::Comma),
        Some(Piece::Number(hour.clamp(1, 12))),
        Some(Piece::OClock),
        Some(Piece::Comma),
        than,
        tens.map(Piece::Number),
        ones.map(Piece::Number),
        half,
        Some(unit),
    ])
}
