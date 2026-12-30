//! The servos fly by another attitude reference than the displays, whose level is another.

use sim3x_avionics::suite::afcs::Vertical;

use super::*;

/// As far apart as those of the simulator were seen to be.
const APART_DEG: f64 = 1.3;

/// Level with the autopilot on, the displays' reference reading that much less
/// pitch.
fn engaged(reads_less_deg: f64) -> Flown {
    let mut flown = Flown::at(FIELD, 0.0);
    flown.broken.reads_less_deg = reads_less_deg;
    flown.fly(1.0);
    flown.engage_level();
    flown
}

/// How far the aircraft is from the altitude it holds, feet.
fn off_ft(flown: &Flown) -> f64 {
    let suite = &flown.deck.suite;
    suite.flight.altitude_ft.unwrap() - suite.afcs.reference().unwrap().number()
}

#[test]
fn an_altitude_is_held_whichever_level_the_servos_fly_by() {
    for apart_deg in [-APART_DEG, 0.0, APART_DEG] {
        let mut flown = engaged(apart_deg);
        flown.fly(60.0);
        let mut worst = 0.0_f64;
        flown.watch(60.0, |flown| worst = worst.max(off_ft(flown).abs()));
        assert!(worst < 5.0, "{worst} ft off with {apart_deg} degrees");
    }
}

#[test]
fn a_vertical_speed_is_flown_whichever_level_the_servos_fly_by() {
    let mut flown = engaged(APART_DEG);
    flown.send(Command::Select(Select::Altitude(9_000.0)));
    flown.hands.throttle = 1.0;
    flown.press(AfcsKey::VerticalSpeed);
    flown.press(AfcsKey::Wheel(4));
    flown.fly(60.0);
    let (mut sum, mut steps) = (0.0, 0.0);
    flown.watch(30.0, |flown| {
        sum += flown.deck.suite.sensed.air.unwrap().vs_fpm;
        steps += 1.0;
    });
    let asked = flown.deck.suite.afcs.reference().unwrap().number();
    let flies = sum / steps;
    assert!(
        (flies - asked).abs() < 15.0,
        "climbs {flies} of {asked} fpm"
    );
}

/// The capture is as gentle as with one level: what is made good of the difference does not
/// carry the aircraft through the altitude.
#[test]
fn an_altitude_is_captured_without_flying_through_it() {
    let mut flown = engaged(APART_DEG);
    let selected_ft = 4_000.0;
    flown.send(Command::Select(Select::Altitude(selected_ft)));
    flown.hands.throttle = 1.0;
    flown.press(AfcsKey::VerticalSpeed);
    flown.press(AfcsKey::Wheel(7));
    let mut highest = 0.0_f64;
    flown.watch(210.0, |flown| {
        highest = highest.max(flown.deck.suite.flight.altitude_ft.unwrap());
    });
    assert_eq!(flown.deck.suite.afcs.vertical(), Some(Vertical::Altitude));
    assert!(highest < selected_ft + 20.0, "as high as {highest} ft");
    assert!(
        off_ft(&flown).abs() < 5.0,
        "level {} ft off",
        off_ft(&flown)
    );
}
