//! Converts live avionics weather, traffic, obstacle, TFR, and fuel-range data into
//! [`sim3x_chart::overlays`] records shared across displays and navigators.

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::Around;
use sim3x_avionics::sensed::{AdvisoryKind, Metar, WeatherGrid};
use sim3x_avionics::suite::hazards::Threat;
use sim3x_chart::overlays::{
    FlightCategory, FuelRings, HazardLevel, MetarDot, ObstacleMark, RadarCell, RestrictionArea,
    TrafficAlert, TrafficTarget,
};

/// Level below ownship treated as an obstacle warning, feet.
const LEVEL_FT: f64 = 100.0;
/// Climb/descent threshold for traffic vertical arrow, feet per minute.
const CLIMB_FPM: f64 = 500.0;
/// Vertices used for fuel endurance and reserve circles.
const RING_POINTS: u8 = 48;

/// Point obstacles around a map, coloured by relative height versus ownship altitude.
pub fn obstacles<S>(around: &Around<S>, suite: &Suite) -> Vec<ObstacleMark> {
    let altitude = suite.sensed.gps.and_then(|fix| fix.altitude_ft);
    let caution_ft = suite.settings.hazards.terrain.caution.ft();
    around
        .obstacles
        .iter()
        .map(|obstacle| {
            let level = match altitude {
                Some(alt) if obstacle.top_msl_ft > alt - LEVEL_FT => HazardLevel::Warning,
                Some(alt) if obstacle.top_msl_ft > alt - caution_ft => HazardLevel::Caution,
                _ => HazardLevel::Safe,
            };
            ObstacleMark {
                at: obstacle.at,
                height_ft: obstacle.height_ft,
                top_msl_ft: obstacle.top_msl_ft,
                lighted: obstacle.lighted,
                level,
            }
        })
        .collect()
}

/// Traffic targets filtered by minimum threat threshold (`0` = all, `1` = near/alert, `2` = alert).
pub fn traffic(suite: &Suite, min_threat: u8) -> Vec<TrafficTarget> {
    suite
        .hazards
        .traffic
        .iter()
        .filter(|track| {
            if track.threat == Threat::Ground && !suite.sensed.on_ground {
                return false;
            }
            match min_threat {
                2 => track.threat == Threat::Alert,
                1 => matches!(track.threat, Threat::Near | Threat::Alert),
                _ => true,
            }
        })
        .map(|track| {
            let alert = match track.threat {
                Threat::Alert => TrafficAlert::Alert,
                Threat::Near => TrafficAlert::Advisory,
                Threat::Other | Threat::Ground => TrafficAlert::Normal,
            };
            let fpm = track.traffic.vs_fpm;
            let climbing = if fpm >= CLIMB_FPM {
                Some(true)
            } else if fpm <= -CLIMB_FPM {
                Some(false)
            } else {
                None
            };
            TrafficTarget {
                at: track.traffic.at,
                track_deg: track.traffic.track_deg,
                relative_ft: track.above_ft,
                alert,
                climbing,
            }
        })
        .collect()
}

/// Surface METAR flight-category dots.
#[must_use]
pub fn metars(suite: &Suite) -> Vec<MetarDot> {
    let Some(weather) = &suite.sensed.weather else {
        return Vec::new();
    };
    weather
        .metars
        .iter()
        .map(|report| MetarDot {
            at: report.at,
            category: category(report),
        })
        .collect()
}

/// Classifies a METAR into standard VFR / MVFR / IFR / LIFR flight categories.
fn category(report: &Metar) -> FlightCategory {
    let ceiling = report.ceiling_ft.unwrap_or(f64::INFINITY);
    let vis = report.visibility_sm.unwrap_or(f64::INFINITY);
    if ceiling < 500.0 || vis < 1.0 {
        FlightCategory::Lifr
    } else if ceiling < 1_000.0 || vis < 3.0 {
        FlightCategory::Ifr
    } else if ceiling <= 3_000.0 || vis <= 5.0 {
        FlightCategory::Mvfr
    } else {
        FlightCategory::Vfr
    }
}

