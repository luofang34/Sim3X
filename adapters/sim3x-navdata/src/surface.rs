//! Taxiways, ramps, buildings, hot spots and hold lines, from a compiled archive of airport
//! surfaces.
//!
//! The archive has the ground of thousands of airports down to the stripes on the pavement
//! and is far larger than all the other data together. So only its list of tiles is held in
//! memory, and the few tiles a map looks at are read from the file each time they are asked
//! for.

#[cfg(test)]
mod real_file;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::Path;

use i_overlay::core::fill_rule::FillRule;
use i_overlay::float::simplify::SimplifyShape;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{SurfaceKind, SurfacePart};

use crate::archive::{Archive, Damage, OnDisk, Payload};
use crate::error::NavDataError;
use crate::vector_tile::{Feature, Shape, layers};

/// The level read. It has all that is kept here, true to half a metre, and most airports
/// lie on one or two of its tiles.
const ZOOM: u8 = 13;
/// The most tiles read for one map. A map wide enough for more shows no taxiways.
const TILES: usize = 24;
/// Hold lines nearer together than this are the stripes of one marking, metres.
const SAME_LINE_M: f64 = 4.0;

/// The airport surfaces of an archive.
#[derive(Clone)]
pub(crate) struct AirportSurfaces {
    archive: Archive<OnDisk>,
    tiles: BTreeMap<[u32; 2], Payload>,
    cycle: String,
}

/// What the tiles have of a hot spot, or of the buildings of an airport with the same name.
#[derive(Debug, Default)]
struct Pieces {
    note: String,
    outlines: Vec<Vec<[f64; 2]>>,
}

/// What the edges of the tiles cut, by the airports and the names.
#[derive(Debug, Default)]
struct Cut {
    hot_spots: BTreeMap<[String; 2], Pieces>,
    buildings: BTreeMap<[String; 2], Pieces>,
}

fn damaged(detail: Damage) -> NavDataError {
    NavDataError::AirportSurface { detail }
}

impl AirportSurfaces {
    /// Reads the list of tiles of the archive at `path`.
    pub(crate) fn open_blocking(path: &Path) -> Result<Self, NavDataError> {
        let archive = Archive::open_blocking(OnDisk::at(path)).map_err(damaged)?;
        let tiles = archive.places_blocking(ZOOM).map_err(damaged)?;
        Ok(Self {
            tiles: tiles.into_iter().collect(),
            cycle: archive.cycle_blocking().map_err(damaged)?,
            archive,
        })
    }

    /// The cycle of the archive.
    pub(crate) fn cycle(&self) -> &str {
        &self.cycle
    }

    /// What lies between the south-west and the north-east corner, and a little beyond.
    pub(crate) fn between_blocking(&self, corners: [LatLon; 2]) -> Vec<SurfacePart> {
        let mut found = Vec::new();
        let mut cut = Cut::default();
        for (tile, payload) in self.touched(corners) {
            let read = self.archive.unpacked_blocking(payload);
            let read = read.and_then(|bytes| collect(&bytes, tile, &mut found, &mut cut));
            if let Err(error) = read {
                tracing::warn!(%error, ?tile, "a tile of an airport's surface is left out");
            }
        }
        found.extend(cut.hot_spots.into_iter().map(hot_spot));
        found.extend(cut.buildings.into_iter().flat_map(buildings));
        found
    }

    fn touched(&self, corners: [LatLon; 2]) -> Vec<([u32; 2], Payload)> {
        let [[west, south], [east, north]] = corners.map(on_square);
        let side = f64::from(1_u32 << ZOOM);
        let columns = (west * side) as u32..=(east * side) as u32;
        let rows = (north * side) as u32..=(south * side) as u32;
        let inside = self.tiles.range([*columns.start(), 0]..);
        let inside = inside.take_while(|([x, _], _)| x <= columns.end());
        inside
            .filter(|([_, y], _)| rows.contains(y))
            .map(|(tile, payload)| (*tile, *payload))
            .take(TILES)
            .collect()
    }
}

/// A place on the Mercator square.
fn on_square(at: LatLon) -> [f64; 2] {
    let y = at.lat_deg.to_radians().tan().asinh() / std::f64::consts::PI;
    [(at.lon_deg + 180.0) / 360.0, (1.0 - y) / 2.0]
}

fn place([x, y]: [f64; 2]) -> LatLon {
    let lat = ((1.0 - 2.0 * y) * std::f64::consts::PI).sinh().atan();
    LatLon::new(lat.to_degrees(), x * 360.0 - 180.0)
}

/// What a feature of the archive is, and the key of its name.
fn kind(layer: &str, feature: &Feature<'_>) -> Option<(SurfaceKind, &'static str)> {
    let kind = feature.words.get("kind").copied()?;
    Some(match (layer, kind, feature.shape) {
        ("pavement", "taxiway", Shape::Areas) => (SurfaceKind::Taxiway, "name"),
        ("pavement", "apron", Shape::Areas) => (SurfaceKind::Ramp, "name"),
        ("pavement", "building", Shape::Areas) => (SurfaceKind::Building, "name"),
        ("special", "deicing_pad", Shape::Areas) => (SurfaceKind::DeicingPad, "label"),
        ("special", "hotspot", Shape::Areas) => (SurfaceKind::HotSpot, "label"),
        ("markings_line", "hold_short_solid", Shape::Lines) => (SurfaceKind::HoldLine, "freq"),
        ("markings_line", "ils_hold_line", Shape::Lines) => {
            (SurfaceKind::InstrumentHoldLine, "freq")
        }
        ("labels", "taxiway", Shape::Points) => (SurfaceKind::TaxiwayName, "name"),
        _ => return None,
    })
}

