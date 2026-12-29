//! What a mode holds once it has begun, and for how long it flashes.

use super::paths::{less_exact, on_glidepath, on_slope, without_slope};
use super::vertical::capturing;
use super::*;
use crate::demo::{STEP_S, steps_in};
use crate::sensed::Sensed;
use crate::suite::afcs::Reference;

/// The pitch at the moment of the loss is held, which on the way down is not that of level
/// flight.
#[test]
fn a_lost_path_leaves_the_pitch_it_was_flown_with() {
    type Fault = fn(&mut Sensed);
    let cases: [(Flier, Vertical, Fault); 2] = [
        (on_slope(), Vertical::Glideslope, without_slope),
        (on_glidepath(), Vertical::Glidepath, less_exact),
    ];
    for (mut flier, path, lose) in cases {
        // The faster, the lower the nose is on the same path.
        flier.thrust += 1.0;
        flier.fly(15.0);
        flier.fault = lose;
        let mut last_deg = flier.pitch_deg;
        for _ in 0..steps_in(6.0) {
            assert!(flier.suite.afcs.vertical() == Some(path), "{path:?}");
            last_deg = flier.pitch_deg;
            flier.fly(STEP_S);
            if flier.suite.afcs.vertical() != Some(path) {
                break;
            }
        }
        assert_eq!(
            flier.suite.afcs.vertical(),
            Some(Vertical::Pitch),
            "{path:?}"
        );
        let held_deg = flier.suite.afcs.reference().unwrap().number();
        assert!((held_deg - last_deg).abs() < 0.1, "{held_deg} {last_deg}");
        assert!(last_deg.abs() > 0.5, "{path:?} is flown at {last_deg}");
        flier.fly(5.0);
        let after_deg = flier.pitch_deg;
        assert!((after_deg - last_deg).abs() < 0.5, "{after_deg} {last_deg}");
    }
}

/// Turned a few clicks at a time, as it is in flight.
#[test]
fn the_altitude_held_moves_two_hundred_feet_from_where_it_began_and_no_further() {
    let mut flier = cruise();
    press(&mut flier, &[AfcsKey::Altitude]);
    for (clicks, turns, wanted_ft) in [(5, 6, 3_200.0), (-5, 10, 2_800.0)] {
        for _ in 0..turns {
            press(&mut flier, &[AfcsKey::Wheel(clicks)]);
        }
        assert_eq!(
            flier.suite.afcs.reference(),
            Some(Reference::Altitude(wanted_ft))
        );
    }
}

#[test]
fn altitude_hold_during_a_capture_holds_the_altitude_of_the_moment() {
    let mut flier = capturing();
    let there_ft = libm::round(flier.altitude_ft / 10.0) * 10.0;
    assert!((4_000.0 - there_ft) > 60.0, "{there_ft}");
    press(&mut flier, &[AfcsKey::Altitude]);
    assert_eq!(
        flier.suite.afcs.reference(),
        Some(Reference::Altitude(there_ft))
    );
}

#[test]
fn an_altitude_held_does_not_follow_the_selected_one() {
    let mut flier = cruise();
    press(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Altitude]);
    select_altitude(&mut flier, 4_000.0);
    flier.fly(10.0);
    assert_eq!(status_box(&flier), "AP | ROL | ALT");
    assert_eq!(
        flier.suite.afcs.reference(),
        Some(Reference::Altitude(3_000.0))
    );
    let high_ft = flier.altitude_ft;
    assert!((high_ft - 3_000.0).abs() < 20.0, "{high_ft}");
}

/// Whichever mode is begun at the selected altitude is to leave it.
#[test]
fn no_mode_begun_at_the_selected_altitude_is_held_to_it() {
    let begun = |keys: &[AfcsKey]| {
        let mut flier = cruise();
        select_altitude(&mut flier, 3_000.0);
        press(&mut flier, keys);
        flier.fly(5.0);
        status_box(&flier)
    };
    assert_eq!(begun(&[AfcsKey::Director]), " | ROL | PIT [ALTS]");
    assert_eq!(begun(&[AfcsKey::Autopilot]), "AP | ROL | PIT [ALTS]");
    let by_speed = begun(&[AfcsKey::Autopilot, AfcsKey::Airspeed]);
    assert_eq!(by_speed, "AP | ROL | IAS [ALTS]");
}

/// A mode that came by itself flashes for ten seconds.
#[test]
fn a_change_of_mode_flashes_for_ten_seconds() {
    let mut level = capturing();
    until_vertical(&mut level, 60.0, Vertical::Altitude);
    let mut turned = beside_course();
    press(
        &mut turned,
        &[AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Heading],
    );
    turned.send(Command::Select(Select::Heading(140.0)));
    until_lateral(&mut turned, 600.0, Lateral::Gps);
    for (mut flier, flashing, still) in [
        (level, "AP | ROL | ALT*", "AP | ROL | ALT"),
        (turned, "AP | GPS* | PIT [ALTS]", "AP | GPS | PIT [ALTS]"),
    ] {
        flier.fly(9.8);
        assert_eq!(status_box(&flier), flashing);
        flier.fly(0.4);
        assert_eq!(status_box(&flier), still);
    }
}
