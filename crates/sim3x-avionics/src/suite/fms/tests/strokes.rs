//! What the legs of a plan are drawn with.

use super::drawn::{at, before, is_near};
use super::legs::published;
use super::steering::at_navigator;
use crate::demo::{Flier, World};
use crate::earth::{LatLon, wrap_180};
use crate::legs::{Code, Given, Length, Segment, Side};
use crate::navdata::FixRole;
use crate::suite::fms::{LegLine, Mark, Phase, PlanCommand, PlanLeg};
use alloc::borrow::ToOwned;
use alloc::format;
use alloc::vec::Vec;

/// The marks of a line in the order they are drawn.
fn marks(line: &LegLine) -> Vec<(Mark, Phase)> {
    let strokes = line.strokes.iter();
    strokes.map(|stroke| (stroke.mark, stroke.phase)).collect()
}

/// The line of the plan's leg `index`.
fn line(flier: &Flier, index: usize) -> LegLine {
    let mut lines = flier.suite.plan_lines().into_iter();
    lines.find(|line| line.index == Some(index)).unwrap()
}

/// Takes the aircraft along `pieces`, a tenth of a mile at a time.
fn follow(flier: &mut Flier, pieces: &[Segment]) {
    for piece in pieces {
        let steps = (piece.length_nm() * 10.0) as u32;
        for step in 0..=steps {
            let along_nm = f64::from(step) / 10.0;
            flier.at = piece.place(along_nm);
            flier.heading_true = piece.course_at(along_nm);
            flier.fly(0.1);
        }
    }
    // On over the end of the last piece.
    flier.fly(5.0);
}

fn flown(line: &LegLine) -> Vec<Segment> {
    let strokes = line.strokes.iter();
    let strokes = strokes.filter(|stroke| stroke.mark != Mark::Dots);
    strokes.flat_map(|stroke| stroke.pieces.clone()).collect()
}

/// The greatest distance of a place on `way` from the nearest one on `pattern`.
fn beside_nm(way: &[Segment], pattern: &[Segment]) -> f64 {
    let places = |pieces: &[Segment]| {
        let places = pieces.iter().flat_map(|piece| {
            let step_nm = piece.length_nm() / 200.0;
            (0..=200).map(move |step| piece.place(step_nm * f64::from(step)))
        });
        places.collect::<Vec<_>>()
    };
    let pattern = places(pattern);
    let off = |at: &LatLon| {
        let away = pattern.iter().map(|to| at.distance_nm(*to));
        away.fold(f64::INFINITY, f64::min)
    };
    places(way).iter().map(off).fold(0.0, f64::max)
}

const FIX_NM: f64 = 20.0;

/// Toward a hold twenty miles west of the field, eastbound, with a leg behind it.
fn toward_hold(inbound_deg: f64) -> Flier {
    let given = Given {
        course_deg: Some(inbound_deg),
        turn: Some(Side::Right),
        length: Some(Length::Distance(4.0)),
        ..Given::default()
    };
    let fix = at(270.0, FIX_NM);
    let to = published(Code::Tf, "HOLD", fix, Given::default());
    let hold = published(Code::Hm, "HOLD", fix, given);
    let on = published(Code::Tf, "FIELD", at(0.0, 0.0), Given::default());
    before([to, hold, on].into(), 0)
}

/// The meridians draw together by no more than this from one end of a hold to the other.
const MERIDIANS_DEG: f64 = 0.3;

/// Two straight lines as long as each other and two half circles, from the fix to the fix.
fn assert_even(pieces: &[Segment], inbound_deg: f64, told: &str) {
    let fix = at(270.0, FIX_NM);
    let round = |segment: &&Segment| segment.radius_nm().is_some();
    let (turns, lines): (Vec<&Segment>, Vec<&Segment>) = pieces.iter().partition(round);
    let [there, back] = lines[..] else {
        panic!("{told}: {pieces:?}");
    };
    assert!(
        (there.length_nm() - back.length_nm()).abs() < 0.01,
        "{told}"
    );
    assert!((back.length_nm() - 4.0).abs() < 0.01, "{told}");
    let turned: Vec<f64> = turns.iter().map(|turn| turn.turned_deg()).collect();
    let is_half = |deg: &f64| (deg - 180.0).abs() < MERIDIANS_DEG;
    assert!(
        turned.len() == 2 && turned.iter().all(is_half),
        "{told}: {turned:?}"
    );
    assert!(
        is_near(pieces[0].start(), fix) && is_near(back.end(), fix),
        "{told}"
    );
    let off = wrap_180(back.end_course_deg() - inbound_deg);
    assert!(off.abs() < 0.1, "{told}: {off}");
}