/// Adds what is on a tile. Tiles overlap a little: a place or a line counts where its middle
/// lies, and the pieces of a hot spot or a building are kept to be joined. A building
/// without a name is left out: the host draws them all beneath the map.
fn collect(
    bytes: &[u8],
    [x, y]: [u32; 2],
    found: &mut Vec<SurfacePart>,
    cut: &mut Cut,
) -> Result<(), Damage> {
    let side = f64::from(1_u32 << ZOOM);
    let square = |[u, v]: [f64; 2]| [(f64::from(x) + u) / side, (f64::from(y) + v) / side];
    for layer in layers(bytes)? {
        for feature in layer.features()? {
            let Some((kind, name)) = kind(layer.name, &feature) else {
                continue;
            };
            let word = |key| feature.words.get(key).copied().unwrap_or_default();
            let mut parts = feature.parts()?;
            if feature.shape != Shape::Areas {
                parts.retain(|part| is_on_tile(part));
            }
            if parts.is_empty() {
                continue;
            }
            let parts = parts.into_iter().map(|part| part.into_iter().map(square));
            let whole = match kind {
                SurfaceKind::HotSpot => Some(&mut cut.hot_spots),
                SurfaceKind::Building => Some(&mut cut.buildings),
                _ => None,
            };
            if let Some(whole) = whole {
                if kind == SurfaceKind::HotSpot || !word(name).is_empty() {
                    let key = [word("icao"), word(name)].map(str::to_owned);
                    let pieces = whole.entry(key).or_default();
                    word("cs_text").clone_into(&mut pieces.note);
                    pieces.outlines.extend(parts.map(Iterator::collect));
                }
                continue;
            }
            let part = SurfacePart {
                kind,
                name: word(name).to_owned(),
                note: String::new(),
                outlines: parts.map(|part| part.map(place).collect()).collect(),
            };
            if !is_known(found, &part) {
                found.push(part);
            }
        }
    }
    Ok(())
}

/// Whether the middle of `part` lies on the tile itself.
fn is_on_tile(part: &[[f64; 2]]) -> bool {
    let count = part.len().max(1) as f64;
    let [u, v] = part
        .iter()
        .fold([0.0, 0.0], |[u, v], at| [u + at[0], v + at[1]]);
    (0.0..1.0).contains(&(u / count)) && (0.0..1.0).contains(&(v / count))
}

/// Whether `part` is another stripe of a hold line that has been found.
fn is_known(found: &[SurfacePart], part: &SurfacePart) -> bool {
    let middle = |part: &SurfacePart| {
        let line = part.outlines.first()?;
        let (from, to) = (line.first()?, line.last()?);
        Some(LatLon::new(
            (from.lat_deg + to.lat_deg) / 2.0,
            (from.lon_deg + to.lon_deg) / 2.0,
        ))
    };
    if !matches!(
        part.kind,
        SurfaceKind::HoldLine | SurfaceKind::InstrumentHoldLine
    ) {
        return false;
    }
    let Some(here) = middle(part) else {
        return true;
    };
    let near = |other: &SurfacePart| {
        let apart = middle(other).map(|there| there.distance_nm(here) * 1_852.0);
        apart.is_some_and(|m| m < SAME_LINE_M)
    };
    found
        .iter()
        .any(|other| other.kind == part.kind && other.name == part.name && near(other))
}

/// The outlines on the ground of a shape.
fn outlines(shape: Vec<Vec<[f64; 2]>>) -> impl Iterator<Item = Vec<LatLon>> {
    let outlines = shape.into_iter();
    outlines.map(|outline| outline.into_iter().map(place).collect())
}

/// A hot spot out of the pieces the tiles cut it into.
fn hot_spot(([_, name], pieces): ([String; 2], Pieces)) -> SurfacePart {
    // Pieces are wound alike, so where two overlap is still inside.
    let shapes = pieces.outlines.simplify_shape(FillRule::NonZero);
    SurfacePart {
        kind: SurfaceKind::HotSpot,
        name,
        note: pieces.note,
        outlines: shapes.into_iter().flat_map(outlines).collect(),
    }
}

/// The buildings of an airport with the same name, each whole again.
fn buildings(([_, name], pieces): ([String; 2], Pieces)) -> Vec<SurfacePart> {
    let shapes = pieces.outlines.simplify_shape(FillRule::NonZero);
    let building = |shape| SurfacePart {
        kind: SurfaceKind::Building,
        name: name.clone(),
        note: String::new(),
        outlines: outlines(shape).collect(),
    };
    shapes.into_iter().map(building).collect()
}
