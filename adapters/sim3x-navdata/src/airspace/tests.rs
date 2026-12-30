use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{AirspaceClass, FrequencyUse};

use super::Airspaces;
use crate::error::NavDataError;
use crate::fixtures::{Shelf, airspace_archive};

/// At this level a tile ends at 75.9375 degrees west and at 40.98 degrees north, so all of
/// these are cut into pieces.
const CORNERS: [f64; 4] = [40.6, -76.4, 41.2, -75.6];
const MIDDLE: LatLon = LatLon::new(40.9, -76.0);

fn shelf(part: &'static str, class: &'static str, floor: i32, top: i32) -> Shelf {
    Shelf {
        corners: CORNERS,
        words: vec![
            ("airspace_key", "TST"),
            ("ident", "TST"),
            ("name", "TESTVILLE"),
            ("class", class),
            ("local_type", class),
            ("part", part),
            ("lower_datum", if floor == 0 { "sfc" } else { "msl" }),
            ("upper_datum", "msl"),
        ],
        numbers: vec![("lower_ft", floor), ("upper_ft", top)],
    }
}

fn read(shelves: &[Shelf]) -> Airspaces {
    Airspaces::read(&airspace_archive(shelves)).expect("the fixture is an archive")
}

fn heights(airspaces: &Airspaces) -> Vec<(f64, f64)> {
    let near = airspaces.near(MIDDLE, 1.0, |_| Some(0.0));
    let mut heights: Vec<_> = near.iter().map(|a| (a.floor_ft, a.ceiling_ft)).collect();
    heights.sort_by(|a, b| a.0.total_cmp(&b.0));
    heights
}

#[test]
fn the_pieces_of_an_airspace_are_joined_to_one_outline() {
    let airspaces = read(&[shelf("full", "D", 0, 2_600)]);
    assert_eq!(airspaces.len(), 1);
    assert_eq!(airspaces.cycle(), "2611");
    let near = airspaces.near(MIDDLE, 1.0, |_| Some(0.0));
    assert_eq!(near[0].name, "TESTVILLE");
    assert_eq!(near[0].class, AirspaceClass::D);
    assert_eq!((near[0].floor_ft, near[0].ceiling_ft), (0.0, 2_600.0));
    // Joined it has the four corners it was made with, and no edge of a tile.
    let outline = &near[0].outline;
    let [south, west, north, east] = CORNERS;
    assert_eq!(outline.len(), 4, "{outline:?}");
    for corner in outline {
        let off = |at: f64, edges: [f64; 2]| {
            edges
                .map(|edge| (at - edge).abs())
                .into_iter()
                .fold(1.0, f64::min)
        };
        assert!(off(corner.lat_deg, [south, north]) < 1e-3, "{corner:?}");
        assert!(off(corner.lon_deg, [west, east]) < 1e-3, "{corner:?}");
    }
}

#[test]
fn a_stepped_airspace_is_one_volume_for_each_floor() {
    let with_top = |mut shelf: Shelf| {
        shelf.numbers.push(("sector_upper_ft", 7_000));
        shelf.words.push(("sector_upper_datum", "msl"));
        shelf
    };
    let steps = || {
        [
            shelf("walls", "B", 0, 1_500),
            shelf("floor", "B", 1_500, 3_000),
            shelf("walls", "B", 1_500, 3_000),
            shelf("floor", "B", 3_000, 7_000),
            shelf("roof", "B", 3_000, 7_000),
        ]
    };
    let expected = [(0.0, 7_000.0), (1_500.0, 7_000.0), (3_000.0, 7_000.0)];
    assert_eq!(heights(&read(&steps().map(with_top))), expected);
    // An archive that says only how high each slab goes has the same volumes.
    assert_eq!(heights(&read(&steps())), expected);
}

#[test]
fn a_limit_above_the_ground_is_taken_to_mean_sea_level() {
    let mut low = shelf("full", "MOA", 500, 1_500);
    low.words.push(("lower_datum", "agl"));
    low.words.push(("upper_datum", "agl"));
    let near = read(&[low]).near(MIDDLE, 1.0, |_| Some(1_200.0));
    assert_eq!(near[0].class, AirspaceClass::Military);
    assert_eq!((near[0].floor_ft, near[0].ceiling_ft), (1_700.0, 2_700.0));

    let mut open = shelf("full", "R", 0, 60_000);
    open.words.push(("upper_datum", "unl"));
    let near = read(&[open]).near(MIDDLE, 1.0, |_| Some(1_200.0));
    assert_eq!(near[0].class, AirspaceClass::Restricted);
    assert_eq!(near[0].floor_ft, 1_200.0);
    assert!(near[0].ceiling_ft > 60_000.0);
}

#[test]
fn special_use_areas_keep_their_kind() {
    let kinds = [
        ("P", AirspaceClass::Prohibited),
        ("R", AirspaceClass::Restricted),
        ("W", AirspaceClass::Warning),
        ("A", AirspaceClass::Alert),
        ("MOA", AirspaceClass::Military),
        ("NSA", AirspaceClass::Other),
    ];
    for (code, class) in kinds {
        let near = read(&[shelf("full", code, 0, 9_000)]).near(MIDDLE, 1.0, |_| Some(0.0));
        assert_eq!(near[0].class, class, "{code}");
    }
}

