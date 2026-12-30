//! The satellites as the page 'GPS Status' shows them.

pub(crate) mod integrity;

pub use integrity::Sight;
pub(crate) use integrity::is_enough;

use libm::{cos, sin};
use sim3x_lines::Direction;

use crate::choices::choices;
use crate::navigator::Navigator;

/// Places in the row of bars. Counted in a figure (NGP-001).
pub const SATELLITES: usize = 15;

choices!(
    /// A provider of corrections by satellite (NGP-013).
    Provider {
        /// North America.
        Waas => "WAAS",
        /// Europe.
        Egnos => "EGNOS",
        /// Japan.
        Msas => "MSAS",
        /// India.
        Gagan => "GAGAN",
    }
);

/// What the receiver does with a satellite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tracking {
    /// It looks for it.
    Searching,
    /// It has found it and collects its data.
    Collecting,
    /// It has the data and leaves the satellite out.
    Excluded,
    /// It has found the satellite faulty and leaves it out.
    Faulty,
    /// It has the data and does not use them.
    Ready,
    /// It uses it.
    Used,
}

/// The look of a bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarInk {
    /// Grey.
    Grey,
    /// Yellow.
    Yellow,
    /// Hatched in cyan.
    HatchedCyan,
    /// Cyan.
    Cyan,
    /// Green.
    Green,
}

impl Tracking {
    /// The bar of the satellite, if it has one (NGP-003 to NGP-008).
    pub const fn bar(self) -> Option<BarInk> {
        match self {
            Self::Searching => None,
            Self::Collecting => Some(BarInk::Grey),
            Self::Excluded => Some(BarInk::Yellow),
            Self::Faulty => Some(BarInk::HatchedCyan),
            Self::Ready => Some(BarInk::Cyan),
            Self::Used => Some(BarInk::Green),
        }
    }
}

/// A satellite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Satellite {
    /// Its number.
    pub number: u8,
    /// The true direction in which it stands.
    pub azimuth: Direction,
    /// How high it stands, degrees above the horizon.
    pub elevation: f64,
    /// The strength of its signal, as a share of the height of the bars.
    pub strength: f64,
    /// What the receiver does with it.
    pub tracking: Tracking,
    /// Corrections are used for it: a 'D' stands in its bar (NGP-009).
    pub is_corrected: bool,
}

impl Satellite {
    /// Its place in the sky view, to the right and up, as shares of the outer circle: north is
    /// at the top, the centre is overhead and 45 degrees lie half way (NGP-002). None below
    /// the horizon.
    pub fn place(&self) -> Option<[f64; 2]> {
        let (azimuth, from_centre) = (
            self.azimuth.get().to_radians(),
            (90.0 - self.elevation) / 90.0,
        );
        (0.0..=1.0)
            .contains(&from_centre)
            .then(|| [sin(azimuth), cos(azimuth)].map(|part| part * from_centre))
    }
}

/// How good the position is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quality {
    /// 'EPU', the uncertainty of the position, nautical miles.
    pub uncertainty_nm: f64,
    /// 'HDOP', where enough satellites are in use for it.
    pub dilution: Option<f64>,
    /// 'VFOM', feet.
    pub vertical_ft: f64,
    /// 'HFOM', feet.
    pub horizontal_ft: f64,
}

/// What the page says of the solution (NGP-012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Solution {
    /// There is none yet, or no longer.
    Acquiring,
    /// There is one.
    Plain,
    /// There is one with corrections.
    Corrected,
}

impl Solution {
    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Acquiring => "Acquiring",
            Self::Plain => "3D Nav",
            Self::Corrected => "3D Diff Nav",
        }
    }
}

impl Navigator {
    /// Whether the position rests on corrections. With their provider switched off it does not
    /// (NGP-014).
    pub fn has_corrections(&self) -> bool {
        let provider = self.inputs.satellites.corrected_by;
        let settings = &self.memory.settings;
        self.position().is_some() && provider.is_some_and(|provider| settings.uses(provider))
    }

    pub(crate) fn solution(&self) -> Solution {
        if self.position().is_none() {
            Solution::Acquiring
        } else if self.has_corrections() {
            Solution::Corrected
        } else {
            Solution::Plain
        }
    }
}
