//! Holds that the crew makes: navigator's guide, "Hold at Waypoint" and "Direct-To a
//! User-Defined Hold".

use super::steering::{at_navigator, plan};
use super::{eastbound, idents};
use crate::command::Command;
use crate::demo::{Flier, World, point};
use crate::earth::AlongAcross;
use crate::legs::{Length, Side};
use crate::navdata::{FixRole, PointKind};
use crate::refusal::{PlanRefusal, Refusal};
use crate::suite::afcs::AfcsKey;
use crate::suite::fms::{
    CrewHold, NavigatorCommand, NavigatorMessage, PlanCommand, PlanEdit, PlanLeg, PlanSource,
    StoredCommand,
};
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

/// Inbound toward the east: magnetic north lies eleven degrees west of true north.
const INBOUND_DEG: f64 = 101.0;

fn hold(turn: Side, length: Length) -> CrewHold {
    CrewHold {
        inbound_deg: INBOUND_DEG,
        turn,
        length,
        cleared_s: None,
    }
}

fn minute() -> CrewHold {
    hold(Side::Right, Length::Time(60.0))
}

fn edit(flier: &mut Flier, edit: PlanEdit) -> Result<(), Refusal> {
    flier.ask(plan(PlanCommand::Edit(edit)))
}

/// Along the plan by the autopilot.
fn steered(mut flier: Flier) -> Flier {
    for key in [AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude] {
        flier.send(Command::Afcs(key));
    }
    flier
}

fn is_holding(flier: &Flier) -> bool {
    flier.suite.fms.is_holding()
}

/// How far the aircraft gets to the right of the inbound course and to the left, and before the
/// fix, in `seconds`, nautical miles.
fn reach(flier: &mut Flier, fix: &str, seconds: f64) -> [f64; 3] {
    let legs = flier.suite.fms.leg.iter().map(|leg| &leg.to);
    let at = legs.filter_map(|leg| leg.point()).find(|p| p.ident == *fix);
    let at = at.unwrap().at;
    let mut most = [0.0_f64; 3];
    for _ in 0..(seconds as u32) {
        flier.fly(1.0);
        let place = flier.at.about(at, 90.0);
        let now = [place.across_nm, -place.across_nm, -place.along_nm];
        most.iter_mut()
            .zip(now)
            .for_each(|(most, now)| *most = most.max(now));
    }
    most
}

#[test]
fn a_hold_at_a_waypoint_is_flown_until_the_crew_leaves_it() {
    for (turn, length) in [
        (Side::Right, Length::Time(60.0)),
        (Side::Left, Length::Distance(4.0)),
    ] {
        let mut flier = steered(eastbound());
        edit(&mut flier, PlanEdit::Hold(1, hold(turn, length))).unwrap();
        assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "BRAVO", "CHARL"]);
        assert!(!flier.suite.fms.is_suspended());
        assert!(flier.fly_until(300.0, is_holding));
        flier.fly(30.0);
        assert_eq!(flier.suite.fms.phase_label(), "SUSP");
        let [right, left, before] = reach(&mut flier, "BRAVO", 900.0);
        let (inside, outside) = match turn {
            Side::Right => (right, left),
            Side::Left => (left, right),
        };
        assert!((0.8..2.5).contains(&inside), "{turn:?} {inside}");
        assert!(outside < 0.2, "{turn:?} {outside}");
        let straight_nm = match length {
            Length::Time(s) => 100.0 * s / 3_600.0,
            Length::Distance(nm) => nm,
        };
        let more_nm = before - straight_nm;
        assert!((0.0..1.5).contains(&more_nm), "{turn:?} {before}");
        assert!(is_holding(&flier));
        flier.ask(plan(PlanCommand::Resume)).unwrap();
        assert!(flier.fly_until(400.0, |f| f.suite.fms.active_index() == Some(3)));
        flier.fly(60.0);
        let guidance = flier.suite.fms.guidance.unwrap();
        assert!(guidance.across_nm.unwrap().abs() < 0.1);
        assert_eq!(flier.suite.fms.phase_label(), "ENR");
    }
}

