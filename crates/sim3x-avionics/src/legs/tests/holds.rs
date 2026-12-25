//! Holds: how they are entered, flown round and left.

use std::vec::Vec;

use crate::earth::{LatLon, wrap_180, wrap_360};
use crate::legs::trial::{Tour, Trial};
use crate::legs::{Begin, Code, Entry, Given, Leg, Length, Pace, Row, Segment, Side, Wind};

use super::{PLACES, SPEEDS_KT, TURNING, WINDS, breaks, fix, fly, pace};

pub(super) const SIDES: [Side; 2] = [Side::Left, Side::Right];
/// Tracks at the fix, degrees to the hold's side of the inbound course.
pub(super) const TRACKS_DEG: [f64; 12] = [
    0.0, 45.0, 85.0, 105.0, 120.0, 145.0, 175.0, 200.0, 240.0, 280.0, 300.0, 340.0,
];
pub(super) const INBOUND_DEG: f64 = 40.0;
const MINUTE: Length = Length::Time(60.0);

fn hold(code: Code, at: LatLon, turn: Side, length: Length) -> Leg {
    Leg::coded(
        code,
        &Given {
            fix: Some(fix("HOLD", at)),
            course_deg: Some(INBOUND_DEG),
            turn: Some(turn),
            length: Some(length),
            altitude_ft: Some(3_000.0),
            ..Given::default()
        },
    )
    .expect("a whole hold")
}

/// The row of `leg` for an aircraft that crosses its fix on a track `off_deg` to the hold's
/// side of the inbound course.
fn row(leg: &Leg, side: Side, off_deg: f64, pace: &Pace) -> (Begin, Row) {
    let at = leg.fix().expect("a fix").at;
    let begin = Begin::from(at, wrap_360(INBOUND_DEG + side.sign() * off_deg));
    let row = Row::of(leg, None, &begin, pace).expect("a hold has a line");
    (begin, row)
}

/// How far a place is on the hold's side of the inbound line, and before the fix.
fn beside(place: LatLon, fix: LatLon, side: Side) -> (f64, f64) {
    let about = place.about(fix, INBOUND_DEG);
    (side.sign() * about.across_nm, -about.along_nm)
}

#[test]
fn a_hold_is_entered_by_the_side_it_is_come_to_from() {
    for side in SIDES {
        let entry = |off_deg: f64| {
            Entry::of(
                wrap_360(INBOUND_DEG + side.sign() * off_deg),
                INBOUND_DEG,
                side,
            )
        };
        // Along the inbound line, and from the hold's side of it.
        for direct in [0.0, 45.0, 109.0, 291.0, 340.0] {
            assert_eq!(entry(direct), Entry::Direct, "{direct}");
        }
        // Against the inbound course, first from the hold's side of the line.
        for teardrop in [111.0, 145.0, 179.0] {
            assert_eq!(entry(teardrop), Entry::Teardrop, "{teardrop}");
        }
        for parallel in [181.0, 240.0, 289.0] {
            assert_eq!(entry(parallel), Entry::Parallel, "{parallel}");
        }
    }
}

#[test]
fn a_hold_leads_back_to_its_fix_whatever_way_it_is_entered() {
    for at in PLACES {
        for side in SIDES {
            for length in [MINUTE, Length::Distance(4.0)] {
                let leg = hold(Code::Hf, at, side, length);
                for off_deg in TRACKS_DEG {
                    let (begin, row) = row(&leg, side, off_deg, &pace(90.0));
                    let (gap, kink) = breaks(&begin, &row.segments);
                    assert!(gap < 1e-6 && kink < 1.1, "{off_deg}: {gap} {kink}");
                    assert!(row.next.at.distance_nm(at) < 1e-6);
                    let off = wrap_180(row.next.course_deg - INBOUND_DEG);
                    assert!(off.abs() < 1.1, "{off_deg}: {off}");
                }
            }
        }
    }
}

#[test]
fn an_entry_turns_back_over_the_side_of_the_hold() {
    for airspeed_kt in SPEEDS_KT {
        for side in SIDES {
            for off_deg in TRACKS_DEG {
                let leg = hold(Code::Hf, PLACES[0], side, Length::Distance(4.0));
                let (_, row) = row(&leg, side, off_deg, &pace(airspeed_kt));
                let entry = row.round.expect("a round").entry;
                let last = row.segments.iter().rev();
                let back = last.map(Segment::turned_deg).find(|deg| deg.abs() > 150.0);
                // A parallel entry is on the other side of the line when it turns.
                let turn = match entry {
                    Entry::Parallel => side.other(),
                    Entry::Direct | Entry::Teardrop => side,
                };
                let back_deg = back.expect("a turn back") * turn.sign();
                assert!(back_deg > 0.0, "{entry:?} {off_deg}: {back_deg}");
            }
        }
    }
}

