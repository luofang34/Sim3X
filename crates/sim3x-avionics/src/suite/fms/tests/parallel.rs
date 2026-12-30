//! A course beside the plan: navigator's guide, "Parallel Track".

use super::steering::{at_navigator, plan};
use crate::command::{Command, VnavCommand};
use crate::demo::{FIELD, Flier, Procedure, World, point};
use crate::earth::LatLon;
use crate::legs::{Code, Fix, Given, Leg, Length, Side};
use crate::navdata::{
    ApproachGuidance, NavPoint, PointKind, ProcedureHead, ProcedureKind, ProcedureLeg,
};
use crate::refusal::{PlanRefusal, Refusal};
use crate::suite::afcs::AfcsKey;
use crate::suite::fms::{
    CrewHold, NavigatorMessage, ParallelLimit, ParallelTrack, PlanCommand, PlanEdit, PlanSource,
};
use crate::suite::vnav::{VnavLimit, VnavProfile};
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

/// The first leg of the plan leads forty miles to the east, to thirty miles west of the airport.
const FIRST: [f64; 2] = [270.0, 70.0];
const CORNER: [f64; 2] = [270.0, 30.0];

fn at([deg, nm]: [f64; 2]) -> LatLon {
    FIELD.moved(deg, nm)
}

fn beside(side: Side, nm: f64) -> Command {
    plan(PlanCommand::Parallel(Some(ParallelTrack { side, nm })))
}

fn insert(flier: &mut Flier, ident: &str, to: LatLon) {
    let new = NavPoint {
        at: to,
        ..point(ident, PointKind::Fix, 0.0, 0.0)
    };
    let insert = PlanEdit::Insert(usize::MAX, Box::new(new));
    flier.ask(plan(PlanCommand::Edit(insert))).unwrap();
}

/// Along a plan of two legs that turns by `turn_deg` behind the first, by the autopilot.
fn along(turn_deg: f64) -> Flier {
    let mut flier = Flier::at(FIRST[0], 65.0, 90.0);
    insert(&mut flier, "ALPHA", at(FIRST));
    insert(&mut flier, "BRAVO", at(CORNER));
    insert(&mut flier, "CHARL", at(CORNER).moved(90.0 + turn_deg, 30.0));
    flier.fly(0.1);
    for key in [AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude] {
        flier.send(Command::Afcs(key));
    }
    flier
}

fn is_beside(flier: &Flier) -> bool {
    flier.suite.fms.parallel().is_some()
}

fn tells(flier: &Flier, message: NavigatorMessage) -> bool {
    flier.suite.fms.navigator.messages.contains(&message)
}

/// Why the crew is told that the course cannot go on.
fn limits(flier: &Flier) -> Vec<ParallelLimit> {
    let messages = flier.suite.fms.navigator.messages.iter();
    messages
        .filter_map(|message| match message {
            NavigatorMessage::NoParallel(limit) => Some(*limit),
            _ => None,
        })
        .collect()
}

/// How far the aircraft is to the right of the plan's leg `index`, and how far the needle says
/// it is off.
fn off(flier: &Flier, index: usize) -> (f64, f64) {
    let legs = &flier.suite.fms.plan.legs;
    let [from, to] = [index - 1, index].map(|leg| legs[leg].place().unwrap());
    let shown = flier.suite.fms.guidance.unwrap().across_nm.unwrap();
    let right = flier.at.about(from, from.course_deg(to)).across_nm;
    (right, shown)
}

#[test]
fn the_course_lies_beside_the_plan_and_turns_with_it() {
    for (side, right_nm) in [(Side::Right, 5.0), (Side::Left, -5.0)] {
        for turn_deg in [60.0, -60.0] {
            let told = alloc::format!("{side:?} {turn_deg}");
            let mut flier = along(turn_deg);
            flier.ask(beside(side, 5.0)).unwrap();
            flier.fly(0.1);
            let guidance = flier.suite.fms.guidance.unwrap();
            assert!((guidance.across_nm.unwrap() + right_nm).abs() < 0.1);
            flier.fly(600.0);
            let (right, shown) = off(&flier, 1);
            assert!((right - right_nm).abs() < 0.3, "{told} {right}");
            assert!(shown.abs() < 0.1, "{told} {shown}");
            let on = |f: &Flier| f.suite.fms.active_index() == Some(2);
            assert!(flier.fly_until(1_000.0, on), "{told}");
            flier.fly(300.0);
            let (right, shown) = off(&flier, 2);
            assert!((right - right_nm).abs() < 0.3, "{told} {right}");
            assert!(shown.abs() < 0.1, "{told} {shown}");
            assert!(is_beside(&flier));
        }
    }
}

