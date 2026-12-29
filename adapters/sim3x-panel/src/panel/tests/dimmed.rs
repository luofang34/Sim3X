//! How light the screen is drawn, for an eye that is not in the cockpit.

use sim3x_avionics::suite::settings::BacklightControl;

use super::*;

const NOON_LUX: f32 = 20_000.0;
const NIGHT_LUX: f32 = 0.1;

/// What a tenth of the light of white is in sRGB, whose darker colours keep less of theirs.
const A_TENTH: f64 = 0.35;

/// The mean of the picture's red, green and blue with so much light in the cockpit.
fn mean(bench: &mut Bench, lux: f32) -> f64 {
    bench.flier.suite.sensed.cockpit_lux = Some(lux);
    bench.draw();
    let rows = bench.seen().rows;
    let colours = rows.chunks(4).flat_map(|pixel| &pixel[..3]);
    colours.map(|part| f64::from(*part)).sum::<f64>() / (rows.len() / 4 * 3) as f64
}

#[test]
fn a_display_on_its_photocell_can_be_read_at_night_as_by_day() {
    let mut bench = Bench::new();
    bench.flier.suite.settings.display.backlight_control = BacklightControl::PhotoCell;
    let [noon, night] = [NOON_LUX, NIGHT_LUX].map(|lux| mean(&mut bench, lux));
    assert!((night - noon).abs() < 0.02 * noon, "{noon} {night}");
}

#[test]
fn a_display_that_was_turned_down_for_the_night_is_dark_by_day() {
    let mut bench = Bench::new();
    bench.flier.suite.settings.display.backlight = 0.1;
    let [noon, night] = [NOON_LUX, NIGHT_LUX].map(|lux| mean(&mut bench, lux));
    assert!(noon < A_TENTH * night, "{noon} {night}");
}
