//! The symbols of airport reports and lightning.

use std::collections::BTreeMap;

use sim_glass::{Canvas, MapProjection, Point, Rgba8, Theme, pt};

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::sensed::Metar;

use super::super::super::symbols;

/// The colour of an airport's flight conditions.
pub(crate) fn conditions(metar: &Metar) -> Rgba8 {
    flight_conditions(metar.ceiling_ft, metar.visibility_sm)
}

/// The colour of the conditions under a ceiling, feet above the ground, at a visibility,
/// statute miles.
pub(crate) fn flight_conditions(ceiling_ft: Option<f64>, visibility_sm: Option<f64>) -> Rgba8 {
    let ceiling = ceiling_ft.unwrap_or(f64::INFINITY);
    // For the worst conditions either of the two is enough. Better ones cannot be told
    // without the visibility, which can be worse than the ceiling.
    let Some(visibility) = visibility_sm.or((ceiling < 500.0).then_some(0.0)) else {
        return Rgba8::rgb(150, 154, 158);
    };
    if ceiling < 500.0 || visibility < 1.0 {
        Theme::RED
    } else if ceiling < 1_000.0 || visibility < 3.0 {
        Theme::YELLOW
    } else if ceiling <= 3_000.0 || visibility <= 5.0 {
        Rgba8::rgb(70, 200, 60)
    } else {
        Rgba8::rgb(130, 226, 236)
    }
}

/// The flag of flight conditions: a triangle that hangs from a line. `at` is the line's
/// right end.
pub(crate) fn flag(c: &mut Canvas<'_>, at: Point, colour: Rgba8) {
    let left = at.x - 19.0;
    let hanging = [
        pt(left, at.y),
        pt(left + 11.0, at.y),
        pt(left + 5.5, at.y + 11.0),
    ];
    c.edged_polygon(&hanging, colour, 1.0, Theme::BLACK);
    symbols::line(c, [pt(left, at.y), at], 2.5, colour);
}

/// The most reports of a kind drawn at once: with more, a scene would not hold the rest of
/// the map.
const REPORTS: usize = 150;
/// The most flashes drawn at once, for the same reason.
const FLASHES: usize = 400;
/// The region one flash stands for, degrees of latitude: two kilometres.
const REGION_DEG: f64 = 0.018;

/// From an airport to the middle of the triangle that tells of its weather, pixels.
const REPORT_PX: [f32; 2] = [-21.7, 5.5];
/// Half the width of that triangle and half its height.
const TRIANGLE_PX: [f32; 2] = [6.6, 7.2];

/// Where the triangle of the report from `at` has its middle.
pub(crate) fn report_place(map: &MapProjection, at: LatLon) -> Point {
    let [aside, down] = REPORT_PX;
    let airport = map.project(at.lat_deg, at.lon_deg);
    pt(airport.x + aside, airport.y + down)
}

/// A triangle beside every airport that reports its weather.
pub(crate) fn metars(c: &mut Canvas<'_>, map: &MapProjection, reports: &[Metar]) {
    let shown = map.rect.inset(12.0);
    let placed = reports
        .iter()
        .map(|metar| (report_place(map, metar.at), metar));
    for (at, metar) in placed.filter(|(at, _)| shown.contains(*at)).take(REPORTS) {
        let [half, tall] = TRIANGLE_PX;
        let corners = [
            pt(at.x - half, at.y - tall),
            pt(at.x + half, at.y - tall),
            pt(at.x, at.y + tall),
        ];
        c.edged_polygon(&corners, conditions(metar), 1.2, Theme::BLACK);
    }
}

/// A flash about `at`.
pub(crate) fn bolt(c: &mut Canvas<'_>, at: Point, size: f32) {
    let shape = [
        [0.25, -1.0],
        [-0.55, 0.15],
        [-0.02, 0.15],
        [-0.3, 1.0],
        [0.6, -0.2],
        [0.06, -0.2],
    ];
    let shape = shape.map(|[x, y]| pt(at.x + x * size, at.y + y * size));
    c.edged_polygon(&shape, Theme::YELLOW, 1.0, Theme::BLACK);
}

/// The lightning strikes, one flash for all of a region. Where the map shows more regions
/// than can be drawn they are taken larger, so that no storm on it is without a flash.
pub(crate) fn strikes(c: &mut Canvas<'_>, map: &MapProjection, places: &[LatLon]) {
    let placed = places
        .iter()
        .map(|place| (place, map.project(place.lat_deg, place.lon_deg)));
    let on_map: Vec<_> = placed.filter(|(_, at)| map.rect.contains(*at)).collect();
    let mut side_deg = REGION_DEG;
    let flashes = loop {
        let region = |place: &LatLon| {
            [place.lat_deg, place.lon_deg].map(|deg| (deg / side_deg).floor() as i64)
        };
        let of_region: BTreeMap<_, _> = on_map
            .iter()
            .map(|(place, at)| (region(place), *at))
            .collect();
        if of_region.len() <= FLASHES {
            break of_region;
        }
        side_deg *= 1.25;
    };
    for at in flashes.into_values() {
        bolt(c, at, 9.0);
    }
}
