//! What is seen while a map cannot be drawn.

use sim3x_avionics::sensed::Sensed;

use super::ground::{maps, settle};
use super::*;

/// Shares of the screen, from the left, the top, to the right and to the bottom.
type Part = [f64; 4];

/// The bar along the top, the engine's gauges and the flight instruments.
const INSTRUMENTS: Part = [0.0, 0.0, 0.48, 1.0];
/// Beneath the horizon, clear of the tapes: the altitude's has a brown ground of its own.
const BENEATH: Part = [0.21, 0.42, 0.45, 0.52];
/// The ground of the map, clear of what stands along its edges.
const MAP: Part = [0.66, 0.3, 0.92, 0.8];
/// The terrain alert below its title, at the foot of the map (page 222).
const ALERT: Part = [0.564, 0.78, 0.684, 0.94];

/// The pixels of `part` of the screen, row by row.
fn part(bench: &Bench, [left, top, right, bottom]: Part) -> Vec<[u8; 3]> {
    let seen = bench.seen();
    let [width, height] = bench.panel.screen().1;
    let along = |size: u32, share: f64| (f64::from(size) * share) as u32;
    let across = along(width, left)..along(width, right);
    let rows = along(height, top)..along(height, bottom);
    let places = rows.flat_map(|y| across.clone().map(move |x| [x, y]));
    places.map(|at| seen.at(at)).collect()
}

/// The share of `part` of the screen whose colour `is_it` accepts.
fn share(bench: &Bench, of: Part, is_it: impl Fn([u8; 3]) -> bool) -> f64 {
    let pixels = part(bench, of);
    let counted = pixels.iter().filter(|pixel| is_it(**pixel)).count();
    counted as f64 / pixels.len() as f64
}

fn is_black(pixel: [u8; 3]) -> bool {
    pixel == [0; 3]
}

/// The red of the crosses and of terrain above the aircraft.
fn is_red([red, green, blue]: [u8; 3]) -> bool {
    red > 150 && green < 60 && blue < 60
}

/// The brown of the attitude indicator's plain ground.
fn is_brown(pixel: [u8; 3]) -> bool {
    let [red, green, blue] = pixel.map(i32::from);
    red > green + 15 && green > blue + 15
}

/// Whether the map is crossed out over black: the lines and the symbols take little of it.
fn is_crossed_out(bench: &Bench) -> bool {
    share(bench, MAP, is_red) > 0.005 && share(bench, MAP, is_black) > 0.7
}

/// Has the sensors err as `fault` says from now on.
fn with_fault(bench: &mut Bench, fault: fn(&mut Sensed)) {
    bench.flier.fault = fault;
    bench.flier.fly(0.1);
}

fn below_the_sea(sensed: &mut Sensed, altitude_ft: f64) {
    if let Some(fix) = &mut sensed.gps {
        fix.altitude_ft = altitude_ft;
    }
}

/// The satellites may give a height far below the sea that the avionics still believe and
/// from which the maps refuse to look ahead. The attitude indicator is without a sky and a
/// ground in no step, the other maps go on, and so does the alert.
#[test]
fn a_view_ahead_that_cannot_be_drawn_leaves_blue_over_brown_at_once() {
    let mut bench = Bench::new();
    let maps = maps(&bench.gpu);
    bench.panel.use_maps(Some(maps));
    // Near an airport there would be no alert.
    bench.flier.at = bench.flier.at.moved(0.0, 120.0);
    with_fault(&mut bench, |sensed| below_the_sea(sensed, -1_400.0));
    bench.flier.fly(2.0);
    bench.draw();
    settle(&mut bench, "at first");
    assert_eq!(bench.panel.failure(), None);
    assert!(share(&bench, BENEATH, is_brown) < 0.02, "the view ahead");
    assert!(share(&bench, ALERT, is_red) > 0.3, "the alert");

    with_fault(&mut bench, |sensed| below_the_sea(sensed, -1_600.0));
    for step in ["the step it fails in", "the next"] {
        bench.draw();
        let why = bench.panel.failure().unwrap_or_default();
        assert!(why.contains("terrain-ahead"), "{step}: {why}");
        let plain = share(&bench, BENEATH, is_brown);
        assert!(plain > 0.5, "{step}: {plain} brown");
        assert!(share(&bench, ALERT, is_red) > 0.3, "{step}: the alert");
        assert!(!is_crossed_out(&bench), "{step}: the map is well");
    }

    with_fault(&mut bench, |_| {});
    bench.draw();
    assert_eq!(bench.panel.failure(), None);
    settle(&mut bench, "above the sea again");
    assert!(share(&bench, BENEATH, is_brown) < 0.02, "the view is back");
}

/// Puts the aircraft at the latitude `degrees`, past the avionics, which let no place through
/// that is not on Earth.
fn put_at_latitude(bench: &mut Bench, degrees: f64) {
    let suite = &mut bench.flier.suite;
    for fix in [&mut suite.sensed.gps, &mut suite.flight.last_fix] {
        fix.as_mut().unwrap().at.lat_deg = degrees;
    }
}

/// An old map looks like the present one. It goes in the very step its drawing fails, and
/// nothing else on the screen changes.
#[test]
fn a_map_that_cannot_be_drawn_goes_at_once_and_the_instruments_go_on() {
    let mut bench = Bench::new();
    // The ground ahead would fail with it and change the colours behind the instruments.
    bench.flier.suite.settings.pfd.synthetic_vision = false;
    let maps = maps(&bench.gpu);
    bench.panel.use_maps(Some(maps));
    bench.draw();
    settle(&mut bench, "at first");
    assert_eq!(bench.panel.failure(), None);
    let black = share(&bench, MAP, is_black);
    assert!(black < 0.1, "{black} of the ground is black");
    let instruments = part(&bench, INSTRUMENTS);

    let there = bench.flier.suite.sensed.gps.unwrap().at.lat_deg;
    put_at_latitude(&mut bench, f64::NAN);
    for step in ["the step it fails in", "the next", "the one after"] {
        bench.draw();
        let why = bench.panel.failure().unwrap_or_default();
        assert!(why.contains("cannot look where it is asked to"), "{why}");
        assert!(is_crossed_out(&bench), "{step}");
        let still = part(&bench, INSTRUMENTS) == instruments;
        assert!(still, "{step}: the instruments changed");
    }

    put_at_latitude(&mut bench, there);
    bench.draw();
    assert_eq!(bench.panel.failure(), None);
    let black = share(&bench, MAP, is_black);
    assert!(black < 0.1, "{black}: it is back with its first picture");
}

/// Black ground with symbols on it looks like the open sea.
#[test]
fn a_panel_with_nothing_to_draw_its_maps_crosses_them_out() {
    let mut bench = Bench::new();
    bench.panel.use_maps(None);
    bench.draw();
    assert!(is_crossed_out(&bench));
    assert!(share(&bench, BENEATH, is_brown) > 0.5, "blue over brown");
    assert_eq!(bench.panel.failure(), None, "the host told why it has none");
}
