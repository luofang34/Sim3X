//! Live hazard and service summaries fed to the navigator's Traffic, Terrain, Weather, and
//! Services pages (190-01004-03 Rev. P, sec. 9, 10, 11 and 13).

use crate::scroll::Scroll;
use crate::text::Text;

/// Maximum rows held in the Traffic and Weather lists on the navigator.
pub const HAZARD_ROWS: usize = 6;
/// Rows shown on screen at once in hazard lists.
pub(crate) const HAZARD_IN_VIEW: usize = 3;

/// Dedicated Home-page hazard and service sub-pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HazardPage {
    /// Nearby traffic targets and receiver status.
    Traffic(Scroll),
    /// Relative terrain clearance and alert state.
    Terrain(Scroll),
    /// Data-link weather summary and METAR observations.
    Weather(Scroll),
    /// Availability summary for traffic, weather, terrain, and databases.
    Services(Scroll),
}

impl HazardPage {
    /// Scroll position for the active list.
    pub(crate) const fn scroll_mut(&mut self) -> &mut Scroll {
        match self {
            Self::Traffic(scroll)
            | Self::Terrain(scroll)
            | Self::Weather(scroll)
            | Self::Services(scroll) => scroll,
        }
    }
}

/// Threat level for a traffic target shown on the Traffic page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrafficAlertKind {
    /// Routine traffic.
    #[default]
    Normal,
    /// Proximate or advisory traffic.
    Advisory,
    /// Closing traffic alert.
    Alert,
}

/// Status of the traffic receiver / ground service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrafficLink {
    /// No traffic service received.
    #[default]
    None,
    /// Air-to-air targets only.
    Partial,
    /// Full ground-rebroadcast traffic service.
    Full,
}

impl TrafficLink {
    /// Short label for display.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "Unavailable",
            Self::Partial => "Air-to-Air",
            Self::Full => "ADS-B Full",
        }
    }
}

/// One row on the Traffic page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrafficEntry {
    /// Callsign or target identifier.
    pub ident: Text<8>,
    /// Bearing from ownship, degrees magnetic, when known.
    pub bearing_deg: Option<u16>,
    /// Distance from ownship, nautical miles.
    pub distance_nm: f32,
    /// Relative altitude, feet, positive above ownship.
    pub relative_ft: Option<i32>,
    /// Climbing (`Some(true)`), descending (`Some(false)`), or level/unknown (`None`).
    pub climbing: Option<bool>,
    /// Threat level.
    pub alert: TrafficAlertKind,
}

/// Summary shown on the Terrain page.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TerrainSummary {
    /// Terrain elevation beneath the aircraft, feet MSL.
    pub ground_ft: Option<f32>,
    /// Height above terrain, feet AGL.
    pub above_ground_ft: Option<f32>,
    /// Active terrain/obstacle alert message, if any.
    pub alert: Option<Text<20>>,
    /// Whether the terrain data source has failed.
    pub is_failed: bool,
}

/// Flight rules category derived from a METAR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WxCategory {
    /// Visual flight rules.
    #[default]
    Vfr,
    /// Marginal VFR.
    Mvfr,
    /// Instrument flight rules.
    Ifr,
    /// Low IFR.
    Lifr,
}

impl WxCategory {
    /// Short label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Vfr => "VFR",
            Self::Mvfr => "MVFR",
            Self::Ifr => "IFR",
            Self::Lifr => "LIFR",
        }
    }
}

/// One surface observation row on the Weather page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetarEntry {
    /// Station identifier.
    pub ident: Text<6>,
    /// Derived flight category.
    pub category: WxCategory,
    /// Compact ceiling/visibility/wind summary.
    pub summary: Text<20>,
}

/// Data-link weather summary shown on the Weather page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WeatherSummary {
    /// Whether a data-link weather feed is active.
    pub is_active: bool,
    /// Regional or national radar frame available.
    pub has_radar: bool,
    /// Cloud top altitude forecast available.
    pub has_cloud_tops: bool,
    /// Recent lightning strike count.
    pub lightning_count: u16,
    /// Active or scheduled TFR count.
    pub tfr_count: u16,
    /// Active SIGMET count.
    pub sigmet_count: u16,
    /// Active AIRMET count.
    pub airmet_count: u16,
    /// Total METAR report count.
    pub metar_count: u16,
    /// Leading METAR rows for display.
    pub metars: [Option<MetarEntry>; HAZARD_ROWS],
}

/// Combined status snapshot feeding Traffic, Terrain, Weather, and Services pages.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HazardsFeed {
    /// Traffic receiver status.
    pub traffic_link: TrafficLink,
    /// Total tracked traffic targets.
    pub traffic_count: u16,
    /// Leading traffic rows ordered by threat and distance.
    pub traffic: [Option<TrafficEntry>; HAZARD_ROWS],
    /// Terrain clearance summary.
    pub terrain: TerrainSummary,
    /// Data-link weather summary.
    pub weather: WeatherSummary,
}

impl HazardsFeed {
    /// Empty snapshot when no external hazard source is feeding the unit.
    pub const NONE: Self = Self {
        traffic_link: TrafficLink::None,
        traffic_count: 0,
        traffic: [None; HAZARD_ROWS],
        terrain: TerrainSummary {
            ground_ft: None,
            above_ground_ft: None,
            alert: None,
            is_failed: false,
        },
        weather: WeatherSummary {
            is_active: false,
            has_radar: false,
            has_cloud_tops: false,
            lightning_count: 0,
            tfr_count: 0,
            sigmet_count: 0,
            airmet_count: 0,
            metar_count: 0,
            metars: [None; HAZARD_ROWS],
        },
    };
}