/// What is left to the end is counted from as far before it as the plan lies beside. From there
/// the crew comes back to the plan.
#[test]
fn the_course_ends_with_the_plan() {
    let mut flier = along(0.0);
    flier.ask(beside(Side::Right, 5.0)).unwrap();
    let ending = |f: &Flier| tells(f, NavigatorMessage::ParallelEnds);
    assert!(flier.fly_until(3_000.0, ending));
    let end = at(CORNER).moved(90.0, 30.0);
    let ahead_nm = -flier.at.about(end, 90.0).along_nm;
    assert!((ahead_nm - 5.0).abs() < 0.1, "{ahead_nm}");
    assert_eq!(limits(&flier), []);
    let left_s = flier.suite.fms.navigator.advice.parallel_ends_s.unwrap();
    let speed_kt = flier.suite.sensed.gps.unwrap().ground_speed_kt;
    assert!((left_s - 5.0 / speed_kt * 3_600.0).abs() < 5.0, "{left_s}");
    assert!(flier.fly_until(left_s + 10.0, |f| !is_beside(f)));
    flier.fly(0.1);
    assert!(!ending(&flier));
    let (right, shown) = off(&flier, 2);
    assert!((right - shown).abs() < 0.1 && right > 4.0, "{right}");
}

/// Where the turn is too sharp or a hold is flown the plan itself is flown on.
#[test]
fn the_course_ends_where_it_cannot_follow_the_plan() {
    let sharp = along(130.0);
    let mut held = along(0.0);
    let how = CrewHold {
        inbound_deg: 101.0,
        turn: Side::Right,
        length: Length::Time(60.0),
        cleared_s: None,
    };
    let hold = PlanCommand::Edit(PlanEdit::Hold(1, how));
    held.ask(plan(hold)).unwrap();
    for (mut flier, limit) in [(sharp, ParallelLimit::Turn), (held, ParallelLimit::Leg)] {
        flier.ask(beside(Side::Left, 4.0)).unwrap();
        let next = |f: &Flier| f.suite.fms.active_index() == Some(2);
        let ends = |f: &Flier| tells(f, NavigatorMessage::ParallelEnds);
        assert_eq!(limits(&flier), []);
        assert!(flier.fly_until(2_000.0, ends));
        assert_eq!(limits(&flier), [limit]);
        assert!(is_beside(&flier) && !next(&flier));
        assert!(flier.fly_until(400.0, next));
        assert!(!is_beside(&flier));
        assert_eq!(limits(&flier), []);
        let to = flier.suite.fms.leg.as_ref().unwrap().to.place();
        assert_eq!(to, flier.suite.fms.plan.legs[2].place());
    }
}

/// Along a plan of one leg with the procedure `key` of the airport behind it.
pub(super) fn along_procedure(world: World, key: &str, transition: Option<&str>) -> Flier {
    let mut flier = along(0.0);
    let remove = PlanCommand::Edit(PlanEdit::Remove(2));
    flier.ask(plan(remove)).unwrap();
    flier.world = world;
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: key.to_owned(),
        transition: transition.map(ToOwned::to_owned),
        activate: false,
    };
    flier.ask(at_navigator(load)).unwrap();
    flier
}

