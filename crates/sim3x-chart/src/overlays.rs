//! Map overlays shared across units: traffic targets, point obstacles, NEXRAD radar echoes,
//! METAR category dots, lightning strikes, TFR outlines, fuel range rings, and compact legends.

use avionics_base::earth::LatLon;
use sim_glass::{Canvas, MapProjection, PageCaps, Point, Rect, Rgba8, Theme, pt};

use crate::rings;
use crate::style::bold;

/// Threat classification for a traffic symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrafficAlert {
    /// Routine traffic (cyan open diamond).
    Normal,
    /// Proximate / advisory traffic (yellow filled disc).
    Advisory,
    /// Closing alert traffic (red filled square).
    Alert,
}

/// A traffic target rendered on a moving map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrafficTarget {
    /// Position.
    pub at: LatLon,
    /// True ground track, degrees, if known.
    pub track_deg: Option<f64>,
    /// Altitude relative to ownship, feet, positive above.
    pub relative_ft: Option<f64>,
    /// Threat level.
    pub alert: TrafficAlert,
    /// Climbing (`Some(true)`), descending (`Some(false)`), or level/unknown (`None`).
    pub climbing: Option<bool>,
}

/// Relative height severity for terrain and obstacle symbology.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HazardLevel {
    /// Well below ownship.
    Safe,
    /// Within caution margin below ownship.
    Caution,
    /// At or above ownship altitude.
    Warning,
}

/// A point obstacle rendered on a moving map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObstacleMark {
    /// Position.
    pub at: LatLon,
    /// Height above ground, feet.
    pub height_ft: f64,
    /// Top elevation above mean sea level, feet.
    pub top_msl_ft: f64,
    /// Whether obstruction lighting is fitted.
    pub lighted: bool,
    /// Relative severity versus ownship altitude.
    pub level: HazardLevel,
}

/// Flight rules category derived from a METAR report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlightCategory {
    /// Visual flight rules (green).
    Vfr,
    /// Marginal VFR (blue).
    Mvfr,
    /// Instrument flight rules (red).
    Ifr,
    /// Low IFR (magenta).
    Lifr,
}

/// Surface weather dot for a METAR reporting station.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetarDot {
    /// Station position.
    pub at: LatLon,
    /// Flight category.
    pub category: FlightCategory,
}

/// A single precipitation radar cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadarCell {
    /// Cell centre position.
    pub at: LatLon,
    /// Cell width and height in degrees `(lon_deg, lat_deg)`.
    pub size_deg: [f64; 2],
    /// Reflectivity intensity level (`1..=7`).
    pub level: u8,
}

/// A temporary flight restriction polygon.
#[derive(Debug, Clone, PartialEq)]
pub struct RestrictionArea {
    /// Boundary vertices.
    pub outline: Vec<LatLon>,
    /// Whether the restriction is currently active.
    pub active: bool,
}

/// Fuel endurance and optional reserve range rings.
#[derive(Debug, Clone, PartialEq)]
pub struct FuelRings {
    /// Outer ring where tanks reach zero.
    pub endurance: Vec<LatLon>,
    /// Inner ring leaving the configured reserve, if endurance exceeds reserve.
    pub reserve: Option<Vec<LatLon>>,
    /// True when remaining endurance is below reserve.
    pub low: bool,
}

/// Draws precipitation radar cells beneath aviation symbols.
pub fn radar(c: &mut Canvas<'_>, map: &MapProjection, cells: &[RadarCell]) {
    for cell in cells {
        let [dlon, dlat] = cell.size_deg;
        let sw = map.project(cell.at.lat_deg - dlat * 0.5, cell.at.lon_deg - dlon * 0.5);
        let ne = map.project(cell.at.lat_deg + dlat * 0.5, cell.at.lon_deg + dlon * 0.5);
        let rect = Rect::new(
            sw.x.min(ne.x),
            sw.y.min(ne.y),
            (ne.x - sw.x).abs().max(2.0),
            (ne.y - sw.y).abs().max(2.0),
        );
        if rect_overlaps(map.rect, rect) {
            c.fill(rect, radar_colour(cell.level));
        }
    }
}

