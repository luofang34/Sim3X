//! What each failure leaves of the satellites.

use super::*;
use crate::sensed::Reception;

/// The numbers of the satellites that are in use while `failure` is there, and of those that have
/// a D.
fn left(failure: SatelliteFailure) -> [Vec<u8>; 2] {
    let mut flier = healthy();
    flier.failures.fail(Failure::Satellites(failure));
    flier.fly(0.1);
    let satellites = &flier.suite.sensed.satellites;
    let numbers = |wanted: fn(&Satellite) -> bool| {
        let wanted = satellites.iter().filter(|seen| wanted(seen));
        wanted.map(|seen| seen.prn).collect()
    };
    [
        numbers(|seen| seen.reception == Reception::Used),
        numbers(|seen| seen.is_corrected),
    ]
}

/// The last two of the demonstration, 46 and 48, send the corrections: they are no part of the
/// three from which a place is found, and without corrections nobody uses them.
#[test]
fn three_satellites_are_left_and_the_corrections_are_another_matter() {
    let three = Vec::from([2, 5, 7]);
    let left_of_three = left(SatelliteFailure::ThreeLeft);
    assert_eq!(left_of_three, [[2, 5, 7, 46, 48].into(), three]);
    let [used, corrected] = left(SatelliteFailure::Corrections);
    assert_eq!(used, [2, 5, 7, 9, 13, 18, 21, 26, 29]);
    assert!(corrected.is_empty());
    for all in [SatelliteFailure::Lost, SatelliteFailure::AntennaOpen] {
        assert_eq!(left(all), [Vec::new(), Vec::new()], "{all:?}");
    }
}