#[test]
fn a_round_is_two_half_circles_and_two_lines() {
    let at = PLACES[0];
    for side in SIDES {
        let (_, row) = row(&hold(Code::Hm, at, side, MINUTE), side, 0.0, &pace(90.0));
        let [
            Segment::Arc { sweep_deg: a, .. },
            Segment::Line { length_nm: out, .. },
            Segment::Arc { sweep_deg: b, .. },
            Segment::Line {
                length_nm: back, ..
            },
        ] = row.segments[..]
        else {
            panic!("not a racetrack: {:?}", row.segments);
        };
        assert!(
            (a - 180.0).abs() < 0.5 && (b - 180.0).abs() < 0.5,
            "{a} {b}"
        );
        // One minute at 90 knots.
        assert!(
            (out - 1.5).abs() < 0.02 && (back - 1.5).abs() < 0.02,
            "{out} {back}"
        );
        // The whole of it lies on the hold's side.
        for segment in &row.segments {
            for part in 0..=10 {
                let place = segment.place(segment.length_nm() * f64::from(part) / 10.0);
                assert!(beside(place, at, side).0 > -0.01);
            }
        }
    }
}

#[test]
fn a_timed_hold_is_as_long_as_the_way_inbound_takes() {
    let at = PLACES[0];
    for wind in WINDS {
        let pace = Pace { wind, ..pace(90.0) };
        let (_, row) = row(
            &hold(Code::Hm, at, Side::Right, MINUTE),
            Side::Right,
            0.0,
            &pace,
        );
        let inbound = row.segments.last().expect("a piece").length_nm();
        let minutes = inbound / pace.ground_kt(INBOUND_DEG) * 60.0;
        assert!((minutes - 1.0).abs() < 0.02, "{minutes}");
    }
}

/// Where an aircraft goes that comes to a hold on a track `off_deg` to the hold's side of
/// its inbound course, from 6 nautical miles out, and flies on behind it to a fix.
pub(super) fn approach(
    code: Code,
    at: LatLon,
    side: Side,
    off_deg: f64,
) -> (Vec<Leg>, LatLon, f64) {
    let track_deg = wrap_360(INBOUND_DEG + side.sign() * off_deg);
    let mut to_fix = Leg::direct(fix("HOLD", at));
    to_fix.overfly = true;
    let on = at.moved(INBOUND_DEG, 6.0);
    let legs = std::vec![
        to_fix,
        hold(code, at, side, MINUTE),
        Leg::course(fix("ON", on), INBOUND_DEG),
    ];
    (legs, at.moved(wrap_360(track_deg + 180.0), 6.0), track_deg)
}

#[test]
fn every_entry_is_flown_in_the_wind() {
    let mut worst = 0.0_f64;
    for airspeed_kt in SPEEDS_KT {
        for wind in WINDS {
            for side in SIDES {
                for off_deg in TRACKS_DEG {
                    let (legs, from, track_deg) = approach(Code::Hf, PLACES[0], side, off_deg);
                    let aircraft = Trial::new(from, track_deg, airspeed_kt, wind);
                    let flight = fly(&legs, aircraft, PLACES[0]);
                    let order: Vec<_> = flight.begun.iter().map(|(leg, ..)| *leg).collect();
                    assert_eq!(order, [0, 1, 2]);
                    // It goes on from the fix.
                    let left = flight.begun[2].1.distance_nm(PLACES[0]);
                    assert!(left < 0.06, "{left}");
                    worst = worst.max(flight.off_nm);
                }
            }
        }
    }
    assert!(worst < 0.05, "{worst}");
}

/// A flight along `legs` that stops when `until` says so.
fn hold_until(
    legs: &[Leg],
    aircraft: &mut Trial,
    mut until: impl FnMut(&mut Tour, &mut Trial, f64) -> bool,
) -> f64 {
    let start = aircraft.moving(TURNING);
    let mut flown = Tour::from_here(legs, 0, &start).expect("a leg");
    let mut time_s = 0.0;
    loop {
        flown.step(legs, &aircraft.moving(TURNING));
        if until(&mut flown, aircraft, time_s) {
            return time_s;
        }
        let steer = flown.steer(legs, aircraft.at).expect("a line");
        aircraft.steer(steer, 0.25);
        time_s += 0.25;
        assert!(time_s < 7_200.0, "it holds for ever");
    }
}