/// Dots until the aircraft is in the hold, with the way in as arrows in the colour of the leg;
/// from the fix inbound on arrows round the pattern alone; dots again behind the aircraft.
#[test]
fn a_hold_and_the_way_into_it_are_told_apart() {
    use Mark::{Arrows, Dots, Inbound};
    use Phase::{Active, Ahead, Flown};
    // Straight in, across, beside the inbound line and over against it.
    for (inbound_deg, is_pattern) in [(90.0, true), (30.0, false), (300.0, false), (250.0, false)] {
        let told = format!("{inbound_deg}");
        let mut flier = toward_hold(inbound_deg);
        let ahead = line(&flier, 1);
        assert_even(&ahead.pieces, inbound_deg, &told);
        assert!(
            marks(&line(&flier, 0))
                .iter()
                .all(|(_, phase)| *phase == Active)
        );
        let entered = |phase| [(Dots, Ahead), (Arrows, phase), (Inbound, phase)];
        let whole = marks(&ahead);
        if is_pattern {
            assert_eq!(whole, [(Dots, Ahead)], "{told}");
        } else {
            assert_eq!(whole, entered(Ahead), "{told}");
        }
        // Behind the fix the hold is the leg flown.
        flier.at = at(270.0, FIX_NM);
        flier.fly(1.0);
        assert_eq!(flier.suite.fms.active_index(), Some(1), "{told}");
        let first = line(&flier, 1);
        let round = [(Arrows, Active), (Inbound, Active)];
        if is_pattern {
            assert_eq!(marks(&first), round, "{told}");
        } else {
            assert_eq!(marks(&first), entered(Active), "{told}");
        }
        follow(&mut flier, &flown(&first));
        let again = line(&flier, 1);
        assert_eq!(marks(&again), round, "{told}");
        assert_even(&again.pieces, inbound_deg, &told);
        flier
            .ask(at_navigator(PlanCommand::ActivateLeg(2)))
            .unwrap();
        flier.fly(0.1);
        assert_eq!(marks(&line(&flier, 1)), [(Dots, Flown)], "{told}");
    }
}

/// A hold can be the leg flown from afar. The way to its fix is drawn until that is crossed.
#[test]
fn the_way_to_a_hold_is_over_at_its_fix() {
    use Mark::{Arrows, Dots, Inbound, Line};
    use Phase::{Active, Ahead};
    for (inbound_deg, is_pattern) in [(90.0, true), (250.0, false)] {
        let mut flier = toward_hold(inbound_deg);
        flier
            .ask(at_navigator(PlanCommand::ActivateLeg(1)))
            .unwrap();
        flier.fly(0.1);
        let to = marks(&line(&flier, 1));
        let ahead = [
            (Line, Active),
            (Dots, Ahead),
            (Arrows, Ahead),
            (Inbound, Ahead),
        ];
        assert_eq!(to, ahead[..if is_pattern { 2 } else { 4 }], "{inbound_deg}");
        let way = line(&flier, 1).strokes[0].pieces.clone();
        follow(&mut flier, &way);
        let behind = marks(&line(&flier, 1));
        let entered = [(Dots, Ahead), (Arrows, Active), (Inbound, Active)];
        assert_eq!(behind, entered[usize::from(is_pattern)..], "{inbound_deg}");
    }
}

/// The first time round a hold is flown beside its pattern: outside of it when the aircraft
/// comes from outside, by a third more than the radius of its turns at the most.
#[test]
fn the_way_into_a_hold_stays_near_its_pattern() {
    for step in 0..36 {
        let inbound_deg = f64::from(step) * 10.0;
        let hold = line(&toward_hold(inbound_deg), 1);
        let pattern = &hold.pieces;
        let radius_nm = pattern.iter().find_map(Segment::radius_nm).unwrap().abs();
        let off_nm = beside_nm(&flown(&hold), pattern);
        assert!(
            off_nm < 1.4 * radius_nm,
            "{inbound_deg}: {off_nm} of {radius_nm}"
        );
    }
}

/// On the way to the final approach fix.
fn missed_approach() -> Flier {
    let mut flier = Flier::at(270.0, 14.0, 90.0);
    flier.world = World::coded();
    let approach = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09Y".to_owned(),
        transition: None,
        activate: true,
    };
    flier.ask(at_navigator(approach)).unwrap();
    flier.fly(0.1);
    flier
}

