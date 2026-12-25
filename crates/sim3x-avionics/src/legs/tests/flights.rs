//! Legs flown by an aircraft in the wind.

use std::vec::Vec;

use crate::earth::LatLon;
use crate::legs::trial::{Tour, Trial};
use crate::legs::{Leg, Steer};

use super::{PLACES, Pace, SPEEDS_KT, WINDS, fix, fly, pace};

/// A flown line is held this well once it was met, nautical miles.
const HELD_NM: f64 = 0.05;

/// Turns both ways, a short leg between two of them, and a course that meets its line.
fn round_trip(at: LatLon) -> Vec<Leg> {
    let b = at.moved(90.0, 12.0);
    let c = b.moved(180.0, 9.0);
    let d = c.moved(230.0, 4.0);
    let e = d.moved(120.0, 10.0);
    let f = e.moved(30.0, 12.0);
    std::vec![
        Leg::track(fix("B", b)),
        Leg::track(fix("C", c)),
        Leg::track(fix("D", d)),
        Leg::course(fix("E", e), e.course_deg(d) + 180.0),
        Leg::direct(fix("F", f)),
    ]
}

#[test]
fn a_plan_is_flown_along_its_line() {
    let mut worst = (0.0_f64, 0.0_f64);
    for at in PLACES {
        let legs = round_trip(at);
        for airspeed_kt in SPEEDS_KT {
            for wind in WINDS {
                let to = legs[0].fix().expect("a fix").at;
                let aircraft = Trial::new(at, at.course_deg(to), airspeed_kt, wind);
                let flight = fly(&legs, aircraft, to);
                worst = (worst.0.max(flight.off_nm), worst.1.max(flight.bank_deg));
                let order: Vec<_> = flight.begun.iter().map(|(leg, ..)| *leg).collect();
                assert_eq!(order, [0, 1, 2, 3, 4]);
            }
        }
    }
    assert!(worst.0 < HELD_NM, "{worst:?}");
    // Turns are planned for 15 degrees; the rest corrects what rolling costs.
    assert!(worst.1 < 25.0, "{worst:?}");
}

#[test]
fn a_change_of_speed_moves_the_turn_ahead() {
    let at = PLACES[0];
    let legs = round_trip(at);
    let b = legs[0].fix().expect("a fix").at;
    let turn_at = |kt: f64, later_kt: f64| {
        let mut aircraft = Trial::new(at, at.course_deg(b), kt, WINDS[0]);
        let start = aircraft.moving(super::TURNING);
        let mut flown = Tour::from_here(&legs, 0, &start).expect("a leg");
        loop {
            if aircraft.at.distance_nm(b) < 8.0 {
                aircraft.airspeed_kt = later_kt;
            }
            flown.step(&legs, &aircraft.moving(super::TURNING));
            let steer = flown.steer(&legs, aircraft.at).expect("a line");
            if matches!(steer, Steer::Along(located) if located.radius_nm.is_some()) {
                return aircraft.at.distance_nm(b);
            }
            aircraft.steer(steer, 0.25);
        }
    };
    let (slow, fast) = (turn_at(90.0, 90.0), turn_at(140.0, 140.0));
    assert!(fast > slow + 0.3, "{slow} {fast}");
    assert!((turn_at(140.0, 90.0) - slow).abs() < 0.02);
    assert!((turn_at(90.0, 140.0) - fast).abs() < 0.02);
}

#[test]
fn no_turn_is_planned_nearer_to_the_limit_than_the_margin() {
    let radius_nm = |bank_deg: f64, kt: f64| kt * kt / 68_624.4 / libm::tan(bank_deg.to_radians());
    for wind in WINDS {
        let at_limit = |limit_deg| Pace {
            wind,
            limit_deg,
            ..pace(140.0)
        };
        let kt = 140.0 + wind.kt;
        // Limits of an autopilot: what is planned, and what is planned where there is no room.
        for (limit_deg, bank_deg, steep_deg) in [
            (40.0, 15.0, 30.0),
            (25.0, 15.0, 22.0),
            (20.0, 15.0, 17.0),
            (16.0, 13.0, 13.0),
        ] {
            let pace = at_limit(limit_deg);
            let wide_nm = radius_nm(bank_deg, kt);
            assert!((pace.radius_nm() - wide_nm).abs() < 1e-9, "{limit_deg}");
            let tight_nm = radius_nm(steep_deg, kt);
            assert!((pace.tight_nm() - tight_nm).abs() < 1e-9, "{limit_deg}");
        }
        // Without any bank to plan with a turn still has an end.
        assert!(at_limit(0.0).radius_nm().is_finite());
    }
}
