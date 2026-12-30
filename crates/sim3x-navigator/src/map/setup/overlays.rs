//! Traffic and weather overlay settings (190-01004-03 Rev. P, tables 8-11 to 8-14).

use serde::{Deserialize, Serialize};

use crate::choices::choices;
use crate::map::MapRange;

choices!(
    /// Which traffic threats are drawn on the map (table 8-11).
    TrafficMode = All {
        /// Every received track.
        All => "All Traffic",
        /// Near advisories and closing alerts.
        AlertsAndAdvisories => "Alerts & Advisories",
        /// Closing alerts only.
        AlertsOnly => "Alerts Only",
    }
);

/// What the tab 'Traffic' holds (table 8-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrafficSetup {
    /// Maximum range at which traffic symbols appear.
    pub range: Option<MapRange>,
    /// Which threat levels are shown.
    pub mode: TrafficMode,
}

impl Default for TrafficSetup {
    fn default() -> Self {
        Self {
            range: Some(MapRange::Nm10),
            mode: TrafficMode::All,
        }
    }
}

/// What the tab 'Weather' holds (tables 8-12 to 8-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherSetup {
    /// Surface METAR flight-category dots.
    pub metar: bool,
    /// Recent lightning strike markers.
    pub lightning: bool,
    /// Cloud top altitude overlay.
    pub cloud_tops: bool,
    /// Storm cell movement vectors.
    pub cell_movement: bool,
}

impl Default for WeatherSetup {
    fn default() -> Self {
        Self {
            metar: true,
            lightning: true,
            cloud_tops: false,
            cell_movement: false,
        }
    }
}