/// Whether two rectangles overlap.
fn rect_overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// Draws cloud-top altitude forecast cells beneath aviation symbols.
pub fn cloud_tops(c: &mut Canvas<'_>, map: &MapProjection, cells: &[RadarCell]) {
    for cell in cells {
        let [dlon, dlat] = cell.size_deg;
        let sw = map.project(cell.at.lat_deg - dlat * 0.5, cell.at.lon_deg - dlon * 0.5);
        let ne = map.project(cell.at.lat_deg + dlat * 0.5, cell.at.lon_deg + dlon * 0.5);
        let rect = Rect::new(
            sw.x.min(ne.x),
            sw.y.min(ne.y),
            (ne.x - sw.x).abs().max(2.0),
            (ne.y - sw.y).abs().max(2.0),
        );
        if rect_overlaps(map.rect, rect) {
            let alpha = (u16::from(cell.level).saturating_mul(16)).clamp(40, 128) as u8;
            c.fill(rect, Rgba8::rgba(220, 226, 236, alpha));
        }
    }
}

/// NEXRAD reflectivity colour scale (green -> yellow -> red -> magenta).
fn radar_colour(level: u8) -> Rgba8 {
    match level {
        0..=2 => Rgba8::rgba(46, 194, 72, 118),
        3..=4 => Rgba8::rgba(232, 212, 34, 138),
        5..=6 => Rgba8::rgba(220, 48, 48, 152),
        _ => Rgba8::rgba(204, 52, 208, 168),
    }
}

/// Draws TFR polygons (red when active, yellow when scheduled/inactive).
pub fn restrictions(c: &mut Canvas<'_>, map: &MapProjection, areas: &[RestrictionArea]) {
    for area in areas {
        let pts: Vec<Point> = area
            .outline
            .iter()
            .map(|at| map.project(at.lat_deg, at.lon_deg))
            .collect();
        if pts.len() < 3 {
            continue;
        }
        let colour = if area.active {
            Theme::RED
        } else {
            Theme::YELLOW
        };
        c.path(&pts, 2.0, colour);
        if let (Some(first), Some(last)) = (pts.first(), pts.last()) {
            c.line(*last, *first, 2.0, colour);
        }
    }
}

/// Draws METAR flight-category dots.
pub fn metars(c: &mut Canvas<'_>, map: &MapProjection, dots: &[MetarDot]) {
    for dot in dots {
        let at = map.project(dot.at.lat_deg, dot.at.lon_deg);
        if !map.rect.contains(at) {
            continue;
        }
        let colour = match dot.category {
            FlightCategory::Vfr => Rgba8::rgb(46, 204, 82),
            FlightCategory::Mvfr => Rgba8::rgb(72, 136, 240),
            FlightCategory::Ifr => Theme::RED,
            FlightCategory::Lifr => Theme::MAGENTA,
        };
        c.disc(at, 5.5, Theme::BLACK);
        c.disc(at, 4.0, colour);
    }
}

/// Draws recent lightning strike bolt symbols.
pub fn lightning(c: &mut Canvas<'_>, map: &MapProjection, strikes: &[LatLon]) {
    for strike in strikes {
        let at = map.project(strike.lat_deg, strike.lon_deg);
        if !map.rect.contains(at) {
            continue;
        }
        let bolt = [
            pt(at.x + 2.0, at.y - 6.0),
            pt(at.x - 3.0, at.y),
            pt(at.x + 1.0, at.y),
            pt(at.x - 2.0, at.y + 6.0),
        ];
        c.path(&bolt, 3.0, Theme::BLACK);
        c.path(&bolt, 1.5, Theme::YELLOW);
    }
}

/// Draws point obstacle tent/mast symbols coloured by relative altitude hazard.
pub fn obstacles(c: &mut Canvas<'_>, map: &MapProjection, marks: &[ObstacleMark]) {
    for mark in marks {
        let at = map.project(mark.at.lat_deg, mark.at.lon_deg);
        if !map.rect.contains(at) {
            continue;
        }
        let colour = match mark.level {
            HazardLevel::Safe => Theme::WHITE,
            HazardLevel::Caution => Theme::YELLOW,
            HazardLevel::Warning => Theme::RED,
        };
        let top_y = if mark.height_ft > 1_000.0 {
            at.y - 12.0
        } else {
            at.y - 8.0
        };
        let tri = [pt(at.x - 5.0, at.y), pt(at.x, top_y), pt(at.x + 5.0, at.y)];
        c.path(&tri, 3.0, Theme::BLACK);
        c.path(&tri, 1.5, colour);
        if mark.lighted {
            c.disc(pt(at.x, top_y - 2.0), 1.6, colour);
        }
    }
}

