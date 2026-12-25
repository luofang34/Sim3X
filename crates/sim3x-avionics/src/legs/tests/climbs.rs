//! Legs that an altitude ends, on a course and on a heading.

use std::vec::Vec;

use crate::earth::{LatLon, wrap_180};
use crate::legs::trial::{Tour, Trial};
use crate::legs::{Code, Given, Leg, Path, Side, Steer};

use super::{PLACES, SPEEDS_KT, TURNING, WINDS, breaks, fix, fly};

const RUNWAY_DEG: f64 = 90.0;

/// A leg from the end of a runway, or on from wherever it begins, to an altitude.
fn climb(code: Code, deg: f64, altitude_ft: f64, turn: Option<Side>) -> Leg {
    let given = Given {
        fix: Some(fix("RW09", PLACES[0])),
        course_deg: Some(deg),
        altitude_ft: Some(altitude_ft),
        turn,
        ..Given::default()
    };
    Leg::coded(code, &given).expect("a leg")
}

fn climbing(at: LatLon, airspeed_kt: f64, wind: usize) -> Trial {
    Trial {
        altitude_ft: 500.0,
        climb_fpm: 600.0,
        ..Trial::new(at, RUNWAY_DEG, airspeed_kt, WINDS[wind])
    }
}

#[test]
fn a_climb_ends_at_its_altitude_and_nowhere_else() {
    let at = PLACES[0];
    let to = at.moved(180.0, 15.0);
    for code in [Code::Ca, Code::Fa, Code::Va] {
        for airspeed_kt in SPEEDS_KT {
            for wind in 0..WINDS.len() {
                let legs = [
                    climb(code, RUNWAY_DEG, 1_400.0, None),
                    Leg::direct(fix("TO", to)),
                ];
                let flight = fly(&legs, climbing(at, airspeed_kt, wind), to);
                // 900 feet at 600 a minute.
                let (leg, left_at, time_s) = flight.begun[1];
                assert_eq!(leg, 1);
                assert!((time_s - 90.0).abs() < 1.0, "{code:?} {time_s}");
                assert!(flight.off_nm < 0.05, "{code:?} {}", flight.off_nm);
                let off = left_at.about(at, RUNWAY_DEG).across_nm;
                if code == Code::Va && wind == 2 {
                    // The heading is kept, and the wind from the north carries it south.
                    assert!((0.5..0.9).contains(&off), "{off}");
                } else {
                    assert!(off.abs() < 0.02, "{code:?} {off}");
                }
            }
        }
    }
}

#[test]
fn an_altitude_below_ends_the_leg_at_once() {
    let at = PLACES[0];
    let to = at.moved(180.0, 15.0);
    let legs = [
        climb(Code::Ca, RUNWAY_DEG, 400.0, None),
        Leg::direct(fix("TO", to)),
    ];
    let flight = fly(&legs, climbing(at, 90.0, 0), to);
    assert_eq!(flight.begun[0].0, 1);
    assert_eq!(flight.begun[0].2, 0.0);
}

#[test]
fn without_an_altitude_the_leg_goes_on() {
    let at = PLACES[0];
    let legs = [
        climb(Code::Ca, RUNWAY_DEG, 1_000.0, None),
        Leg::direct(fix("TO", at.moved(180.0, 15.0))),
    ];
    let mut aircraft = climbing(at, 90.0, 0);
    let mut flown = Tour::from_here(&legs, 0, &aircraft.moving(TURNING)).expect("a leg");
    for _ in 0..2_400 {
        let mut moving = aircraft.moving(TURNING);
        moving.altitude_ft = None;
        flown.step(&legs, &moving);
        let steer = flown.steer(&legs, aircraft.at).expect("a line");
        aircraft.steer(steer, 0.25);
    }
    assert_eq!(flown.leg(), 0);
    assert!(aircraft.altitude_ft > 6_000.0);
    assert!(aircraft.at.about(at, RUNWAY_DEG).across_nm.abs() < 0.02);
}

#[test]
fn a_heading_is_steered_and_drawn_where_it_leads() {
    let at = PLACES[0];
    for side in [Side::Left, Side::Right] {
        let legs = [climb(Code::Va, 250.0, 6_000.0, Some(side))];
        let mut aircraft = climbing(at, 90.0, 2);
        let mut flown = Tour::from_here(&legs, 0, &aircraft.moving(TURNING)).expect("a leg");
        let mut turned = 0.0;
        let mut farthest = 0.0_f64;
        for _ in 0..1_600 {
            flown.step(&legs, &aircraft.moving(TURNING));
            let steer = flown.steer(&legs, aircraft.at).expect("a heading");
            let before = aircraft.heading_deg;
            let Steer::Heading { deg: 250.0, turn } = steer else {
                panic!("not the heading: {steer:?}");
            };
            // The side is given while the turn is flown, and not when the heading is held.
            let off_deg = wrap_180(before - 250.0).abs();
            assert!(off_deg < 20.0 || turn == Some(side), "{off_deg}");
            assert!(off_deg > 0.5 || turn.is_none(), "{off_deg}");
            aircraft.steer(steer, 0.25);
            turned += wrap_180(aircraft.heading_deg - before);
            let located = flown.located(aircraft.at).expect("a line");
            farthest = farthest.max(located.across_nm.abs());
        }
        assert!(wrap_180(aircraft.heading_deg - 250.0).abs() < 0.5);
        assert!(turned * side.sign() > 150.0, "{turned}");
        assert!(farthest < 0.03, "{farthest}");
        // Drawn along the track over the ground, not along the heading.
        let track = aircraft.moving(TURNING).track_deg;
        let drawn = flown
            .row()
            .segments
            .last()
            .expect("a piece")
            .end_course_deg();
        assert!(wrap_180(drawn - track).abs() < 1.0, "{drawn} {track}");
        assert!(wrap_180(track - 250.0).abs() > 10.0, "{track}");
    }
}

#[test]
fn a_missed_approach_is_drawn_whole_before_it_is_flown() {
    let at = PLACES[0];
    let turn = at.moved(200.0, 12.0);
    let legs: Vec<Leg> = std::vec![
        Leg::course(fix("RW09", at), RUNWAY_DEG),
        climb(Code::Ca, RUNWAY_DEG, 1_400.0, None),
        climb(Code::Va, 150.0, 2_000.0, Some(Side::Right)),
        Leg::direct(fix("TURN", turn)),
    ];
    let mut begin = crate::legs::Begin::from(at.moved(270.0, 5.0), RUNWAY_DEG);
    begin.altitude_ft = Some(500.0);
    let rows = super::rows(&legs, begin, &super::pace(90.0));
    for (begin, row) in &rows {
        let (gap, kink) = breaks(begin, &row.segments);
        assert!(gap < 1e-6 && kink < 1.1, "{gap} {kink}");
    }
    // 900 feet and 600 feet at 300 a nautical mile.
    let lengths: Vec<f64> = rows.iter().map(|(_, row)| row.length_nm()).collect();
    assert!((lengths[1] - 3.0).abs() < 0.01, "{lengths:?}");
    assert!((lengths[2] - 2.0).abs() < 0.01, "{lengths:?}");
    assert!(rows[1].1.open && rows[2].1.open && !rows[3].1.open);
    assert!(rows[3].1.next.at.distance_nm(turn) < 1e-6);
    assert!(matches!(legs[2].path(), Path::Heading { .. }));
}