/// Of all lines the missed approach alone is only that, its heading and its hold with it,
/// until the crew begins it.
#[test]
fn a_missed_approach_is_one_thin_line_until_it_is_begun() {
    let mut flier = missed_approach();
    let legs = flier.suite.fms.plan.legs.clone();
    let is_missed = |leg: &PlanLeg| leg.role() == FixRole::Missed;
    let first = legs.iter().position(is_missed).unwrap();
    let has = |of: fn(&PlanLeg) -> bool| legs.iter().skip(first).any(of);
    assert!(has(PlanLeg::is_hold));
    let phases = |flier: &Flier, index: usize| -> Vec<_> {
        let line = line(flier, index);
        marks(&line)
    };
    for index in first..legs.len() {
        let marks = phases(&flier, index);
        let is_line = |mark: &(Mark, Phase)| *mark == (Mark::Line, Phase::Missed);
        assert!(
            !marks.is_empty() && marks.iter().all(is_line),
            "{index}: {marks:?}"
        );
    }
    let active = flier.suite.fms.active_index().unwrap();
    assert!(active < first);
    let ahead = (active + 1..first).flat_map(|index| phases(&flier, index));
    let ahead: Vec<_> = ahead.collect();
    assert!(
        ahead.iter().all(|(_, phase)| *phase == Phase::Ahead),
        "{ahead:?}"
    );
    flier
        .ask(at_navigator(PlanCommand::ActivateLeg(first)))
        .unwrap();
    flier.fly(0.1);
    // Above the altitude its first leg climbs to the next one is flown at once.
    let active = flier.suite.fms.active_index().unwrap();
    assert!(active >= first && active < legs.len() - 1);
    for line in flier.suite.plan_lines() {
        let wanted = match line.index.unwrap() {
            index if index < active => Phase::Flown,
            index if index == active => Phase::Active,
            _ => Phase::Ahead,
        };
        let marks = marks(&line);
        assert!(
            marks.iter().all(|(_, phase)| *phase == wanted),
            "{:?}: {marks:?}",
            line.index
        );
    }
    assert!(phases(&flier, legs.len() - 1).contains(&(Mark::Dots, Phase::Ahead)));
}

/// Out on a line, then arrows aside and round, and back to the line inbound as arrows in the
/// colour of the leg they belong to.
#[test]
fn a_procedure_turn_is_arrows_from_where_it_turns_aside() {
    use Mark::{Arrows, Line};
    use Phase::{Active, Ahead};
    let barb = Given {
        course_deg: Some(225.0),
        turn: Some(Side::Right),
        length: Some(Length::Distance(10.0)),
        ..Given::default()
    };
    let inbound = Given {
        course_deg: Some(90.0),
        ..Given::default()
    };
    let fix = at(270.0, 12.0);
    let legs = [
        published(Code::Tf, "TURN", fix, Given::default()),
        published(Code::Pi, "TURN", fix, barb),
        published(Code::Cf, "TURN", fix, inbound),
    ];
    let mut flier = before(legs.into(), 0);
    flier.at = at(270.0, 8.0);
    flier.heading_true = 270.0;
    flier.fly(0.1);
    for (index, phase) in [(0, Ahead), (1, Active)] {
        flier
            .ask(at_navigator(PlanCommand::ActivateLeg(index)))
            .unwrap();
        flier.fly(0.1);
        assert_eq!(marks(&line(&flier, 1)), [(Line, phase), (Arrows, phase)]);
        assert_eq!(marks(&line(&flier, 2)), [(Arrows, Ahead), (Line, Ahead)]);
    }
    let turn = line(&flier, 1);
    let [out, round] = &turn.strokes[..] else {
        panic!("{turn:?}");
    };
    let off = |piece: &Segment| wrap_180(piece.end_course_deg() - 270.0).abs();
    assert!(off(out.pieces.last().unwrap()) < 0.5);
    let turned: f64 = round.pieces.iter().map(Segment::turned_deg).sum();
    assert!((turned.abs() - 135.0).abs() < 1.0, "{turned}");
    follow(&mut flier, &turn.pieces);
    assert_eq!(flier.suite.fms.active_index(), Some(2));
    assert_eq!(marks(&line(&flier, 2)), [(Arrows, Active), (Line, Active)]);
    assert_eq!(marks(&line(&flier, 1)), [(Line, Phase::Flown)]);
}

/// The plate tells the crew whether the procedure goes on behind the heading it has to end.
#[test]
fn a_heading_is_arrows_with_gaps_and_says_what_comes_behind_it() {
    let heading = |deg| Given {
        course_deg: Some(deg),
        ..Given::default()
    };
    let to = published(Code::Tf, "TO", at(270.0, 20.0), Given::default());
    let on = published(Code::If, "ON", at(270.0, 10.0), Given::default());
    let own = PlanLeg::to(crate::demo::point(
        "OWN",
        crate::navdata::PointKind::Fix,
        0.0,
        9.0,
    ));
    let away = published(Code::Vm, "", at(0.0, 0.0), heading(130.0));
    for (behind, plate) in [
        (Some(on), Some("Vectors")),
        (Some(own), Some("MANSEQ")),
        (None, Some("MANSEQ")),
    ] {
        let legs = [to.clone(), away.clone()].into_iter().chain(behind);
        let mut flier = before(legs.collect(), 0);
        for (index, phase) in [(0, Phase::Ahead), (1, Phase::Active)] {
            flier
                .ask(at_navigator(PlanCommand::ActivateLeg(index)))
                .unwrap();
            flier.fly(0.1);
            let line = line(&flier, 1);
            assert_eq!(marks(&line), [(Mark::Heading, phase)]);
            assert_eq!(line.plate, plate);
        }
        let others = flier.suite.plan_lines().into_iter();
        let others = others.filter(|line| line.index != Some(1));
        assert!(others.into_iter().all(|line| line.plate.is_none()));
    }
}