/// Active precipitation radar cells from regional (preferred) or national mosaic.
#[must_use]
pub fn radar(suite: &Suite) -> Vec<RadarCell> {
    let Some(weather) = &suite.sensed.weather else {
        return Vec::new();
    };
    let Some(grid) = weather
        .regional
        .newest
        .as_ref()
        .or(weather.national.newest.as_ref())
    else {
        return Vec::new();
    };
    radar_cells(grid)
}

/// Cloud-top forecast cells from received data-link weather.
#[must_use]
pub fn cloud_tops(suite: &Suite) -> Vec<RadarCell> {
    suite
        .sensed
        .weather
        .as_ref()
        .and_then(|weather| weather.cloud_tops.as_ref())
        .map_or_else(Vec::new, radar_cells)
}

/// Flattens nonzero covered cells of a [`WeatherGrid`] into [`RadarCell`] entries.
fn radar_cells(grid: &WeatherGrid) -> Vec<RadarCell> {
    let cols = usize::from(grid.columns);
    if cols == 0 {
        return Vec::new();
    }
    let mut cells = Vec::new();
    for (idx, level) in grid.levels.iter().copied().enumerate() {
        if level == 0 || level == WeatherGrid::NOT_COVERED {
            continue;
        }
        let row = (idx / cols) as f64 + 0.5;
        let col = (idx % cols) as f64 + 0.5;
        cells.push(RadarCell {
            at: LatLon::new(
                grid.south_west.lat_deg + row * grid.cell_lat_deg,
                grid.south_west.lon_deg + col * grid.cell_lon_deg,
            ),
            size_deg: [grid.cell_lon_deg, grid.cell_lat_deg],
            level,
        });
    }
    cells
}

/// Recent lightning strike locations.
#[must_use]
pub fn lightning(suite: &Suite) -> Vec<LatLon> {
    suite
        .sensed
        .weather
        .as_ref()
        .map_or_else(Vec::new, |weather| weather.lightning.of.clone())
}

/// Temporary flight restriction polygons from received weather advisories.
#[must_use]
pub fn restrictions(suite: &Suite) -> Vec<RestrictionArea> {
    let Some(weather) = &suite.sensed.weather else {
        return Vec::new();
    };
    weather
        .advisories
        .iter()
        .filter_map(|advisory| match advisory.kind {
            AdvisoryKind::FlightRestriction { active } => Some(RestrictionArea {
                outline: advisory.outline.clone(),
                active,
            }),
            _ => None,
        })
        .collect()
}

/// Wind-shifted endurance and optional reserve rings matching the main display calculation.
#[must_use]
pub fn fuel_rings(suite: &Suite, reserve_min: u16) -> Option<FuelRings> {
    let fix = suite.sensed.gps?;
    let endurance_h = suite.engine.endurance_h(&suite.sensed.engine)?;
    let reserve_h = f64::from(reserve_min) / 60.0;
    let endurance = circle(suite, fix.at, endurance_h)?;
    let low = endurance_h < reserve_h;
    let reserve = if low {
        None
    } else {
        circle(suite, fix.at, endurance_h - reserve_h)
    };
    Some(FuelRings {
        endurance,
        reserve,
        low,
    })
}

fn circle(suite: &Suite, at: LatLon, hours: f64) -> Option<Vec<LatLon>> {
    let tas = suite.flight.tas_kt.filter(|tas| *tas > 40.0)?;
    let centre = suite.flight.wind.map_or(at, |wind| {
        at.moved(wind.from_deg() + 180.0, wind.speed_kt() * hours)
    });
    let ring = (0..=RING_POINTS).map(|step| {
        centre.moved(
            f64::from(step) * 360.0 / f64::from(RING_POINTS),
            tas * hours,
        )
    });
    Some(ring.collect())
}