#[test]
fn class_e_is_kept_both_at_the_surface_and_above_it() {
    let spaces = read(&[
        shelf("full", "E", 700, 18_000),
        shelf("full", "E", 0, 2_600),
    ]);
    let near = spaces.near(MIDDLE, 1.0, |_| Some(0.0));
    let mut known: Vec<_> = near.iter().map(|a| (a.class, a.floor_ft)).collect();
    known.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(known, [(AirspaceClass::E, 0.0), (AirspaceClass::E, 700.0)]);
}

#[test]
fn the_areas_beside_the_archive_are_airspaces_like_the_others() {
    let square = "[[40.8,-76.1],[40.8,-75.9],[41.0,-75.9],[41.0,-76.1],[40.8,-76.1]]";
    let area = |name: &str, kind: &str, floor: &str, ceiling: &str| {
        format!(r#"["{name}","{kind}",{floor},{ceiling},{square}]"#)
    };
    let areas = [
        area("TEST TRSA", "TRSA", r#"[2500,"MSL"]"#, r#"[7500,"MSL"]"#),
        area("TEST MODE C", "MODE-C", r#"[0,"SFC"]"#, r#"[10000,"MSL"]"#),
        area("TEST ADIZ", "ADIZ", r#"[0,"SFC"]"#, "null"),
        area("TEST RULES", "SATA", r#"[500,"SFC"]"#, r#"[3000,"MSL"]"#),
    ];
    let file = format!(
        r#"{{"effective":"2026/12/23","areas":[{}]}}"#,
        areas.join(",")
    );
    let mut spaces = read(&[shelf("full", "D", 0, 2_600)]);
    assert_eq!(spaces.add_areas(file.as_bytes()).unwrap(), "2026/12/23");
    let near = spaces.near(MIDDLE, 1.0, |_| Some(300.0));
    let known: Vec<_> = near
        .iter()
        .map(|a| (a.name.as_str(), a.class, a.floor_ft, a.ceiling_ft))
        .collect();
    let expected = [
        ("TEST TRSA", AirspaceClass::RadarService, 2_500.0, 7_500.0),
        ("TEST MODE C", AirspaceClass::ModeCVeil, 300.0, 10_000.0),
        ("TEST ADIZ", AirspaceClass::Identification, 300.0, 100_000.0),
        ("TEST RULES", AirspaceClass::Other, 800.0, 3_000.0),
        ("TESTVILLE", AirspaceClass::D, 300.0, 2_600.0),
    ];
    assert_eq!(known, expected);
    assert_eq!(near[0].outline.len(), 4, "an outline closes by itself");
    assert_eq!(spaces.frequencies(&near[0]), []);
    let refused = spaces.add_areas(b"{\"areas\":[]}");
    assert!(matches!(refused, Err(NavDataError::Airspace { .. })));
}

#[test]
fn an_airspace_is_near_from_its_edge_not_its_middle() {
    let airspaces = read(&[shelf("full", "C", 0, 4_000)]);
    // Its south edge is 40.6 north: six nautical miles from here.
    let south = LatLon::new(40.5, -76.0);
    assert!(airspaces.near(south, 5.5, |_| Some(0.0)).is_empty());
    assert_eq!(airspaces.near(south, 6.5, |_| Some(0.0)).len(), 1);
}

#[test]
fn a_damaged_archive_is_refused() {
    let archive = airspace_archive(&[shelf("full", "D", 0, 2_600)]);
    let half = &archive[..archive.len() / 2];
    let mut scrambled = archive.clone();
    scrambled[130..150].fill(0xff);
    for bytes in [&[][..], half, &scrambled] {
        let refused = Airspaces::read(bytes);
        assert!(matches!(refused, Err(NavDataError::Airspace { .. })));
    }
}

#[test]
fn an_airspace_has_the_frequencies_of_who_controls_it() {
    let mut tower = shelf("full", "D", 0, 2_600);
    let published = "123.95|ATIS|WILMINGTON|;126.00|TWR|WILMINGTON|;\
                     118.35|APCH|PHILADELPHIA|LOW;285.60|APCH|PHILADELPHIA|;?|TWR|X|";
    tower.words.push(("freqs", published));
    let mut silent = shelf("full", "D", 0, 2_600);
    silent.words.push(("airspace_key", "OTHER"));
    silent.words.push(("name", "OTHER"));
    let airspaces = read(&[tower, silent]);
    let near = airspaces.near(MIDDLE, 1.0, |_| Some(0.0));
    let of = |name: &str| {
        let space = near.iter().find(|space| space.name == name).unwrap();
        airspaces.frequencies(space)
    };
    let offered = of("TESTVILLE");
    let called: Vec<_> = offered
        .iter()
        .map(|f| (f.service.as_str(), f.khz))
        .collect();
    // The military one is for no radio here.
    assert_eq!(
        called,
        [
            ("WILMINGTON ATIS", 123_950),
            ("WILMINGTON Tower", 126_000),
            ("PHILADELPHIA Approach", 118_350),
        ]
    );
    let usable = [&offered[0], &offered[1]].map(|offered| offered.usable);
    assert_eq!(
        usable,
        [FrequencyUse::ReceiveOnly, FrequencyUse::TalkAndListen]
    );
    assert_eq!(offered[2].notes, ["Sector: LOW"]);
    assert_eq!(of("OTHER"), []);
}