/// With an arrival over two points before the airport.
pub(super) fn with_arrival() -> World {
    let to = |ident, code, nm| {
        let point = point(ident, PointKind::Fix, 270.0, nm);
        let given = Given {
            fix: Some(Fix {
                ident: point.ident,
                at: point.at,
            }),
            ..Given::default()
        };
        ProcedureLeg {
            leg: Leg::coded(code, &given).unwrap(),
            point: Some(point),
        }
    };
    let arrival = Procedure {
        airport: "KTST".to_owned(),
        head: ProcedureHead {
            key: "WEST1".to_owned(),
            title: "WEST1".to_owned(),
            kind: ProcedureKind::Arrival,
            runway: None,
            guidance: ApproachGuidance::Visual,
            also: Vec::new(),
            transitions: Vec::new(),
        },
        ways: vec![(
            None,
            vec![to("DELTA", Code::If, 18.0), to("ECHOO", Code::Tf, 5.0)],
        )],
    };
    World {
        procedures: vec![arrival],
        ..World::default()
    }
}

#[test]
fn the_course_goes_on_along_an_arrival() {
    let mut flier = along_procedure(with_arrival(), "WEST1", None);
    flier.ask(beside(Side::Left, 4.0)).unwrap();
    for (index, ident) in [(2, "DELTA"), (3, "ECHOO")] {
        assert!(flier.fly_until(2_000.0, |f| f.suite.fms.active_index() == Some(index)));
        assert_eq!(flier.suite.fms.plan.legs[index].ident(), ident);
        flier.fly(60.0);
        let (right, shown) = off(&flier, index);
        assert!((right + 4.0).abs() < 0.3, "{ident} {right}");
        assert!(shown.abs() < 0.1, "{ident} {shown}");
    }
}

/// The leg to the fix at which an approach begins is flown beside the plan as those before it,
/// and none behind it (190-01004-03 Rev. P, chapter 17).
#[test]
fn the_course_ends_where_the_approach_begins() {
    let mut flier = along_procedure(World::coded(), "R09Y", Some("INTER"));
    let begin = flier.suite.fms.plan.legs[2].point().unwrap().clone();
    assert_eq!(begin.ident.as_str(), "INTER");
    // The leg there belongs to the approach, so no point is put along it.
    let along = PlanEdit::AlongTrack(2, -3);
    let refused = flier.ask(plan(PlanCommand::Edit(along)));
    assert_eq!(refused, Err(Refusal::NoSuchWaypoint));
    flier.ask(beside(Side::Left, 4.0)).unwrap();
    let on = |index| move |f: &Flier| f.suite.fms.active_index() == Some(index);
    assert!(flier.fly_until(2_000.0, on(2)));
    flier.fly(100.0);
    assert_eq!(limits(&flier), []);
    let (right, shown) = off(&flier, 2);
    assert!(
        (right + 4.0).abs() < 0.3 && shown.abs() < 0.1,
        "{right} {shown}"
    );
    assert!(flier.fly_until(1_000.0, |f| tells(f, NavigatorMessage::ParallelEnds)));
    assert_eq!(limits(&flier), [ParallelLimit::Approach]);
    let ahead_nm = -flier.at.about(begin.at, 90.0).along_nm;
    assert!((ahead_nm - 4.0).abs() < 0.1, "{ahead_nm}");
    assert!(flier.fly_until(400.0, on(3)));
    let ahead_nm = -flier.at.about(begin.at, 90.0).along_nm;
    assert!(ahead_nm.abs() < 0.2, "{ahead_nm}");
    assert!(!is_beside(&flier));
    assert_eq!(limits(&flier), []);
    // On the approach none begins.
    assert!(!could_be(&flier, Side::Left, 4.0));
    let none = Err(PlanRefusal::NoParallel.into());
    assert_eq!(flier.ask(beside(Side::Left, 4.0)), none);
}

#[test]
fn the_crew_goes_back_to_the_plan() {
    let own = |flier: &Flier| {
        let fms = &flier.suite.fms;
        let index = fms.active_index()?;
        let to = fms.leg.as_ref()?.to.place();
        Some(to == fms.plan.legs[index].place())
    };
    let direct = |flier: &Flier| {
        let to = flier.suite.fms.plan.legs[2].point().unwrap().clone();
        PlanCommand::DirectTo(Box::new(to), None)
    };
    let mut flier = along(30.0);
    let direct = direct(&flier);
    for leave in [
        PlanCommand::Parallel(None),
        PlanCommand::Obs(Some(101.0)),
        direct,
    ] {
        flier.send(plan(PlanCommand::ActivateLeg(1)));
        flier.ask(beside(Side::Right, 3.0)).unwrap();
        flier.fly(1.0);
        assert_eq!(own(&flier), Some(false));
        flier.ask(plan(leave.clone())).unwrap();
        flier.fly(1.0);
        assert!(!is_beside(&flier), "{leave:?}");
        assert_eq!(own(&flier), Some(true), "{leave:?}");
    }
}

