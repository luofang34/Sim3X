//! Obstacles backed by `avionics_navpacks::Obstacles`.

#[cfg(test)]
mod tests;

use avionics_navpacks::{ObstacleError, Obstacles as CoreObstacles};
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{Edition, Holds, Obstacle};

use crate::editions::{self, coverage};
use crate::error::NavDataError;

/// How long the FAA lets a file stand before the next, days.
const GOOD_FOR_DAYS: i64 = 56;

/// Thin adapter around [`avionics_navpacks::Obstacles`].
#[derive(Debug, Clone, Default)]
pub(crate) struct Obstacles {
    inner: CoreObstacles,
}

impl Obstacles {
    /// Reads a file via `avionics_navpacks::Obstacles`.
    pub(crate) fn read(text: &[u8]) -> Result<Self, NavDataError> {
        let inner = CoreObstacles::read(text).map_err(|error| map_error(error, text))?;
        Ok(Self { inner })
    }

    /// Reads a file as [`read`](Self::read) does, and refuses one that ends within a line.
    pub(crate) fn read_whole(text: &[u8]) -> Result<Self, NavDataError> {
        let inner = CoreObstacles::read_whole(text).map_err(|error| map_error(error, text))?;
        Ok(Self { inner })
    }

    /// How many there are.
    pub(crate) const fn len(&self) -> usize {
        self.inner.len()
    }

    /// The obstacles within `radius_nm` of `near`, nearest first.
    pub(crate) fn near(&self, near: LatLon, radius_nm: f64) -> Vec<Obstacle> {
        self.inner.near(near, radius_nm)
    }

    /// The file is issued by date and belongs to no cycle.
    pub(crate) fn edition(&self) -> Edition {
        edition(self.inner.as_of())
    }

    /// The edition of the file that begins with `head`.
    pub(crate) fn edition_of(head: &[u8]) -> Edition {
        let heading = head.split(|byte| *byte == b'\n').next();
        let text = String::from_utf8_lossy(heading.unwrap_or_default());
        let date = text.trim().trim_start_matches("CURRENCY DATE =").trim();
        edition(date)
    }
}

fn map_error(error: ObstacleError, text: &[u8]) -> NavDataError {
    match error {
        ObstacleError::NoRecords { .. } => NavDataError::Obstacles {
            lines: text.split(|byte| *byte == b'\n').count(),
        },
        ObstacleError::CutShort => NavDataError::CutShort {
            coverage: coverage::OBSTACLES,
        },
    }
}

fn edition(as_of: &str) -> Edition {
    editions::good_for(coverage::OBSTACLES, as_of, GOOD_FOR_DAYS).holding(Holds::Obstacles)
}