#[test]
fn a_hold_goes_with_its_waypoint() {
    let mut flier = eastbound();
    edit(&mut flier, PlanEdit::Hold(1, minute())).unwrap();
    // It is changed at its waypoint or where it stands.
    for index in [1, 2] {
        let other = hold(Side::Left, Length::Distance(index as f64));
        edit(&mut flier, PlanEdit::Hold(index, other)).unwrap();
        assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "BRAVO", "CHARL"]);
    }
    let holds = |flier: &Flier| {
        let legs = flier.suite.fms.plan.legs.iter();
        let holds = legs.enumerate().filter(|(_, leg)| leg.is_crew_hold());
        let places: alloc::vec::Vec<usize> = holds.map(|(place, _)| place).collect();
        places
    };
    // Nothing comes between the two.
    let new = Box::new(point("DELTA", PointKind::Fix, 270.0, 25.0));
    edit(&mut flier, PlanEdit::Insert(2, new)).unwrap();
    assert_eq!(
        idents(&flier),
        ["ALPHA", "BRAVO", "BRAVO", "DELTA", "CHARL"]
    );
    assert_eq!(holds(&flier), [2]);
    edit(&mut flier, PlanEdit::Move(1, 3)).unwrap();
    assert_eq!(
        idents(&flier),
        ["ALPHA", "DELTA", "BRAVO", "BRAVO", "CHARL"]
    );
    assert_eq!(holds(&flier), [3]);
    let alone = edit(&mut flier, PlanEdit::Move(3, 0));
    assert_eq!(alone, Err(Refusal::NoSuchWaypoint));
    edit(&mut flier, PlanEdit::Move(1, 3)).unwrap();
    assert_eq!(
        idents(&flier),
        ["ALPHA", "BRAVO", "BRAVO", "DELTA", "CHARL"]
    );
    edit(&mut flier, PlanEdit::Remove(1)).unwrap();
    assert_eq!(idents(&flier), ["ALPHA", "DELTA", "CHARL"]);
    // Alone it can be taken out, and the other way round it is not flown.
    edit(&mut flier, PlanEdit::Hold(1, minute())).unwrap();
    edit(&mut flier, PlanEdit::Remove(2)).unwrap();
    assert_eq!(idents(&flier), ["ALPHA", "DELTA", "CHARL"]);
    edit(&mut flier, PlanEdit::Hold(1, minute())).unwrap();
    edit(&mut flier, PlanEdit::Invert).unwrap();
    assert_eq!(idents(&flier), ["CHARL", "DELTA", "ALPHA"]);
}

/// A hold that is taken out while it is flown leaves the plan to go on.
#[test]
fn a_hold_that_is_removed_is_left() {
    let mut flier = steered(eastbound());
    edit(&mut flier, PlanEdit::Hold(1, minute())).unwrap();
    assert!(flier.fly_until(300.0, is_holding));
    flier.fly(60.0);
    edit(&mut flier, PlanEdit::Remove(2)).unwrap();
    flier.fly(0.1);
    assert_eq!(flier.suite.fms.active_index(), Some(2));
    assert!(!flier.suite.fms.is_suspended());
}

#[test]
fn a_hold_at_the_end_of_a_direct_course_to_a_point_of_the_plan_stays_in_the_plan() {
    let mut flier = steered(eastbound());
    let charl = flier.suite.fms.plan.legs[2].point().unwrap().clone();
    let hold = PlanCommand::DirectToHold(Box::new(charl), None, minute());
    flier.ask(plan(hold)).unwrap();
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL", "CHARL"]);
    assert_eq!(flier.suite.fms.active_index(), Some(2));
    assert!(flier.fly_until(700.0, is_holding));
    // Given again it leads back to the fix, and round from there.
    flier.fly(100.0);
    let charl = flier.suite.fms.plan.legs[2].point().unwrap().clone();
    let again = hold_direct(charl);
    flier.ask(again).unwrap();
    flier.fly(0.1);
    assert!(!is_holding(&flier));
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL", "CHARL"]);
    assert!(flier.fly_until(400.0, is_holding));
}

fn hold_direct(to: crate::navdata::NavPoint) -> Command {
    let how = hold(Side::Left, Length::Time(90.0));
    plan(PlanCommand::DirectToHold(Box::new(to), None, how))
}

#[test]
fn a_hold_away_from_the_plan_is_flown_until_the_crew_goes_elsewhere() {
    let mut flier = steered(eastbound());
    let away = point("AWAY", PointKind::Fix, 270.0, 28.0);
    flier.ask(hold_direct(away)).unwrap();
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL"]);
    assert!(flier.fly_until(500.0, is_holding));
    let [right, left, _] = reach(&mut flier, "AWAY", 600.0);
    assert!(left > 0.8 && right < 0.2, "{left} {right}");
    assert_eq!(flier.suite.fms.phase_label(), "SUSP");
    let on = flier.ask(plan(PlanCommand::Resume));
    assert_eq!(on, Err(Refusal::NoNextLeg));
    flier.send(plan(PlanCommand::CancelDirect));
    flier.fly(0.1);
    assert!(!is_holding(&flier));
    assert_eq!(flier.suite.fms.active_index(), Some(2));
    // A direct course that is left before its end leaves the hold too.
    let away = point("AWAY", PointKind::Fix, 270.0, 10.0);
    flier.ask(hold_direct(away)).unwrap();
    let there = point("THERE", PointKind::Fix, 270.0, 24.0);
    flier.send(plan(PlanCommand::DirectTo(Box::new(there), None)));
    assert!(!flier.fly_until(900.0, is_holding));
}

