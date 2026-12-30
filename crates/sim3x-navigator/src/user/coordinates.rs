//! The keypad for a latitude and a longitude (sec. 7.8.2).

use sim3x_lines::{Latitude, Longitude, Refused};

use crate::place::{Axis, WrittenAngle};
use crate::units::PositionFormat;

use super::Spot;

/// A latitude and a longitude that are being entered, sign by sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoordinateEntry {
    lines: [WrittenAngle; 2],
    /// Where the next figure goes. None while nothing was entered and all of it is highlighted.
    cursor: Option<Cursor>,
}

/// A sign of the entry: the letter before the figures, or one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cursor {
    axis: Axis,
    /// Its place among them. That of the letter is 0.
    sign: usize,
}

impl CoordinateEntry {
    /// The entry with `before` in it. Without a place it is where the equator meets the meridian
    /// of Greenwich; that is assumed.
    pub(super) fn new(before: Option<Spot>, format: PositionFormat) -> Self {
        let (latitude, longitude) = before.map_or_else(Default::default, |before| {
            (before.latitude.get(), before.longitude.get())
        });
        Self {
            lines: [
                WrittenAngle::of(Axis::Latitude, latitude, format),
                WrittenAngle::of(Axis::Longitude, longitude, format),
            ],
            cursor: None,
        }
    }

    /// The latitude and the longitude as they stand there.
    pub const fn lines(&self) -> [WrittenAngle; 2] {
        self.lines
    }

    /// The line of the next figure, and its place among the letter and the figures there. None
    /// while all of it is highlighted.
    pub fn cursor(&self) -> Option<[usize; 2]> {
        let line = |axis| match axis {
            Axis::Latitude => 0,
            Axis::Longitude => 1,
        };
        self.cursor.map(|cursor| [line(cursor.axis), cursor.sign])
    }

    /// The letter on the key for the other half of the earth (fig. 7-28).
    pub fn hemisphere(&self) -> char {
        let axis = self.at().axis;
        let line = self.lines.iter().find(|line| line.axis == axis);
        axis.letter(line.is_some_and(|line| !line.is_minus))
    }

    /// The place, if there is one that is written so.
    pub fn spot(&self) -> Option<Spot> {
        let [latitude, longitude] = &self.lines;
        Some(Spot {
            latitude: Latitude::new(latitude.degrees()?).ok()?,
            longitude: Longitude::new(longitude.degrees()?).ok()?,
        })
    }

    /// The same place in another format. What is no place there is where nothing was entered.
    pub(super) fn written_as(&self, format: PositionFormat) -> Self {
        Self {
            cursor: self.cursor.map(|cursor| Cursor { sign: 0, ..cursor }),
            ..Self::new(self.spot(), format)
        }
    }

    const fn at(&self) -> Cursor {
        match self.cursor {
            Some(cursor) => cursor,
            None => Cursor {
                axis: Axis::Latitude,
                sign: 0,
            },
        }
    }

    /// A figure at the letter goes to the first place behind it.
    pub(crate) fn digit(&mut self, digit: u8) -> Result<(), Refused> {
        if digit > 9 {
            return Err(Refused::ValueOutOfRange);
        }
        let Cursor { axis, sign } = self.at();
        let sign = sign.max(1);
        let from_the_right = axis.figures().saturating_sub(sign);
        let weight = (0..from_the_right).fold(1_u32, |weight, _| weight * 10);
        for line in self.lines.iter_mut().filter(|line| line.axis == axis) {
            let before = line.figures / weight % 10;
            line.figures = line.figures - before * weight + u32::from(digit) * weight;
        }
        // From the end of the latitude it goes on to the longitude, and at the end of that it
        // stays; both are assumed.
        self.cursor = Some(if sign < axis.figures() {
            Cursor {
                axis,
                sign: sign + 1,
            }
        } else if axis == Axis::Latitude {
            Cursor {
                axis: Axis::Longitude,
                sign: 0,
            }
        } else {
            Cursor { axis, sign }
        });
        Ok(())
    }

    /// The other half of the earth. The next figure is the first one then.
    pub(super) fn turn(&mut self) {
        let axis = self.at().axis;
        for line in self.lines.iter_mut().filter(|line| line.axis == axis) {
            line.is_minus = !line.is_minus;
        }
        self.cursor = Some(Cursor { axis, sign: 1 });
    }

    /// Leads to the letter of the longitude, or to that of the latitude.
    pub(super) fn go_to(&mut self, is_right: bool) {
        let axis = if is_right {
            Axis::Longitude
        } else {
            Axis::Latitude
        };
        self.cursor = Some(Cursor { axis, sign: 0 });
    }
}
