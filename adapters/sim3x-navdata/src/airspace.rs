//! Controlled and special use airspace backed by `avionics_navpacks::Airspaces`.

#[cfg(test)]
mod tests;

use avionics_base::navdata::{
    Airspace as CoreAirspace, AirspaceId, NavDb as CoreNavDb, PublishedLimit,
};
use avionics_navpacks::Airspaces as CoreAirspaces;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{AirportFrequency, Airspace, Edition};

use crate::editions::{self, coverage};
use crate::error::NavDataError;

/// Above every aircraft: the ceiling of airspace that has none.
const NO_CEILING_FT: f64 = 100_000.0;

/// Thin adapter around [`avionics_navpacks::Airspaces`] producing Sim3X's owned records.
#[derive(Debug, Clone, Default)]
pub(crate) struct Airspaces {
    inner: CoreAirspaces,
}

/// The day the areas of a file are of, `2026/12/23`, if all of them can be read.
pub(crate) fn areas_effective(json: &[u8]) -> Result<String, NavDataError> {
    let mut probe = CoreAirspaces::default();
    probe.add_areas(json).map_err(damaged)
}

/// The edition of the areas of the day `effective`, where the manifest they came with names
/// the cycle `beside`.
pub(crate) fn areas_edition(effective: &str, beside: Option<&str>) -> Edition {
    editions::of_issue(coverage::AREAS, &editions::month_first(effective), beside)
}

fn damaged(error: avionics_navpacks::AirspaceError) -> NavDataError {
    NavDataError::Airspace {
        detail: error.to_string(),
    }
}

fn limit_ft(limit: avionics_base::navdata::Limit) -> f64 {
    match limit.published {
        PublishedLimit::Unlimited => NO_CEILING_FT,
        _ => limit.above_sea_ft.unwrap_or(0.0),
    }
}

impl Airspaces {
    /// Reads an archive via `avionics_navpacks::Airspaces`.
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, NavDataError> {
        let inner = CoreAirspaces::read(bytes).map_err(damaged)?;
        Ok(Self { inner })
    }

    /// Adds the areas of the file beside the archive, returning its effective day.
    pub(crate) fn add_areas(&mut self, json: &[u8]) -> Result<String, NavDataError> {
        self.inner.add_areas(json).map_err(damaged)
    }

    /// How many volumes there are.
    pub(crate) const fn len(&self) -> usize {
        self.inner.len()
    }

    /// Whether there are none.
    pub(crate) const fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// The cycle of the archive.
    pub(crate) fn cycle(&self) -> &str {
        self.inner.cycle()
    }

    /// The airspaces within `radius_nm` of `near`, inside first then nearest edge first.
    /// `ground_ft` returns the terrain height above mean sea level at the queried point.
    pub(crate) fn near(
        &self,
        near: LatLon,
        radius_nm: f64,
        ground_ft: impl Fn(LatLon) -> Option<f64>,
    ) -> Vec<Airspace> {
        let mut found = Vec::new();
        if let Err(error) =
            self.inner
                .airspaces_near(near, radius_nm, ground_ft, usize::MAX, &mut |space| {
                    if let Some(converted) = self.convert(space) {
                        found.push(converted);
                    }
                    core::ops::ControlFlow::Continue(())
                })
        {
            tracing::warn!(%error, "failed to read nearby airspaces");
        }
        found
    }

    /// The frequencies of the volume an airspace was made of.
    pub(crate) fn frequencies(&self, space: &Airspace) -> Vec<AirportFrequency> {
        let Some(first) = space.outline.first().copied() else {
            return Vec::new();
        };
        let mut matched: Option<AirspaceId> = None;
        if let Err(error) =
            self.inner
                .airspaces_near(first, 0.5, |_| None, usize::MAX, &mut |candidate| {
                    if candidate.name == space.name && self.exterior(candidate.id) == space.outline
                    {
                        matched = Some(candidate.id);
                        core::ops::ControlFlow::Break(())
                    } else {
                        core::ops::ControlFlow::Continue(())
                    }
                })
        {
            tracing::warn!(%error, "failed to match airspace for frequencies");
            return Vec::new();
        }
        let Some(id) = matched else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if let Err(error) = self
            .inner
            .airspace_frequencies(id, usize::MAX, &mut |freq| {
                out.push(AirportFrequency {
                    service: freq.service.to_owned(),
                    khz: freq.khz,
                    usable: freq.usable,
                    part_time: freq.part_time,
                    notes: freq.notes.iter().map(|note| (*note).to_owned()).collect(),
                });
                core::ops::ControlFlow::Continue(())
            })
        {
            tracing::warn!(%error, "failed to read airspace frequencies");
        }
        out
    }

    fn exterior(&self, id: AirspaceId) -> Vec<LatLon> {
        let mut ring = Vec::new();
        if let Err(error) = self.inner.airspace_outline(id, 0.0, &mut |pts| {
            ring = pts.to_vec();
            core::ops::ControlFlow::Break(())
        }) {
            tracing::warn!(%error, "failed to read airspace outline");
        }
        ring
    }

    fn convert(&self, space: &CoreAirspace<'_>) -> Option<Airspace> {
        let outline = self.exterior(space.id);
        (!outline.is_empty()).then(|| Airspace {
            name: space.name.to_owned(),
            class: space.class,
            floor_ft: limit_ft(space.floor),
            ceiling_ft: limit_ft(space.ceiling),
            outline,
            agency: space.agency.map(str::to_owned),
        })
    }
}
