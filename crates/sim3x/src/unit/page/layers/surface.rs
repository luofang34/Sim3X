//! Hold lines, hot spots, taxiway letters and names of buildings on the ground of an airport.

use sim_glass::{Canvas, MapProjection, PageCaps, Point, Rect, Rgba8, Theme};

use avionics_base::earth::LatLon;
use avionics_base::navdata::SurfaceKind;

use super::super::super::style::bold;
use super::{Room, may_show, traced};

const HOT_SPOT: Rgba8 = Rgba8::rgb(226, 58, 214);
const HOLD_LINE: Rgba8 = Rgba8::rgb(250, 214, 30);
/// Between two plates with the same letters or the same name, pixels.
const REPEATED_PX: f32 = 150.0;
/// The most parts drawn of a kind. The largest airports have fewer in view.
const MOST: usize = 240;

/// A part of the ground of an airport, lent for one picture.
#[derive(Debug, PartialEq)]
pub(crate) struct Part<'a, O> {
    /// What it is.
    pub(crate) kind: SurfaceKind,
    /// The letters of a taxiway, the name of a building; empty where it has none.
    pub(crate) name: &'a str,
    /// Its outlines, or its lines.
    pub(crate) outlines: &'a [O],
}

/// What a chart marks of the `parts` of the ground of the airports near. The host draws the
/// pavement itself beneath the map.
pub(crate) fn surface<O: AsRef<[LatLon]>>(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    parts: &[Part<'_, O>],
    room: &mut Room,
) {
    let lines = |kinds: &'static [SurfaceKind]| {
        let of_kind = parts.iter().filter(|part| kinds.contains(&part.kind));
        let outlines = of_kind.flat_map(|part| part.outlines);
        let traced = outlines.map(|outline| traced(map, outline.as_ref()));
        traced.filter(|line| may_show(line, map.rect)).take(MOST)
    };
    for line in lines(&[SurfaceKind::HoldLine, SurfaceKind::InstrumentHoldLine]) {
        c.path(&line, 4.6, Theme::BLACK);
        c.path(&line, 2.6, HOLD_LINE);
    }
    for mut outline in lines(&[SurfaceKind::HotSpot]) {
        outline.extend(outline.first().copied());
        c.path(&outline, 2.4, HOT_SPOT);
    }
    // Who taxies needs the letters more than the names.
    for kind in [SurfaceKind::TaxiwayName, SurfaceKind::Building] {
        let named = parts.iter().filter(|part| part.kind == kind);
        names(c, map, room, named);
    }
}

/// The middle between the outermost corners of `part`.
fn middle<O: AsRef<[LatLon]>>(part: &Part<'_, O>) -> Option<LatLon> {
    let mut corners = part.outlines.iter().flat_map(AsRef::as_ref);
    let first = *corners.next()?;
    let [low, high] = corners.fold([first, first], |[low, high], at| {
        [
            LatLon::new(low.lat_deg.min(at.lat_deg), low.lon_deg.min(at.lon_deg)),
            LatLon::new(high.lat_deg.max(at.lat_deg), high.lon_deg.max(at.lon_deg)),
        ]
    });
    Some(LatLon::new(
        f64::midpoint(low.lat_deg, high.lat_deg),
        f64::midpoint(low.lon_deg, high.lon_deg),
    ))
}

/// The letters of taxiways, or the names of buildings, with a dark edge, where there is room,
/// and the same ones only so often.
fn names<'a, O: AsRef<[LatLon]> + 'a>(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    room: &mut Room,
    parts: impl Iterator<Item = &'a Part<'a, O>>,
) {
    let style = bold(PageCaps::SMALL, Theme::WHITE);
    let mut placed: Vec<(&str, Point)> = Vec::new();
    for part in parts.filter(|part| !part.name.is_empty()) {
        let Some(place) = middle(part) else {
            continue;
        };
        let at = map.project(place.lat_deg, place.lon_deg);
        let near = |(name, other): &(&str, Point)| {
            *name == part.name && (other.x - at.x).hypot(other.y - at.y) < REPEATED_PX
        };
        if !map.rect.contains(at) || placed.iter().any(near) || placed.len() >= MOST {
            continue;
        }
        let plate = Rect::centred(at, c.width(style, part.name) + 5.0, 14.0);
        if room.take(plate) {
            c.rimmed_text(plate.centre(), style, (1.8, Theme::BLACK), part.name);
            placed.push((part.name, at));
        }
    }
}