#[test]
fn a_hold_of_the_crew_goes_on_until_they_leave_it() {
    let at = PLACES[0];
    let (legs, from, track_deg) = approach(Code::Hm, at, Side::Right, 0.0);
    let mut aircraft = Trial::new(from, track_deg, 90.0, WINDS[1]);
    // Six rounds of some four minutes, and still the hold.
    hold_until(&legs, &mut aircraft, |flown, _, time_s| {
        assert!(flown.leg() < 2);
        time_s > 1_800.0
    });
}

#[test]
fn a_hold_left_on_the_way_outbound_turns_back_at_once() {
    let at = PLACES[0];
    for side in SIDES {
        for off_deg in [0.0, 145.0, 240.0] {
            let (legs, from, track_deg) = approach(Code::Hm, at, side, off_deg);
            let mut aircraft = Trial::new(from, track_deg, 90.0, WINDS[1]);
            let mut left = None;
            let mut farthest = 0.0_f64;
            hold_until(&legs, &mut aircraft, |flown, aircraft, _| {
                let out = beside(aircraft.at, at, side).1;
                if flown.is_holding() && out > 0.7 && left.is_none() {
                    assert!(flown.leave_hold(&legs, &aircraft.moving(TURNING)));
                    left = Some(out);
                }
                if flown.is_holding() {
                    farthest = farthest.max(out);
                }
                flown.leg() == 2
            });
            assert!(left.is_some());
            // No farther out than the turn takes it, which from a teardrop first goes on
            // through the outbound course.
            let radius_nm = aircraft.moving(TURNING).pace.radius_nm();
            let turn_nm = radius_nm * if off_deg == 145.0 { 1.5 } else { 1.0 };
            let most = 0.75 + turn_nm;
            assert!(
                (most - 0.15..most).contains(&farthest),
                "{off_deg}: {farthest}"
            );
            assert!(aircraft.at.distance_nm(at) < 0.06);
        }
    }
}

#[test]
fn a_hold_left_on_the_way_inbound_goes_on_to_its_fix() {
    let at = PLACES[0];
    let (legs, from, track_deg) = approach(Code::Hm, at, Side::Left, 0.0);
    let mut aircraft = Trial::new(from, track_deg, 90.0, WINDS[0]);
    let mut before = None;
    hold_until(&legs, &mut aircraft, |flown, aircraft, _| {
        let last = flown.piece() == flown.row().segments.last();
        if flown.is_holding() && last && before.is_none() {
            let row = flown.row().clone();
            assert!(flown.leave_hold(&legs, &aircraft.moving(TURNING)));
            assert_eq!(*flown.row(), row);
            before = Some(row);
        }
        flown.leg() == 2
    });
    assert!(before.is_some() && aircraft.at.distance_nm(at) < 0.05);
}

#[test]
fn a_hold_can_be_skipped_before_it_begins_and_flown_once_more() {
    let at = PLACES[0];
    let (legs, from, track_deg) = approach(Code::Hf, at, Side::Right, 0.0);
    let time_to_go_on = |say: fn(&mut Tour, &[Leg], &Trial)| {
        let mut aircraft = Trial::new(from, track_deg, 90.0, WINDS[0]);
        let mut said = false;
        hold_until(&legs, &mut aircraft, |flown, aircraft, _| {
            if flown.leg() == 1 && !said {
                said = true;
                say(flown, &legs, aircraft);
            }
            flown.leg() == 2
        })
    };
    let once = time_to_go_on(|_, _, _| {});
    let twice = time_to_go_on(|flown, _, _| assert!(flown.keep_holding(true)));
    // Two minutes straight and a minute each half circle.
    assert!((twice - once - 240.0).abs() < 8.0, "{once} {twice}");

    let (straight, mut aircraft) = (legs, Trial::new(from, track_deg, 90.0, WINDS[0]));
    let mut flown = Tour::from_here(&straight, 1, &aircraft.moving(TURNING)).expect("a hold");
    assert!(!flown.is_holding());
    assert!(flown.leave_hold(&straight, &aircraft.moving(TURNING)));
    while flown.leg() == 1 {
        let steer = flown.steer(&straight, aircraft.at).expect("a line");
        aircraft.steer(steer, 0.25);
        flown.step(&straight, &aircraft.moving(TURNING));
        assert!(!flown.is_holding());
    }
    assert!(aircraft.at.distance_nm(at) < 0.05);
}

