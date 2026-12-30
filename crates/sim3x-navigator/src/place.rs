//! A position as it is written.

mod grid;

use core::fmt;

use sim3x_lines::{Latitude, Longitude};

use crate::text::Text;
use crate::units::PositionFormat;

use grid::GRID_LINE;

/// The two parts of a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Axis {
    /// How far to the north or to the south.
    Latitude,
    /// How far to the east or to the west.
    Longitude,
}

impl Axis {
    /// The letter of the half of the earth, the one that `is_minus` or the other.
    pub(crate) const fn letter(self, is_minus: bool) -> char {
        match (self, is_minus) {
            (Self::Latitude, false) => 'N',
            (Self::Latitude, true) => 'S',
            (Self::Longitude, false) => 'E',
            (Self::Longitude, true) => 'W',
        }
    }

    /// The figures of its whole degrees.
    const fn places(self) -> usize {
        match self {
            Self::Latitude => 2,
            Self::Longitude => 3,
        }
    }

    /// All of its figures. Behind the whole degrees there are four in every format.
    pub(crate) const fn figures(self) -> usize {
        self.places() + 4
    }

    /// The most that it can be, degrees.
    pub(crate) const fn most_deg(self) -> f64 {
        match self {
            Self::Latitude => 90.0,
            Self::Longitude => 180.0,
        }
    }
}

/// A latitude or a longitude as it is written, or one line of a projected grid reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrittenAngle {
    pub(crate) axis: Axis,
    pub(crate) is_minus: bool,
    /// Its figures in a row, without the signs between them.
    pub(crate) figures: u32,
    format: PositionFormat,
    /// One line of a grid reference when a grid format applies.
    grid: Option<Text<GRID_LINE>>,
}

/// How many of the last figures there are in a degree, and how many in a minute, as they stand in
/// a row.
const DEGREE: u32 = 10_000;
const MINUTE: u32 = 100;

impl WrittenAngle {
    pub(crate) fn latitude(latitude: Latitude, format: PositionFormat) -> Self {
        Self::of(Axis::Latitude, latitude.get(), format)
    }

    pub(crate) fn longitude(longitude: Longitude, format: PositionFormat) -> Self {
        Self::of(Axis::Longitude, longitude.get(), format)
    }

    /// Both lines of a position in `format`, projecting to the chosen grid when inside its
    /// coverage region and falling back to degrees and decimal minutes otherwise (`NSY-042`).
    pub(crate) fn pair(
        latitude: Latitude,
        longitude: Longitude,
        format: PositionFormat,
    ) -> [Self; 2] {
        let [first_angle, second_angle] = [
            Self::latitude(latitude, format),
            Self::longitude(longitude, format),
        ];
        let Some([first, second]) = grid::format(latitude, longitude, format) else {
            return [first_angle, second_angle];
        };
        [
            Self {
                grid: Some(first),
                ..first_angle
            },
            Self {
                grid: Some(second),
                ..second_angle
            },
        ]
    }

    /// The minutes have two decimals, as in a figure; that degrees have four is assumed. It is
    /// rounded as a whole, so that no 60 stands anywhere.
    pub(crate) fn of(axis: Axis, degrees: f64, format: PositionFormat) -> Self {
        let [minutes, last] = parts(format);
        let in_degree = minutes * last;
        let all = (degrees.abs() * f64::from(in_degree) + 0.5) as u32;
        let rest = all % in_degree;
        let behind = rest / last * MINUTE + rest % last;
        Self {
            axis,
            is_minus: degrees < 0.0,
            figures: all / in_degree * DEGREE + behind,
            format,
            grid: None,
        }
    }

    /// The angle in degrees, if there is one that is written so.
    pub fn degrees(&self) -> Option<f64> {
        let [minutes, last] = parts(self.format);
        let behind = self.figures % DEGREE;
        let [minute, part] = [behind / MINUTE, behind % MINUTE];
        if minute >= minutes || part >= last {
            return None;
        }
        let behind = f64::from(minute * last + part) / f64::from(minutes * last);
        let degrees = f64::from(self.figures / DEGREE) + behind;
        let is_one = degrees <= self.axis.most_deg();
        is_one.then_some(if self.is_minus { -degrees } else { degrees })
    }
}

/// How many of the parts there are in a degree that the two figures behind it count, and how many
/// of those that the last two count in one of these. With a grid chosen it is written in degrees
/// and minutes, as it is outside the region of a grid (NSY-042).
const fn parts(format: PositionFormat) -> [u32; 2] {
    match format {
        PositionFormat::Degrees => [100, 100],
        PositionFormat::Seconds => [60, 60],
        _ => [60, 100],
    }
}

impl fmt::Display for WrittenAngle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(grid) = &self.grid {
            return f.write_str(grid.as_str());
        }
        let (letter, places) = (self.axis.letter(self.is_minus), self.axis.places());
        let [whole, behind] = [self.figures / DEGREE, self.figures % DEGREE];
        let [minutes, part] = [behind / MINUTE, behind % MINUTE];
        write!(f, "{letter}{whole:0places$}")?;
        match self.format {
            PositionFormat::Degrees => write!(f, ".{behind:04}\u{b0}"),
            PositionFormat::Seconds => write!(f, "\u{b0}{minutes:02}'{part:02}\""),
            _ => write!(f, "\u{b0}{minutes:02}.{part:02}'"),
        }
    }
}