/// Another waypoint ahead moves the course, and the leg that is flown goes on beside the plan.
#[test]
fn a_change_of_the_plan_moves_the_course() {
    let mut flier = along(0.0);
    flier.ask(beside(Side::Right, 5.0)).unwrap();
    flier.fly(600.0);
    let turned = NavPoint {
        at: at(CORNER).moved(150.0, 20.0),
        ..point("DELTA", PointKind::Fix, 0.0, 0.0)
    };
    let insert = PlanEdit::Insert(2, Box::new(turned));
    flier.ask(plan(PlanCommand::Edit(insert))).unwrap();
    flier.fly(0.1);
    assert!(is_beside(&flier));
    let on = |f: &Flier| f.suite.fms.active_index() == Some(2);
    assert!(flier.fly_until(1_200.0, on));
    flier.fly(200.0);
    let (right, shown) = off(&flier, 2);
    assert!((right - 5.0).abs() < 0.3 && shown.abs() < 0.1, "{right}");
}

/// What a crew that only looks at it is told.
fn could_be(flier: &Flier, side: Side, nm: f64) -> bool {
    let track = ParallelTrack { side, nm };
    flier.suite.fms.could_fly_beside(track)
}

#[test]
fn what_cannot_be_flown_beside_is_refused() {
    let mut flier = along(60.0);
    assert!(could_be(&flier, Side::Right, 5.0));
    for nm in [0.5, 100.0, f64::NAN] {
        assert!(!could_be(&flier, Side::Left, nm), "{nm}");
        let refused = flier.ask(beside(Side::Left, nm));
        assert_eq!(refused, Err(Refusal::ValueOutOfRange), "{nm}");
    }
    // Inside this corner there is no room so far from the plan.
    let none = Err(PlanRefusal::NoParallel.into());
    assert!(!could_be(&flier, Side::Right, 80.0));
    assert_eq!(flier.ask(beside(Side::Right, 80.0)), none);
    assert!(!is_beside(&flier));
    let to = flier.suite.fms.plan.legs[2].point().unwrap().clone();
    flier.send(plan(PlanCommand::DirectTo(Box::new(to), None)));
    assert!(!could_be(&flier, Side::Right, 5.0));
    assert_eq!(flier.ask(beside(Side::Right, 5.0)), none);
    flier.send(plan(PlanCommand::Source(PlanSource::Internal)));
    // On a leg of the display's own plan too.
    for (ident, to) in [("ALPHA", FIRST), ("BRAVO", CORNER)] {
        insert(&mut flier, ident, at(to));
    }
    flier.send(plan(PlanCommand::ActivateLeg(1)));
    assert_eq!(flier.suite.fms.active_index(), Some(1));
    let only = Err(PlanRefusal::NavigatorOnly.into());
    assert!(!could_be(&flier, Side::Right, 5.0));
    assert_eq!(flier.ask(beside(Side::Right, 5.0)), only);
}

#[test]
fn no_descent_is_flown_beside_the_plan() {
    let mut flier = along(0.0);
    flier.send(Command::Vnav(VnavCommand::Set(Some(VnavProfile {
        waypoint: "CHARL".to_owned(),
        rate_fpm: 500.0,
        altitude_ft: 1_000.0,
        above_waypoint: false,
        before_nm: 0.0,
    }))));
    flier.fly(1.0);
    assert!(flier.suite.vnav.path.is_some());
    flier.ask(beside(Side::Right, 5.0)).unwrap();
    flier.fly(1.0);
    assert!(flier.suite.vnav.path.is_none());
    let message = NavigatorMessage::NoDescent(VnavLimit::Parallel);
    assert!(tells(&flier, message));
    flier.ask(plan(PlanCommand::Parallel(None))).unwrap();
    flier.fly(1.0);
    assert!(flier.suite.vnav.path.is_some());
}