#[test]
fn a_hold_to_an_altitude_ends_at_the_fix_above_it() {
    let at = PLACES[0];
    let (legs, from, track_deg) = approach(Code::Ha, at, Side::Right, 0.0);
    for (climb_fpm, begin_ft, rounds) in [(500.0, 0.0, 1), (275.0, 0.0, 2), (0.0, 3_100.0, 0)] {
        let mut aircraft = Trial::new(from, track_deg, 90.0, WINDS[0]);
        (aircraft.climb_fpm, aircraft.altitude_ft) = (climb_fpm, begin_ft);
        let mut begun_s = 0.0;
        let end_s = hold_until(&legs, &mut aircraft, |flown, _, time_s| {
            if flown.leg() == 0 {
                begun_s = time_s;
            }
            flown.leg() == 2
        });
        assert!(aircraft.at.distance_nm(at) < 0.06);
        assert!(aircraft.altitude_ft >= 3_000.0);
        let flown = (end_s - begun_s) / 240.0;
        assert!((flown - f64::from(rounds)).abs() < 0.05, "{flown} {rounds}");
    }
}

#[test]
fn a_hold_changes_its_size_only_at_its_fix() {
    let at = PLACES[0];
    let (legs, from, track_deg) = approach(Code::Hm, at, Side::Right, 0.0);
    let mut aircraft = Trial::new(from, track_deg, 90.0, WINDS[0]);
    let mut rows: Vec<Row> = Vec::new();
    hold_until(&legs, &mut aircraft, |flown, aircraft, _| {
        if flown.is_holding() && rows.last() != Some(flown.row()) {
            rows.push(flown.row().clone());
            assert!(aircraft.at.distance_nm(at) < 0.06);
        }
        // Faster on the way outbound.
        if flown.is_holding() && beside(aircraft.at, at, Side::Right).1 > 1.0 {
            aircraft.airspeed_kt = 120.0;
        }
        rows.len() == 2
    });
    let inbound = |row: &Row| row.segments.last().expect("a piece").length_nm();
    assert!((inbound(&rows[0]) - 1.5).abs() < 0.02);
    assert!((inbound(&rows[1]) - 2.0).abs() < 0.02);
}

#[test]
fn a_short_hold_in_a_gale_leads_back_to_its_fix() {
    // The way inbound takes a minute at 50 knots, and a turn is planned for 130.
    let wind = Wind {
        from_deg: INBOUND_DEG,
        kt: 40.0,
    };
    let pace = Pace { wind, ..pace(90.0) };
    for side in SIDES {
        let leg = hold(Code::Hf, PLACES[0], side, MINUTE);
        for off_deg in TRACKS_DEG {
            let (begin, row) = row(&leg, side, off_deg, &pace);
            let (gap, kink) = breaks(&begin, &row.segments);
            assert!(gap < 1e-6 && kink < 1.1, "{off_deg}: {gap} {kink}");
            assert!(row.next.at.distance_nm(PLACES[0]) < 1e-6);
            assert!(row.length_nm() < 12.0, "{off_deg}: {}", row.length_nm());
        }
    }
}

#[test]
fn a_hold_is_entered_once() {
    // So steep a way back over the fix looks like another entry on the far side.
    let wind = Wind {
        from_deg: INBOUND_DEG,
        kt: 40.0,
    };
    for side in SIDES {
        let (legs, from, track_deg) = approach(Code::Hm, PLACES[0], side, 190.0);
        let mut aircraft = Trial::new(from, track_deg, 90.0, wind);
        let mut entries = Vec::new();
        hold_until(&legs, &mut aircraft, |flown, _, time_s| {
            let row = flown.row();
            if flown.is_holding() && entries.last().is_none_or(|(_, last)| last != row) {
                entries.push((row.round.expect("a round").entry, row.clone()));
            }
            time_s > 1_800.0
        });
        assert_eq!(entries[0].0, Entry::Parallel);
        assert!(entries.len() > 4);
        assert!(
            entries[1..]
                .iter()
                .all(|(entry, _)| *entry == Entry::Direct)
        );
    }
}
