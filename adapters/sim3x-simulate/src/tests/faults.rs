//! Units that fail, when the power comes on and in flight.

use sim_avionics_bay::InstalledAvionics;
use sim3x_avionics::suite::Reversion;

use super::*;

/// Which units give something: attitude, air data, satellites, standby, data link. The
/// standby stands in for the first two when they do not.
fn working(bench: &Bench) -> [bool; 5] {
    let (sensed, status) = (sensed(bench), &suite(bench).status);
    [
        status.attitude == Reversion::Primary,
        status.air == Reversion::Primary,
        sensed.gps.is_some(),
        sensed.standby.is_some(),
        sensed.traffic.is_some() && sensed.weather.is_some(),
    ]
}

/// The names of what is broken now, as an instructor sees them.
fn broken(bench: &Bench) -> Vec<String> {
    let faults = deck(bench).unwrap().faults().into_iter();
    let broken = faults.filter(|fault| fault.active);
    broken.map(|fault| fault.id).collect()
}

#[test]
fn each_unit_falls_silent_and_works_again_when_it_is_mended() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 1.0);
    assert_eq!(working(&bench), [true; 5]);
    for (unit, silent) in [
        ("attitude", [true, false, false, false, false]),
        ("air-data", [false, true, false, false, false]),
        // The data link receiver gives nothing without a position.
        ("gps", [false, false, true, false, true]),
        ("standby", [false, false, false, true, false]),
        ("traffic-receiver", [false, false, false, false, true]),
    ] {
        assert!(deck_mut(&mut bench).switch_fault(unit, true));
        fly(&mut bench, 1.0);
        assert_eq!(working(&bench).map(|works| !works), silent, "{unit}");
        assert_eq!(broken(&bench), [unit]);
        assert!(deck_mut(&mut bench).switch_fault(unit, false));
        // The attitude reference settles first.
        fly(&mut bench, 15.0);
        assert_eq!(working(&bench), [true; 5], "{unit}");
        assert!(broken(&bench).is_empty());
    }
    for absent in ["wings", "co-detector"] {
        assert!(!deck_mut(&mut bench).switch_fault(absent, true));
        let offered = deck(&bench).unwrap().faults();
        assert!(offered.iter().all(|fault| fault.id != absent));
    }
}

#[test]
fn a_fault_given_at_the_start_is_there_in_every_flight() {
    let mut bench = n642sp(Options {
        failures: vec!["gps".parse().unwrap(), "standby@4".parse().unwrap()],
        ..Options::default()
    });
    for _ in 0..2 {
        fly(&mut bench, 3.0);
        assert_eq!(working(&bench), [true, true, false, true, false]);
        assert_eq!(broken(&bench), ["gps"], "the other is still to come");
        fly(&mut bench, 2.0);
        assert_eq!(working(&bench), [true, true, false, false, false]);
        assert_eq!(broken(&bench), ["gps", "standby"]);
        bench.restart().unwrap();
    }
}
