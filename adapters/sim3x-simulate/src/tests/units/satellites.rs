//! The page of the navigator with the satellites, as the crew sees it in a flight of the
//! simulator.

use sim3x_avionics::sensed::Reception;
use sim3x_avionics::sensed::failures::SatelliteFailure;
use sim3x_navigator::{Action, HomeKey, SystemKey, Touch};

use super::*;

/// A row of the picture just over the feet of the bars, where nothing is written in them, and where
/// the first bar begins in it and the last one ends.
const ROW: usize = 236;
const BARS: [usize; 2] = [74, 468];

/// How many green bars stand on the page.
fn green_bars(cockpit: &mut Cockpit) -> usize {
    let [wide, _] = NAVIGATOR.1.map(|px| px as usize);
    let pixels = cockpit.pixels_of(NAVIGATOR);
    let [left, right] = BARS.map(|x| ROW * wide + x);
    let (pixels, _) = pixels.as_chunks::<4>();
    let is_green = |[red, green, blue, _]: &[u8; 4]| *green > 40 && *red.max(blue) < green / 2;
    let row = pixels.iter().take(right).skip(left);
    let row: Vec<bool> = row.map(is_green).collect();
    let begin = row.windows(2).filter(|pair| !pair[0] && pair[1]);
    usize::from(row[0]) + begin.count()
}

/// How many satellites the display has in use: all, and those that send corrections.
fn used(cockpit: &Cockpit) -> [usize; 2] {
    let satellites = &suite(&cockpit.bench).sensed.satellites;
    let used = satellites
        .iter()
        .filter(|seen| seen.reception == Reception::Used);
    let senders = used.clone().filter(|seen| seen.sends_corrections());
    [used.count(), senders.count()]
}

/// What no receiver aboard has any more is green on neither unit.
#[test]
fn a_failure_of_the_satellites_takes_their_green_bars_from_the_picture() {
    let mut cockpit = Cockpit::new();
    fly(&mut cockpit.bench, 5.0);
    let stack = deck_mut(&mut cockpit.bench).units_mut();
    let unit = stack.navigator_mut().unwrap();
    for touch in [
        Touch::Home(HomeKey::System),
        Touch::System(SystemKey::GpsStatus),
    ] {
        unit.act(Action::Touch(touch)).unwrap();
    }
    fly(&mut cockpit.bench, 0.1);
    let [whole, senders] = used(&cockpit);
    assert!(whole - senders >= 5 && senders >= 1, "{whole} {senders}");
    assert_eq!(green_bars(&mut cockpit), whole);
    for (failure, left) in [
        (SatelliteFailure::ThreeLeft, 3 + senders),
        (SatelliteFailure::Corrections, whole - senders),
        (SatelliteFailure::Lost, 0),
    ] {
        let failures = &mut deck_mut(&mut cockpit.bench).installation.failures;
        failures.repair_all();
        failures.fail(Failure::Satellites(failure));
        fly(&mut cockpit.bench, 0.2);
        assert_eq!(green_bars(&mut cockpit), left, "{failure:?}");
        assert_eq!(used(&cockpit)[0], left, "{failure:?} on the display");
    }
}
