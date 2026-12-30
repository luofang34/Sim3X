//! Builds the live [`HazardsFeed`] for the navigator's Traffic, Terrain, Weather, and Services
//! pages from the main display's shared `avionics-traffic`, `avionics-terrain`, and
//! `avionics-weather` state.

use alloc::format;

use sim3x_avionics::Suite;
use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::sensed::{AdvisoryKind, Metar, TrafficService};
use sim3x_avionics::suite::hazards::Threat;
use sim3x_navigator::{
    HAZARD_ROWS, HazardsFeed, MetarEntry, TerrainSummary, Text, TrafficAlertKind, TrafficEntry,
    TrafficLink, WeatherSummary, WxCategory,
};

use crate::Stack;

/// Vertical speed threshold for showing a climb/descent arrow, feet per minute.
const CLIMB_FPM: f64 = 500.0;

impl Stack {
    /// Snapshot of traffic, terrain, weather, and service status from `suite` for the navigator.
    /// Returns [`HazardsFeed::NONE`] when no navigator is fitted.
    #[must_use]
    pub fn hazards(&self, suite: &Suite) -> HazardsFeed {
        if self.navigator().is_none() {
            return HazardsFeed::NONE;
        }
        let traffic_link = match suite.sensed.traffic_service() {
            TrafficService::None => TrafficLink::None,
            TrafficService::AirToAir => TrafficLink::Partial,
            TrafficService::Full => TrafficLink::Full,
        };
        let mut traffic = [None; HAZARD_ROWS];
        let variation = suite.flight.variation_deg;
        for (slot, track) in traffic.iter_mut().zip(
            suite
                .hazards
                .traffic
                .iter()
                .filter(|t| t.threat != Threat::Ground || suite.sensed.on_ground),
        ) {
            let ident = if track.traffic.ident.is_empty() {
                "TRFC"
            } else {
                &track.traffic.ident
            };
            let fpm = track.traffic.vs_fpm;
            let climbing = if fpm >= CLIMB_FPM {
                Some(true)
            } else if fpm <= -CLIMB_FPM {
                Some(false)
            } else {
                None
            };
            let alert = match track.threat {
                Threat::Alert => TrafficAlertKind::Alert,
                Threat::Near => TrafficAlertKind::Advisory,
                Threat::Other | Threat::Ground => TrafficAlertKind::Normal,
            };
            *slot = Some(TrafficEntry {
                ident: cut(ident),
                bearing_deg: Some(round_deg(wrap_360(track.bearing_deg - variation))),
                distance_nm: track.distance_nm as f32,
                relative_ft: track.above_ft.map(round_ft),
                climbing,
                alert,
            });
        }
        let traffic_count = u16::try_from(suite.hazards.traffic.len()).unwrap_or(u16::MAX);
        let terrain = terrain_summary(suite);
        let weather = weather_summary(suite);
        HazardsFeed {
            traffic_link,
            traffic_count,
            traffic,
            terrain,
            weather,
        }
    }
}

fn terrain_summary(suite: &Suite) -> TerrainSummary {
    let above_ground_ft = suite.flight.above_ground_ft.map(|ft| ft as f32);
    let ground_ft = suite
        .sensed
        .gps
        .and_then(|fix| fix.altitude_ft)
        .zip(suite.flight.above_ground_ft)
        .map(|(alt, agl)| (alt - agl) as f32);
    let alert = suite
        .hazards
        .terrain
        .as_ref()
        .map(|alert| cut(alert.word()));
    TerrainSummary {
        ground_ft,
        above_ground_ft,
        alert,
        is_failed: suite.sensed.terrain_failed,
    }
}

fn weather_summary(suite: &Suite) -> WeatherSummary {
    let Some(wx) = &suite.sensed.weather else {
        return WeatherSummary::default();
    };
    let mut tfr_count = 0_u16;
    let mut sigmet_count = 0_u16;
    let mut airmet_count = 0_u16;
    for advisory in &wx.advisories {
        match advisory.kind {
            AdvisoryKind::FlightRestriction { .. } => tfr_count = tfr_count.saturating_add(1),
            AdvisoryKind::Sigmet => sigmet_count = sigmet_count.saturating_add(1),
            AdvisoryKind::Airmet(_) => airmet_count = airmet_count.saturating_add(1),
            AdvisoryKind::CentreAdvisory => {}
        }
    }
    let mut metars = [None; HAZARD_ROWS];
    for (slot, report) in metars.iter_mut().zip(&wx.metars) {
        *slot = Some(MetarEntry {
            ident: cut(&report.ident),
            category: category(report),
            summary: cut(&metar_line(report)),
        });
    }
    WeatherSummary {
        is_active: true,
        has_radar: wx.regional.newest.is_some() || wx.national.newest.is_some(),
        has_cloud_tops: wx.cloud_tops.is_some(),
        lightning_count: u16::try_from(wx.lightning.of.len()).unwrap_or(u16::MAX),
        tfr_count,
        sigmet_count,
        airmet_count,
        metar_count: u16::try_from(wx.metars.len()).unwrap_or(u16::MAX),
        metars,
    }
}

fn category(report: &Metar) -> WxCategory {
    let ceiling = report.ceiling_ft.unwrap_or(f64::INFINITY);
    let vis = report.visibility_sm.unwrap_or(f64::INFINITY);
    if ceiling < 500.0 || vis < 1.0 {
        WxCategory::Lifr
    } else if ceiling < 1_000.0 || vis < 3.0 {
        WxCategory::Ifr
    } else if ceiling <= 3_000.0 || vis <= 5.0 {
        WxCategory::Mvfr
    } else {
        WxCategory::Vfr
    }
}

fn metar_line(report: &Metar) -> alloc::string::String {
    let vis = report
        .visibility_sm
        .map_or_else(|| "--".into(), |sm| format!("{sm:.0}SM"));
    let ceil = report
        .ceiling_ft
        .map_or_else(|| "CLR".into(), |ft| format!("{ft:.0}ft"));
    format!("{vis} {ceil} {:.0}kt", report.wind_kt)
}

fn round_deg(deg: f64) -> u16 {
    ((deg + 0.5) as u16) % 360
}

fn round_ft(ft: f64) -> i32 {
    if ft >= 0.0 {
        (ft + 0.5) as i32
    } else {
        (ft - 0.5) as i32
    }
}

fn cut<const N: usize>(raw: &str) -> Text<N> {
    let mut end = raw.len().min(N);
    while end > 0 && !raw.is_char_boundary(end) {
        end = end.wrapping_sub(1);
    }
    let slice = raw.get(..end).unwrap_or_default();
    Text::new(slice).unwrap_or(Text::EMPTY)
}
