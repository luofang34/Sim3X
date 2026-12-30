//! Screen view models for the Home-page Traffic, Terrain, Weather, and Services pages.

use crate::hazards::{
    HAZARD_IN_VIEW, HAZARD_ROWS, HazardPage, MetarEntry, TerrainSummary, TrafficEntry, TrafficLink,
};
use crate::navigator::Navigator;
use crate::scroll::Scroll;
use crate::text::Text;

/// One of the four Home hazard/service pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HazardsView {
    /// Nearby traffic list and service state.
    Traffic(TrafficPageView),
    /// Terrain clearance summary and safe heights.
    Terrain(TerrainPageView),
    /// Data-link weather summary and METAR rows.
    Weather(WeatherPageView),
    /// Live availability rows for avionics services and databases.
    Services(ServicesPageView),
}

/// View of the Traffic page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrafficPageView {
    /// Traffic receiver status.
    pub link: TrafficLink,
    /// Total tracked targets.
    pub count: u16,
    /// Visible target rows.
    pub rows: [Option<TrafficEntry>; HAZARD_IN_VIEW],
}

/// View of the Terrain page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerrainPageView {
    /// Terrain clearance and alert summary.
    pub summary: TerrainSummary,
    /// Minimum safe height around ownship, feet MSL.
    pub safe_around_ft: Option<f64>,
    /// Minimum safe height along active route, feet MSL.
    pub safe_route_ft: Option<f64>,
    /// Visible status rows.
    pub rows: [Option<(Text<12>, Text<20>)>; HAZARD_IN_VIEW],
}

/// View of the Weather page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeatherPageView {
    /// Whether a weather data link is active.
    pub is_active: bool,
    /// Whether precipitation radar is available.
    pub has_radar: bool,
    /// Whether cloud tops are available.
    pub has_cloud_tops: bool,
    /// Summary counts `(metars, tfrs, sigmets, airmets, lightning)`.
    pub counts: [u16; 5],
    /// Visible METAR rows.
    pub rows: [Option<MetarEntry>; HAZARD_IN_VIEW],
}

/// One row on the Services status page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceLine {
    /// Service name.
    pub name: &'static str,
    /// Current status string.
    pub status: &'static str,
    /// True when the service is operating normally.
    pub ok: bool,
}

/// View of the Services page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServicesPageView {
    /// Visible service status rows.
    pub rows: [Option<ServiceLine>; HAZARD_IN_VIEW],
}

impl Navigator {
    pub(crate) fn hazard_rows(&self, page: HazardPage) -> [usize; 2] {
        let feed = &self.inputs.hazards;
        let rows = match page {
            HazardPage::Traffic(_) => feed.traffic.iter().flatten().count(),
            HazardPage::Terrain(_) => 3,
            HazardPage::Weather(_) => feed.weather.metars.iter().flatten().count(),
            HazardPage::Services(_) => 6,
        };
        [rows, HAZARD_IN_VIEW]
    }

    pub(super) fn hazards_view(&self, page: HazardPage) -> HazardsView {
        let feed = &self.inputs.hazards;
        let [total, in_view] = self.hazard_rows(page);
        match page {
            HazardPage::Traffic(scroll) => {
                let first = scroll.first(total, in_view);
                let mut iter = feed.traffic.into_iter().flatten().skip(first);
                HazardsView::Traffic(TrafficPageView {
                    link: feed.traffic_link,
                    count: feed.traffic_count,
                    rows: core::array::from_fn(|_| iter.next()),
                })
            }
            HazardPage::Terrain(scroll) => HazardsView::Terrain(self.terrain_view(scroll)),
            HazardPage::Weather(scroll) => {
                let first = scroll.first(total, in_view);
                let mut iter = feed.weather.metars.into_iter().flatten().skip(first);
                let w = &feed.weather;
                HazardsView::Weather(WeatherPageView {
                    is_active: w.is_active,
                    has_radar: w.has_radar,
                    has_cloud_tops: w.has_cloud_tops,
                    counts: [
                        w.metar_count,
                        w.tfr_count,
                        w.sigmet_count,
                        w.airmet_count,
                        w.lightning_count,
                    ],
                    rows: core::array::from_fn(|_| iter.next()),
                })
            }
            HazardPage::Services(scroll) => HazardsView::Services(self.services_view(scroll)),
        }
    }

    fn terrain_view(&self, scroll: Scroll) -> TerrainPageView {
        let terrain = self.inputs.hazards.terrain;
        let safe_around_ft = self.inputs.safe.around.map(sim3x_lines::Height::get);
        let safe_route_ft = self.inputs.safe.route.map(sim3x_lines::Height::get);
        let status = if terrain.is_failed {
            "FAILED"
        } else if let Some(alert) = terrain.alert.as_ref() {
            alert.as_str()
        } else {
            "Normal"
        };
        let name = |s: &str| Text::<12>::new(s).unwrap_or(Text::EMPTY);
        let val = |s: &str| Text::<20>::new(s).unwrap_or(Text::EMPTY);
        let all: [(Text<12>, Text<20>); 3] = [
            (name("Status"), val(status)),
            (
                name("Clearance"),
                val(if terrain.above_ground_ft.is_some() {
                    "Valid"
                } else {
                    "No Data"
                }),
            ),
            (
                name("MSA Around"),
                val(if safe_around_ft.is_some() {
                    "Available"
                } else {
                    "No Data"
                }),
            ),
        ];
        let first = scroll.first(all.len(), HAZARD_IN_VIEW);
        let mut iter = all.into_iter().skip(first);
        TerrainPageView {
            summary: terrain,
            safe_around_ft,
            safe_route_ft,
            rows: core::array::from_fn(|_| iter.next()),
        }
    }

    fn services_view(&self, scroll: Scroll) -> ServicesPageView {
        let feed = &self.inputs.hazards;
        let all: [ServiceLine; HAZARD_ROWS] = [
            ServiceLine {
                name: "Traffic (ADS-B)",
                status: feed.traffic_link.as_str(),
                ok: feed.traffic_link != TrafficLink::None,
            },
            ServiceLine {
                name: "Weather Link",
                status: if feed.weather.is_active {
                    "Active"
                } else {
                    "Offline"
                },
                ok: feed.weather.is_active,
            },
            ServiceLine {
                name: "NEXRAD Radar",
                status: if feed.weather.has_radar {
                    "Available"
                } else {
                    "No Data"
                },
                ok: feed.weather.has_radar,
            },
            ServiceLine {
                name: "Terrain Data",
                status: if feed.terrain.is_failed {
                    "Failed"
                } else if feed.terrain.ground_ft.is_some() {
                    "Active"
                } else {
                    "No Data"
                },
                ok: !feed.terrain.is_failed && feed.terrain.ground_ft.is_some(),
            },
            ServiceLine {
                name: "GPS Receiver",
                status: if self.position().is_some() {
                    "3D Fix"
                } else {
                    "Searching"
                },
                ok: self.position().is_some(),
            },
            ServiceLine {
                name: "TFR Feed",
                status: if feed.weather.tfr_count > 0 {
                    "Active"
                } else {
                    "None"
                },
                ok: feed.weather.is_active,
            },
        ];
        let first = scroll.first(all.len(), HAZARD_IN_VIEW);
        let mut iter = all.into_iter().skip(first);
        ServicesPageView {
            rows: core::array::from_fn(|_| iter.next()),
        }
    }
}
