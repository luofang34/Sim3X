use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{SurfaceKind, SurfacePart};

use super::AirportSurfaces;
use crate::error::NavDataError;
use crate::fixtures::{Directory, Mark, surface_archive};

/// At the level read a tile ends at 75.5859375 degrees west: this airport lies across it.
const EDGE_LON: f64 = -75.585_937_5;
const LAT: f64 = 39.68;
const AROUND: [LatLon; 2] = [LatLon::new(39.66, -75.61), LatLon::new(39.70, -75.56)];

/// The corners of an area from the south-west, a hundredth of a degree wide and high.
fn area([lat, lon]: [f64; 2]) -> Vec<[f64; 2]> {
    let (north, east) = (lat + 0.01, lon + 0.01);
    vec![[lat, lon], [north, lon], [north, east], [lat, east]]
}

fn mark(
    layer: &'static str,
    kind: &'static str,
    name: (&'static str, &'static str),
    shape: u64,
    points: Vec<[f64; 2]>,
) -> Mark {
    let words = vec![("kind", kind), ("icao", "KTST"), name];
    Mark {
        layer,
        words,
        shape,
        points,
    }
}

fn hot_spot() -> Mark {
    let corners = area([LAT, EDGE_LON - 0.004]);
    let mut spot = mark("special", "hotspot", ("label", "HS1"), 3, corners);
    spot.words.push(("cs_text", "Wide pavement."));
    spot
}

/// A line north to south, `east` degrees from the tile's edge.
fn hold_line(kind: &'static str, runway: &'static str, east: f64) -> Mark {
    let lon = EDGE_LON + east;
    let points = vec![[LAT, lon], [LAT + 0.000_3, lon]];
    mark("markings_line", kind, ("freq", runway), 2, points)
}

fn read(marks: &[Mark], name: &str) -> (Directory, AirportSurfaces) {
    let directory = Directory::new(name);
    let path = directory.write("airport_surface.pmtiles", &surface_archive(marks));
    let read = AirportSurfaces::open_blocking(&path).expect("the fixture is an archive");
    (directory, read)
}

fn of_kind(parts: &[SurfacePart], kind: SurfaceKind) -> Vec<&SurfacePart> {
    parts.iter().filter(|part| part.kind == kind).collect()
}

#[test]
fn a_hot_spot_cut_by_the_edge_of_a_tile_has_one_whole_outline() {
    let (_kept, surfaces) = read(&[hot_spot()], "hot-spot");
    assert_eq!(surfaces.cycle(), "2612");
    let parts = surfaces.between_blocking(AROUND);
    let [spot] = &parts[..] else {
        panic!("{parts:?}");
    };
    assert_eq!(
        (spot.kind, spot.name.as_str()),
        (SurfaceKind::HotSpot, "HS1")
    );
    assert_eq!(spot.note, "Wide pavement.");
    let [outline] = &spot.outlines[..] else {
        panic!("{spot:?}");
    };
    assert_eq!(outline.len(), 4, "{outline:?}");
    for corner in area([LAT, EDGE_LON - 0.004]) {
        let corner = LatLon::new(corner[0], corner[1]);
        let nearest = outline.iter().map(|at| at.distance_nm(corner) * 1_852.0);
        assert!(nearest.fold(f64::INFINITY, f64::min) < 1.0, "{outline:?}");
    }
}

#[test]
fn the_stripes_of_a_hold_line_are_one_and_each_line_is_found_once() {
    // Two stripes a metre apart in the overlap of two tiles, and another taxiway's line.
    let (_kept, surfaces) = read(
        &[
            hold_line("hold_short_solid", "9-27", 0.000_10),
            hold_line("hold_short_solid", "9-27", 0.000_11),
            hold_line("hold_short_dash", "9-27", 0.000_12),
            hold_line("hold_short_solid", "9-27", 0.002),
            hold_line("ils_hold_line", "", 0.003),
        ],
        "hold-lines",
    );
    let parts = surfaces.between_blocking(AROUND);
    let lines = of_kind(&parts, SurfaceKind::HoldLine);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines.iter().all(|line| line.name == "9-27"));
    assert_eq!(of_kind(&parts, SurfaceKind::InstrumentHoldLine).len(), 1);
    let line = &lines[0].outlines[0];
    assert!((line[0].lat_deg - LAT).abs() < 1e-5, "{line:?}");
}

#[test]
fn taxiways_have_their_pavement_and_their_letters() {
    let letters = |name, east: f64| {
        let points = vec![[LAT, EDGE_LON + east]];
        mark("labels", "taxiway", ("name", name), 1, points)
    };
    let (_kept, surfaces) = read(
        &[
            mark(
                "pavement",
                "taxiway",
                ("name", ""),
                3,
                area([LAT, EDGE_LON]),
            ),
            mark("pavement", "apron", ("name", ""), 3, area([LAT, -75.6])),
            mark("pavement", "building", ("name", ""), 3, area([LAT, -75.6])),
            letters("A", 0.000_1),
            letters("K4", 0.004),
        ],
        "taxiways",
    );
    let parts = surfaces.between_blocking(AROUND);
    let letters = of_kind(&parts, SurfaceKind::TaxiwayName);
    let mut names: Vec<&str> = letters.iter().map(|part| part.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["A", "K4"]);
    assert!(!of_kind(&parts, SurfaceKind::Taxiway).is_empty());
    assert_eq!(of_kind(&parts, SurfaceKind::Ramp).len(), 1);
}

fn building(name: &'static str, east: f64) -> Mark {
    let corners = area([LAT, EDGE_LON + east]);
    mark("pavement", "building", ("name", name), 3, corners)
}

#[test]
fn buildings_with_a_name_are_whole_and_apart_from_others_of_that_name() {
    let marks = [
        building("TERMINAL", -0.004),
        // Another, away from the first.
        building("TERMINAL", 0.012),
        building("", -0.018),
    ];
    let (_kept, surfaces) = read(&marks, "buildings");
    let parts = surfaces.between_blocking(AROUND);
    let found = of_kind(&parts, SurfaceKind::Building);
    assert_eq!((found.len(), parts.len()), (2, 2), "{parts:?}");
    for part in found {
        assert_eq!((part.name.as_str(), part.note.as_str()), ("TERMINAL", ""));
        let [outline] = &part.outlines[..] else {
            panic!("the edge of a tile cuts it: {part:?}");
        };
        assert_eq!(outline.len(), 4, "{outline:?}");
    }
}

#[test]
fn only_what_a_map_looks_at_is_read() {
    let (_kept, surfaces) = read(&[hot_spot()], "far-away");
    let far = AROUND.map(|at| LatLon::new(at.lat_deg + 1.0, at.lon_deg));
    assert!(surfaces.between_blocking(far).is_empty());
}

#[test]
fn a_damaged_archive_of_surfaces_is_refused() {
    let whole = surface_archive(&[hot_spot()]);
    let directory = Directory::new("damaged");
    for (name, bytes) in [("empty", &[][..]), ("cut", &whole[..200])] {
        let path = directory.write(name, bytes);
        let refused = AirportSurfaces::open_blocking(&path);
        assert!(matches!(
            refused.err(),
            Some(NavDataError::AirportSurface { .. })
        ));
    }
    // One whose tiles are cut off is found out as they are read, and shows nothing.
    let path = directory.write("tiles", &whole[..whole.len() - 40]);
    let surfaces = AirportSurfaces::open_blocking(&path).expect("its list is whole");
    assert!(surfaces.between_blocking(AROUND).len() <= 1);
}
