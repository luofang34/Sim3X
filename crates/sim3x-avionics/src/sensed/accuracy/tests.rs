use std::vec::Vec;

use super::*;
use crate::sensed::{GpsFix, Reception};

/// Satellites in use at these elevations and azimuths, degrees.
fn sky(at: &[(f32, f32)]) -> Vec<Satellite> {
    let seen = |(elevation_deg, azimuth_deg): &(f32, f32)| Satellite {
        elevation_deg: *elevation_deg,
        azimuth_deg: *azimuth_deg,
        reception: Reception::Used,
        ..Satellite::default()
    };
    at.iter().map(seen).collect()
}

/// One overhead, and as many as `around` evenly along the horizon.
fn even(around: u8) -> Vec<Satellite> {
    let mut at = Vec::from([(90.0, 0.0)]);
    at.extend((0..around).map(|n| (0.0, 360.0 * f32::from(n) / f32::from(around))));
    sky(&at)
}

fn accuracy_ft(satellites: Vec<Satellite>, augmented: bool) -> f64 {
    let fix = Some(GpsFix {
        accuracy_ft: 99.0,
        augmented,
        ..GpsFix::default()
    });
    let mut sensed = Sensed {
        gps: fix,
        satellites,
        ..Sensed::default()
    };
    sensed.navigator.fix = fix;
    let sensed = sensed.with_estimated_accuracy();
    let [own, navigators] = [sensed.gps, sensed.navigator.fix].map(|fix| fix.unwrap().accuracy_ft);
    assert_eq!(own, navigators);
    own
}

/// With `n` evenly along the horizon the squares of what is east of the receiver add up to half
/// of `n`, and so do those of what is north. The dilution is then twice the root of one `n`th.
#[test]
fn an_even_sky_has_the_dilution_that_is_worked_out_by_hand() {
    for (around, dilution) in [(4, 1.0), (16, 0.5)] {
        let is = horizontal_dilution(even(around).iter()).unwrap();
        assert!((is - dilution).abs() < 1e-6, "{around}: {is}");
    }
    assert!((accuracy_ft(even(4), true) - CORRECTED_FT).abs() < 1e-4);
    assert!((accuracy_ft(even(4), false) - UNCORRECTED_FT).abs() < 1e-4);
}

#[test]
fn satellites_on_one_side_of_the_sky_tell_the_place_worse() {
    let aside = sky(&[(80.0, 10.0), (30.0, 60.0), (40.0, 90.0), (20.0, 120.0)]);
    assert!(accuracy_ft(aside, true) > 2.0 * CORRECTED_FT);
}

#[test]
fn too_few_satellites_and_those_not_in_use_tell_nothing() {
    let mut four = even(4);
    four.truncate(4);
    assert!(accuracy_ft(four.clone(), true) < 99.0);
    four[1].reception = Reception::Ready;
    assert_eq!(accuracy_ft(four, true), 99.0);
    assert_eq!(accuracy_ft(Vec::new(), true), 99.0);
    // All on the horizon: how high the receiver is cannot be told from them.
    let flat = sky(&[(0.0, 0.0), (0.0, 90.0), (0.0, 180.0), (0.0, 270.0)]);
    assert_eq!(accuracy_ft(flat, true), 99.0);
}

/// A satellite that sends corrections is no fourth one, and tells the place no better.
#[test]
fn what_sends_corrections_gives_no_distance() {
    let sender = Satellite {
        prn: 46,
        ..sky(&[(45.0, 200.0)])[0]
    };
    let mut five = even(4);
    let without = horizontal_dilution(five.iter());
    assert!(without.is_some());
    five.push(sender);
    assert_eq!(horizontal_dilution(five.iter()), without);
    let mut four = even(2);
    four.push(sender);
    assert_eq!(horizontal_dilution(four.iter()), None);
}
