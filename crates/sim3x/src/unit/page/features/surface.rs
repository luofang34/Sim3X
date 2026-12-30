//! The ground of an airport at the pointer.

use sim_glass::{MapProjection, Point};

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{SurfaceKind, SurfacePart};
use sim3x_flight_chart::Wanted as _;

use super::super::super::View;
use super::super::super::act::Page;
use super::super::super::detail::Shows;
use super::found::{from_line, inside};

/// How far from the pointer the letters of a taxiway still count as touched, pixels.
const LETTERS_PX: f32 = 16.0;
/// How far a hold line does.
const LINE_PX: f32 = 12.0;

/// What of the airport's ground lies at the place `at`: what a pilot must heed first.
pub(super) fn found<'a>(view: &View<'a>, map: &MapProjection, at: LatLon) -> Vec<&'a SurfacePart> {
    // The other pages do not draw it.
    let drawn = matches!(view.state.page, Page::Map | Page::Waypoint);
    if !drawn || !Shows::on(view, map).diagrams() {
        return Vec::new();
    }
    let parts = &view.cache.around.surface;
    let here = Here { map, at };
    let mut found: Vec<&SurfacePart> = Vec::new();
    for kind in [
        SurfaceKind::HoldLine,
        SurfaceKind::InstrumentHoldLine,
        SurfaceKind::HotSpot,
        SurfaceKind::TaxiwayName,
        SurfaceKind::Taxiway,
        SurfaceKind::DeicingPad,
        SurfaceKind::Building,
        SurfaceKind::Ramp,
    ] {
        // Pavement needs no second mention beside its letters.
        let lettered = |part: &&SurfacePart| part.kind == SurfaceKind::TaxiwayName;
        if kind == SurfaceKind::Taxiway && found.iter().any(lettered) {
            continue;
        }
        let of_kind = parts.iter().filter(|part| part.kind == kind);
        let mut touched: Vec<_> = of_kind
            .filter_map(|part| Some((here.touches(part)?, part)))
            .collect();
        touched.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, part) in touched {
            let known = |other: &&SurfacePart| other.kind == kind && other.name == part.name;
            if !found.iter().any(known) {
                found.push(part);
            }
        }
    }
    found
}

/// The place of the pointer.
struct Here<'a> {
    map: &'a MapProjection,
    at: LatLon,
}

impl Here<'_> {
    fn place(&self, at: LatLon) -> Point {
        self.map.project(at.lat_deg, at.lon_deg)
    }

    /// How far off the pointer `part` is in pixels, when it is near enough to be meant.
    fn touches(&self, part: &SurfacePart) -> Option<f32> {
        let pointer = self.place(self.at);
        match part.kind {
            SurfaceKind::HoldLine | SurfaceKind::InstrumentHoldLine => {
                let along = part.outlines.iter().flat_map(|line| {
                    let ends = line.iter().zip(line.iter().skip(1));
                    ends.map(|(a, b)| from_line(pointer, [*a, *b].map(|at| self.place(at))))
                });
                Some(along.fold(f32::INFINITY, f32::min)).filter(|px| *px < LINE_PX)
            }
            SurfaceKind::TaxiwayName => {
                let place = self.place(*part.outlines.first()?.first()?);
                let px = (place.x - pointer.x).hypot(place.y - pointer.y);
                Some(px).filter(|px| *px < LETTERS_PX)
            }
            SurfaceKind::Taxiway
            | SurfaceKind::Ramp
            | SurfaceKind::DeicingPad
            | SurfaceKind::Building
            | SurfaceKind::HotSpot => {
                // A place in a hole lies inside two outlines.
                let around = part.outlines.iter().filter(|line| inside(line, self.at));
                (around.count() % 2 == 1).then_some(0.0)
            }
        }
    }
}

const fn kind(part: &SurfacePart) -> &'static str {
    match part.kind {
        SurfaceKind::Taxiway | SurfaceKind::TaxiwayName => "Taxiway",
        SurfaceKind::Ramp => "Ramp",
        SurfaceKind::DeicingPad => "Deicing Pad",
        SurfaceKind::Building => "Building",
        SurfaceKind::HotSpot => "Hot Spot",
        SurfaceKind::HoldLine => "Hold Line",
        SurfaceKind::InstrumentHoldLine => "ILS Hold Line",
    }
}

/// What it is, and its name: the kind again when it has none.
pub(super) fn named(part: &SurfacePart) -> (&'static str, String) {
    let kind = kind(part);
    let name = match part.kind {
        _ if part.name.is_empty() => kind.to_owned(),
        SurfaceKind::HoldLine | SurfaceKind::InstrumentHoldLine => format!("RWY {}", part.name),
        _ => part.name.clone(),
    };
    (kind, name)
}

/// The lines of the box over the map.
pub(super) fn lines(part: &SurfacePart) -> Vec<String> {
    let (kind, name) = named(part);
    let first = if name == kind {
        name
    } else {
        format!("{kind} {name}")
    };
    let note = Some(part.note.clone()).filter(|note| !note.is_empty());
    std::iter::once(first).chain(note).collect()
}
