//! The maps on the screens of the flight deck.

use sim_glass_maps::{Charts, GlassMaps, MapSources};
use sim3x_navdata::Sim3xNavDb;
use simulate_app::PanelFrame;
use tracing::warn;

/// Those of the panel, which also has the charts that the `database` tells of.
pub(super) fn for_the_panel(frame: &PanelFrame<'_>, database: &Sim3xNavDb) -> Option<GlassMaps> {
    drawn(frame, || charts(database))
}

/// Those of a unit beside the display, whose map has the ground alone.
pub(super) fn for_a_unit(frame: &PanelFrame<'_>) -> Option<GlassMaps> {
    drawn(frame, Charts::default)
}

/// Maps drawn by the engine of the simulator and from the same open tiles, but on surfaces
/// of their own: nothing laid over the outside view is on them.
fn drawn(frame: &PanelFrame<'_>, charts: impl FnOnce() -> Charts) -> Option<GlassMaps> {
    let maps = frame.maps()?;
    let sources = maps
        .offline_dem_zoom
        .map_or_else(MapSources::real_world, MapSources::catalog)
        .with_charts(charts());
    GlassMaps::new(maps.runtime, sources)
        .inspect_err(|error| warn!(%error, "a screen of the flight deck has no maps"))
        .ok()
}

/// The published charts whose cycles the `database` tells.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn charts(database: &Sim3xNavDb) -> Charts {
    let (charts, left_out) = Charts::of_files_blocking(database.chart_files());
    for error in left_out {
        warn!(%error, "the panel lacks a chart");
    }
    charts
}

/// A page has no disk to have charts on.
#[cfg(target_arch = "wasm32")]
fn charts(_database: &Sim3xNavDb) -> Charts {
    Charts::default()
}