#[test]
fn what_cannot_be_held_is_refused() {
    let mut flier = eastbound();
    for wrong in [
        hold(Side::Right, Length::Time(0.0)),
        hold(Side::Right, Length::Distance(f64::NAN)),
        CrewHold {
            inbound_deg: f64::INFINITY,
            ..minute()
        },
        CrewHold {
            cleared_s: Some(f64::NAN),
            ..minute()
        },
    ] {
        let refused = edit(&mut flier, PlanEdit::Hold(1, wrong));
        assert_eq!(refused, Err(Refusal::ValueOutOfRange), "{wrong:?}");
    }
    let nowhere = edit(&mut flier, PlanEdit::Hold(9, minute()));
    assert_eq!(nowhere, Err(Refusal::NoSuchWaypoint));
    // The display's own receiver goes straight from point to point.
    let only = Err(PlanRefusal::NavigatorOnly.into());
    flier.send(plan(PlanCommand::Stored(StoredCommand::Save(None))));
    let stored = StoredCommand::Edit(0, PlanEdit::Hold(1, minute()));
    assert_eq!(flier.ask(plan(PlanCommand::Stored(stored))), only);
    flier.send(plan(PlanCommand::Source(PlanSource::Internal)));
    assert_eq!(edit(&mut flier, PlanEdit::Hold(1, minute())), only);
    let to = point("AWAY", PointKind::Fix, 270.0, 28.0);
    assert_eq!(flier.ask(hold_direct(to)), only);
    // The legs of an approach stay together.
    let mut flier = eastbound();
    flier.world = World::coded();
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09Y".to_owned(),
        transition: Some("INTER".to_owned()),
        activate: false,
    };
    flier.ask(at_navigator(load)).unwrap();
    let mut legs = flier.suite.fms.plan.legs.iter();
    let inside = legs.position(|leg| leg.role() == FixRole::Final);
    let refused = edit(&mut flier, PlanEdit::Hold(inside.unwrap(), minute()));
    assert_eq!(refused, Err(PlanRefusal::PartOfApproach.into()));
}

#[test]
fn the_time_of_the_clearance_is_told_while_the_hold_is_ahead_or_flown() {
    let mut flier = steered(eastbound());
    let how = CrewHold {
        cleared_s: Some(1.8e9 + flier.uptime_s + 20.0),
        ..minute()
    };
    edit(&mut flier, PlanEdit::Hold(1, how)).unwrap();
    let tells = |flier: &Flier| {
        let navigator = &flier.suite.fms.navigator;
        let is_told = navigator.messages.contains(&NavigatorMessage::HoldExpired);
        (is_told, navigator.unread)
    };
    flier.fly(19.0);
    assert_eq!(tells(&flier), (false, false));
    flier.fly(2.0);
    assert_eq!(tells(&flier), (true, true));
    flier.send(Command::Navigator(NavigatorCommand::ReadMessages));
    flier.fly(1.0);
    assert_eq!(tells(&flier), (true, false));
    assert!(flier.fly_until(400.0, is_holding));
    flier.ask(plan(PlanCommand::Resume)).unwrap();
    assert!(flier.fly_until(400.0, |f| f.suite.fms.active_index() == Some(3)));
    flier.fly(0.1);
    assert_eq!(tells(&flier), (false, false));
}

/// Nobody flies it, and the plan stays as it is.
#[test]
fn the_way_round_a_hold_that_nobody_has_made() {
    let flier = eastbound();
    let fms = &flier.suite.fms;
    let bravo = fms.plan.legs[1].ends_at().unwrap();
    let way = |how| fms.round_hold(bravo.clone(), how, &flier.world);
    let round = way(hold(Side::Left, Length::Distance(4.0))).unwrap();
    let holds: Vec<_> = round.plan.legs.iter().map(PlanLeg::is_crew_hold).collect();
    assert_eq!((holds, round.active_index()), (vec![false, true], None));
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL"]);

    // The aircraft comes from the west and turns to the left, so it lies there and to the north.
    let lines = flier.suite.lines_along(&round);
    let pieces = lines.iter().flat_map(|line| &line.strokes);
    let pieces = pieces.flat_map(|stroke| &stroke.pieces);
    let places = pieces.flat_map(|piece| [piece.start(), piece.place(piece.length_nm() / 2.0)]);
    let places: Vec<_> = places.map(|at| at.about(bravo.at, 90.0)).collect();
    let most = |far: fn(&AlongAcross) -> f64| places.iter().map(far).fold(0.0, f64::max);
    let (west, north) = (most(|at| -at.along_nm), most(|at| -at.across_nm));
    let south = most(|at| at.across_nm);
    assert!((4.0..6.0).contains(&west), "{west}");
    assert!((0.5..4.0).contains(&north), "{north}");
    assert!(south < 0.1, "{south}");

    let never = hold(Side::Left, Length::Time(0.0));
    assert_eq!(way(never).unwrap_err(), Refusal::ValueOutOfRange);
}
