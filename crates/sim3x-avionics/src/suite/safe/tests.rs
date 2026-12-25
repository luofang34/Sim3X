//! Which of the published altitudes count at a place and along a leg.

use alloc::vec::Vec;

use super::SafeAltitudes;
use crate::demo::{Flier, World};
use crate::earth::LatLon;

/// A database with these squares alone, each by its south-west corner.
fn world(squares: &[([i16; 2], f64)]) -> World {
    World {
        grid: squares.to_vec(),
        ..World::default()
    }
}

/// The altitude around `at`.
fn around(at: LatLon, squares: &[([i16; 2], f64)]) -> Option<f64> {
    SafeAltitudes::from(at, None, &world(squares)).around_ft
}

const FOUR: [([i16; 2], f64); 4] = [
    ([39, -76], 1_000.0),
    ([39, -75], 2_000.0),
    ([40, -76], 3_000.0),
    ([40, -75], 2_500.0),
];

#[test]
fn where_four_squares_meet_the_highest_counts() {
    let corner = LatLon::new(40.0, -75.0);
    assert_eq!(around(corner, &FOUR), Some(3_000.0));
    assert_eq!(around(LatLon::new(39.5, -74.5), &FOUR), Some(2_000.0));
    assert_eq!(around(LatLon::new(39.5, -75.5), &FOUR), Some(1_000.0));
}

#[test]
fn a_square_counts_up_to_ten_miles_from_its_nearest_edge() {
    let north = |nm| LatLon::new(40.0, -75.5).moved(180.0, nm);
    let east = |nm| LatLon::new(39.5, -75.0).moved(270.0, nm);
    // Toward a corner the way is the longer one.
    let corner = |nm| LatLon::new(40.0, -75.0).moved(225.0, nm);
    assert_eq!(around(north(9.95), &FOUR), Some(3_000.0));
    assert_eq!(around(north(10.05), &FOUR), Some(1_000.0));
    assert_eq!(around(east(9.95), &FOUR), Some(2_000.0));
    assert_eq!(around(east(10.05), &FOUR), Some(1_000.0));
    let mut across = FOUR;
    across[3].1 = 9_000.0;
    assert_eq!(around(corner(9.95), &across), Some(9_000.0));
    assert_eq!(around(corner(10.05), &across), Some(3_000.0));
}

#[test]
fn the_squares_go_on_beyond_the_180th_meridian() {
    let squares = [([52, 179], 4_000.0), ([52, -180], 6_000.0)];
    let [west, east] = [179.95, -179.95].map(|lon| LatLon::new(52.5, lon));
    assert_eq!(around(west, &squares), Some(6_000.0));
    assert_eq!(around(east, &squares), Some(6_000.0));
    assert_eq!(around(LatLon::new(52.5, 179.5), &squares), Some(4_000.0));
    assert_eq!(around(LatLon::new(52.5, -179.5), &squares), Some(6_000.0));
}

#[test]
fn a_square_without_an_altitude_leaves_none() {
    let three = &FOUR[..3];
    assert_eq!(around(LatLon::new(40.0, -75.0), three), None);
    assert_eq!(around(LatLon::new(39.95, -75.5), three), Some(3_000.0));
    assert_eq!(around(LatLon::new(45.0, -75.0), three), None);
}

#[test]
fn along_a_leg_every_square_beside_it_counts() {
    let along = |south, west| ([south, west], if west == -73 { 7_000.0 } else { 2_000.0 });
    let mut squares: Vec<_> = (-77..-70).map(|west| along(39, west)).collect();
    let (start, end) = (LatLon::new(39.5, -75.5), LatLon::new(39.5, -71.5));
    let on_leg = |squares: &[_], end| SafeAltitudes::from(start, end, &world(squares));
    let safe = on_leg(&squares, Some(end));
    assert_eq!(safe.around_ft, Some(2_000.0));
    assert_eq!(safe.route_ft, Some(7_000.0));
    assert_eq!(on_leg(&squares, None).route_ft, None);
    // It ends before that square.
    let near = LatLon::new(39.5, -74.5);
    assert_eq!(on_leg(&squares, Some(near)).route_ft, Some(2_000.0));
    squares.retain(|([_, west], _)| *west != -74);
    let safe = on_leg(&squares, Some(end));
    assert_eq!((safe.around_ft, safe.route_ft), (Some(2_000.0), None));
}

#[test]
fn without_a_position_there_is_no_safe_altitude() {
    let mut flier = Flier::touring();
    flier.fly(6.0);
    let safe = |flier: &Flier| [flier.suite.safe.around_ft, flier.suite.safe.route_ft];
    assert!(safe(&flier).iter().all(Option::is_some));
    flier.fault = |sensed| {
        sensed.gps = None;
        sensed.navigator.fix = None;
        sensed.standby = None;
    };
    flier.fly(0.2);
    assert_eq!(safe(&flier), [None; 2]);
}