/// Draws traffic targets with directional pointers and relative altitude tags.
pub fn traffic(c: &mut Canvas<'_>, map: &MapProjection, targets: &[TrafficTarget]) {
    for target in targets {
        let at = map.project(target.at.lat_deg, target.at.lon_deg);
        if !map.rect.contains(at) {
            continue;
        }
        let (colour, shape) = match target.alert {
            TrafficAlert::Normal => (Theme::CYAN, 0_u8),
            TrafficAlert::Advisory => (Theme::YELLOW, 1),
            TrafficAlert::Alert => (Theme::RED, 2),
        };
        match shape {
            0 => {
                let d = [
                    pt(at.x, at.y - 6.0),
                    pt(at.x + 6.0, at.y),
                    pt(at.x, at.y + 6.0),
                    pt(at.x - 6.0, at.y),
                ];
                c.outline(&d, 3.5, Theme::BLACK);
                c.outline(&d, 2.0, colour);
            }
            1 => {
                c.disc(at, 7.0, Theme::BLACK);
                c.disc(at, 5.5, colour);
            }
            _ => {
                let border = Rect::centred(at, 15.0, 15.0);
                let sq = Rect::centred(at, 12.0, 12.0);
                c.fill(border, Theme::BLACK);
                c.fill(sq, colour);
            }
        }
        if let Some(track) = target.track_deg {
            let rad = map.screen_angle(track);
            c.placed(at, rad, |c| {
                c.line(pt(0.0, -7.0), pt(0.0, -14.0), 2.0, colour);
            });
        }
        if let Some(rel_ft) = target.relative_ft {
            let hundreds = (rel_ft / 100.0).round() as i32;
            let arrow = match target.climbing {
                Some(true) => "^",
                Some(false) => "v",
                None => "",
            };
            let tag = format!("{hundreds:+03}{arrow}");
            let y = if rel_ft >= 0.0 {
                at.y - 14.0
            } else {
                at.y + 14.0
            };
            let style = bold(PageCaps::SMALL, colour);
            let plate = Rect::centred(pt(at.x, y), 34.0, 12.0);
            c.fill(plate, Theme::with_alpha(Theme::BLACK, 180));
            c.text(pt(at.x, y), style, &tag);
        }
    }
}

/// Draws wind-shifted endurance and optional reserve fuel range rings.
pub fn fuel_rings(c: &mut Canvas<'_>, map: &MapProjection, rings_data: &FuelRings) {
    let colour = if rings_data.low {
        Theme::YELLOW
    } else {
        Theme::GREEN
    };
    rings::ring(c, map, &rings_data.endurance, colour);
    if let Some(reserve) = &rings_data.reserve {
        rings::reserve(c, map, reserve, colour);
    }
}

/// Draws a compact terrain/topo legend pill in the lower-left edge of `map_rect`.
pub fn legend(c: &mut Canvas<'_>, map_rect: Rect, terrain: bool, topo_scale: bool) {
    if !terrain && !topo_scale {
        return;
    }
    let plate = Rect::new(map_rect.x + 6.0, map_rect.bottom() - 48.0, 74.0, 20.0);
    c.rounded(plate, 3.0, Some(Theme::with_alpha(Theme::BLACK, 200)), None);
    let label = if terrain { "TERR" } else { "TOPO" };
    let style = bold(PageCaps::SMALL, Theme::WHITE);
    c.text(pt(plate.x + 22.0, plate.centre().y), style, label);
    let swatch_colours = if terrain {
        [Theme::YELLOW, Theme::RED]
    } else {
        [Rgba8::rgb(82, 152, 74), Rgba8::rgb(172, 122, 62)]
    };
    for (idx, colour) in swatch_colours.into_iter().enumerate() {
        let sx = plate.x + 44.0 + idx as f32 * 13.0;
        c.fill(Rect::new(sx, plate.y + 4.0, 10.0, 12.0), colour);
    }
}
