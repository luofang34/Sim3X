//! The speeds that go with the air the aircraft is in.

use super::*;
use crate::aircraft::c172s;

fn air(ias_kt: f64, pressure_alt_ft: f64, oat_c: Option<f64>) -> AirData {
    AirData {
        ias_kt,
        pressure_alt_ft,
        vs_fpm: 0.0,
        oat_c,
        aoa: None,
    }
}

/// Never faster than 205 knots indicated, and than these.
fn limited(tas_kt: Option<f64>, mach: Option<f64>) -> SpeedMarks {
    SpeedMarks {
        never_exceed_kt: 205.0,
        never_exceed_tas_kt: tas_kt,
        never_exceed_mach: mach,
        ..c172s("N12345").speeds
    }
}

#[test]
fn a_limit_of_the_true_airspeed_lowers_the_indicated_one_high_up() {
    let marks = limited(Some(270.0), None);
    let limit = |feet, oat_c| marks.never_exceed_in(&air(100.0, feet, oat_c));
    let low = limit(5_000.0, Some(5.0));
    assert_eq!(low, 205.0, "low down it is not reached");
    // As in the figure of the guide, in the standard atmosphere.
    let standard = Some(-28.8);
    let high = limit(22_100.0, standard);
    assert!((high - 190.0).abs() < 0.3, "{high}");
    let flown = true_airspeed_kt(&air(high, 22_100.0, standard)).unwrap();
    assert!((flown - 270.0).abs() < 1e-9, "{flown}");
    assert!(limit(22_100.0, Some(0.0)) < high, "warm air is thinner");
    assert_eq!(limit(22_100.0, None), 205.0, "nobody knows how thin it is");
}

/// Sound is slower in cold air, and cold air is denser: together they leave the pressure.
#[test]
fn a_limit_of_the_mach_number_needs_no_temperature() {
    let marks = limited(None, Some(0.42));
    let limit = |oat_c| marks.never_exceed_in(&air(100.0, 25_000.0, oat_c));
    let unknown = limit(None);
    assert!(unknown < 205.0);
    for oat_c in [-60.0, -30.0, 10.0] {
        let known = limit(Some(oat_c));
        assert!((known - unknown).abs() < 1e-9, "{oat_c}: {known}");
    }
    // The other limit has to wait for the temperature.
    let both = limited(Some(200.0), Some(0.42));
    let both = both.never_exceed_in(&air(100.0, 25_000.0, None));
    assert_eq!(both, unknown);
}

#[test]
fn a_limit_of_the_mach_number_lowers_it_too_and_the_lowest_holds() {
    let high = |marks: SpeedMarks| marks.never_exceed_in(&air(100.0, 25_000.0, Some(-30.0)));
    let by_mach = high(limited(None, Some(0.42)));
    let flown = true_airspeed_kt(&air(by_mach, 25_000.0, Some(-30.0))).unwrap();
    assert!((flown / sound_kt(-30.0) - 0.42).abs() < 1e-9);
    let by_tas = high(limited(Some(250.0), None));
    let both = high(limited(Some(250.0), Some(0.42)));
    assert_eq!(both, by_mach.min(by_tas));
    assert_eq!(high(limited(None, None)), 205.0);
}

/// Compressible flow: at the speed of sound the total temperature is 1.2 times the static one.
#[test]
fn stopped_air_is_warmer_by_the_square_of_the_mach_number() {
    for (static_c, mach, wanted_c) in [(15.0, 0.0, 15.0), (15.0, 1.0, 72.63), (-56.5, 0.8, -28.77)]
    {
        let warm_c = total_c(static_c, mach);
        assert!((warm_c - wanted_c).abs() < 0.01, "{warm_c}");
    }
}
