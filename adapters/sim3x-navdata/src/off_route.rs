//! The published off-route altitudes: for each square of one degree one that clears the
//! ground and the obstacles in it.
//!
//! The ARINC 424 text of the procedures has them, thirty squares from west to east in a
//! record. Where nobody has published one it says `UNK`.

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use crate::procedures::columns;

/// Squares in a record.
const SQUARES: i16 = 30;
/// The column of the first altitude, and how wide each is.
const FIRST: usize = 30;
const WIDE: usize = 3;

/// The altitudes by the south-west corners of their squares, whole degrees of latitude and
/// longitude.
#[derive(Debug, Clone, Default)]
pub(crate) struct OffRoute {
    squares: HashMap<[i16; 2], f64>,
}

impl OffRoute {
    /// Reads the altitudes of an ARINC 424 text; there may be none in it.
    pub(crate) fn read(text: &[u8]) -> Self {
        let records = text.split(|byte| *byte == b'\n').filter_map(record);
        Self {
            squares: records.flatten().collect(),
        }
    }

    /// The altitude of the square with this south-west corner, feet.
    pub(crate) fn of(&self, corner: [i16; 2]) -> Option<f64> {
        self.squares.get(&corner).copied()
    }
}

/// The squares of a line that have an altitude.
fn record(line: &[u8]) -> Option<impl Iterator<Item = ([i16; 2], f64)>> {
    if columns(line, 0, 1)? != "S" || columns(line, 4, 6)? != "AS" {
        return None;
    }
    let south = degrees(columns(line, 13, 16)?, ['N', 'S'])?;
    let west = degrees(columns(line, 16, 20)?, ['E', 'W'])?;
    let squares = (0..SQUARES).zip((FIRST..).step_by(WIDE));
    Some(squares.filter_map(move |(step, at)| {
        let hundreds: u16 = columns(line, at, at + WIDE)?.parse().ok()?;
        let west = (west + step + 180).rem_euclid(360) - 180;
        Some(([south, west], f64::from(hundreds) * 100.0))
    }))
}

/// Whole degrees after the letter of their side, of which the second counts down.
fn degrees(text: &str, [up, down]: [char; 2]) -> Option<i16> {
    let counted = |side| text.strip_prefix(side)?.parse::<i16>().ok();
    counted(up).or_else(|| Some(-counted(down)?))
}
