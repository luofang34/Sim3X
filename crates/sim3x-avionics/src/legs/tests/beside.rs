//! A line that lies close beside the way of a leg is as good as met.

use crate::legs::trial::{Tour, Trial};
use crate::legs::{Begin, Code, Leg, Row, Side};

use super::intercepts::{DT_S, LINE_DEG, fly_until, on};
use super::{PLACES, TURNING, WINDS, fix, pace};

#[test]
fn a_line_beside_the_beginning_is_met_there() {
    // A runway a little beside the line, and a heading nearly along it.
    let at = PLACES[0];
    for (beside_nm, off_deg) in [(0.18, -0.2), (-0.18, 0.2), (0.1, 46.0), (0.0, 0.0)] {
        let from = at
            .moved(LINE_DEG + 180.0, 13.0)
            .moved(LINE_DEG + 90.0, beside_nm);
        let legs = [
            on(Code::Vi, LINE_DEG + off_deg, None),
            Leg::course(fix("TO", at), LINE_DEG),
        ];
        let mut aircraft = Trial::new(from, LINE_DEG, 90.0, WINDS[0]);
        fly_until(
            &legs,
            &mut aircraft,
            |told| told,
            |flown, aircraft, _| {
                assert_eq!(flown.leg(), 1, "{beside_nm} {off_deg}");
                flown.to_go_nm(aircraft.at) <= 0.0
            },
        );
        assert!(aircraft.at.distance_nm(at) < 0.05);
    }
}

#[test]
fn a_line_beside_the_end_of_the_first_turn_is_met_there() {
    // Climbing out against the line and turning back by more than half a circle, onto a
    // heading that would meet the line only after a wider turn.
    let at = PLACES[0];
    let heading_deg = LINE_DEG + 31.0;
    for (beside_nm, is_met) in [(0.1, true), (0.25, true), (0.45, false)] {
        let turning = |code| on(code, heading_deg, None);
        let mut legs = [turning(Code::Vm), Leg::course(fix("TO", at), LINE_DEG)];
        for leg in &mut legs[..1] {
            leg.turn = Some(Side::Right);
        }
        let begin = Begin::from(at.moved(LINE_DEG + 180.0, 9.0), LINE_DEG + 170.0);
        let row = Row::of(&legs[0], None, &begin, &pace(90.0)).expect("a turn");
        let turned = row.segments[0].end().about(at, LINE_DEG);
        let from = begin
            .at
            .moved(LINE_DEG + 90.0, beside_nm - turned.across_nm);

        legs[0] = turning(Code::Vi);
        legs[0].turn = Some(Side::Right);
        let begin = Begin::from(from, begin.course_deg);
        let row = Row::of(&legs[0], Some(&legs[1]), &begin, &pace(90.0)).expect("a line");
        assert!(!row.open && row.missed != is_met, "{beside_nm}");
        let mut aircraft = Trial::new(from, begin.course_deg, 90.0, WINDS[0]);
        let mut flown = Tour::from_here(&legs, 0, &aircraft.moving(TURNING)).expect("a leg");
        let mut far_nm = 0.0_f64;
        for _ in 0..2_400 {
            let steer = flown.steer(&legs, aircraft.at).expect("a line");
            aircraft.steer(steer, DT_S);
            flown.step(&legs, &aircraft.moving(TURNING));
            if flown.leg() == 1 {
                far_nm = far_nm.max(aircraft.at.about(at, LINE_DEG).across_nm);
            }
        }
        // Back on the line, and never much farther from it than where the turn ended, or than
        // the ten seconds more lead.
        let more_nm = if is_met { 0.25 } else { 0.4 };
        let off_nm = aircraft.at.about(at, LINE_DEG).across_nm.abs();
        assert!(
            off_nm < 0.02 && far_nm < beside_nm + more_nm,
            "{off_nm} {far_nm}"
        );
    }
}
