//! What the navigator tells before a turn and at the missed approach point: navigator's guide,
//! "Flying the LPV Approach" and "Flying the Missed Approach".

use super::insert;
use super::steering::at_navigator;
use crate::command::Command;
use crate::demo::Flier;
use crate::earth::wrap_180;
use crate::navdata::FixRole;
use crate::suite::afcs::AfcsKey;
use crate::suite::fms::{NavigatorCommand, PlanCommand, Sequence};
use alloc::borrow::ToOwned;

#[test]
fn a_turn_is_counted_down_from_ten_seconds() {
    // Ten miles to the east, then to the south-east.
    let mut flier = Flier::at(270.0, 24.0, 90.0);
    insert(&mut flier, "ALPHA", 270.0, 25.0);
    insert(&mut flier, "BRAVO", 270.0, 20.0);
    insert(&mut flier, "CHARL", 225.0, 20.0);
    flier.fly(0.1);
    for key in [AfcsKey::Autopilot, AfcsKey::Navigation] {
        flier.send(Command::Afcs(key));
    }
    let turn = |flier: &Flier| flier.suite.fms.navigator.advice.turn;
    assert_eq!(turn(&flier), None);
    assert!(flier.fly_until(300.0, |f| turn(f).is_some()));
    let first = turn(&flier).unwrap();
    assert_eq!(first.in_s, 10);
    let legs = &flier.suite.fms.plan.legs;
    let course = legs[1]
        .place()
        .unwrap()
        .course_deg(legs[2].place().unwrap());
    let off_deg = wrap_180(first.course_deg.unwrap() - course);
    assert!(off_deg.abs() < 0.5, "{off_deg}");
    let track = flier.suite.sensed.gps.unwrap().track_deg;
    let mut left_s = 10;
    while let Some(now) = turn(&flier) {
        assert!(now.in_s == left_s || now.in_s == left_s - 1, "{now:?}");
        left_s = now.in_s;
        flier.fly(0.5);
    }
    assert_eq!(left_s, 1);
    let begun = flier.suite.sensed.gps.unwrap().track_deg;
    assert!(wrap_180(begun - track).abs() < 3.0, "{begun}");
    flier.fly(5.0);
    let turning = flier.suite.sensed.gps.unwrap().track_deg;
    assert!(wrap_180(turning - track) > 5.0, "{turning}");
}

/// On the final course, a mile before the runway.
fn on_final() -> Flier {
    let mut flier = Flier::at(270.0, 1.0, 90.0);
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: None,
        activate: false,
    };
    flier.ask(at_navigator(load)).unwrap();
    let mut legs = flier.suite.fms.plan.legs.iter();
    let point = legs.position(|leg| leg.role() == FixRole::MissedApproachPoint);
    let leg = PlanCommand::ActivateLeg(point.unwrap());
    flier.ask(at_navigator(leg)).unwrap();
    flier.fly(0.1);
    flier
}

fn asks(flier: &Flier) -> bool {
    flier.suite.fms.navigator.advice.asks_missed
}

#[test]
fn it_asks_about_the_missed_approach_once_its_point_is_reached() {
    let stay = Command::Navigator(NavigatorCommand::RemainSuspended);
    let missed = at_navigator(PlanCommand::MissedApproach);
    for (answer, is_missed) in [(stay, false), (missed, true)] {
        let mut flier = on_final();
        assert!(!asks(&flier));
        assert!(flier.fly_until(60.0, asks));
        assert_eq!(flier.suite.fms.sequence, Sequence::Suspended);
        flier.fly(5.0);
        assert!(asks(&flier));
        flier.ask(answer).unwrap();
        flier.fly(5.0);
        assert!(!asks(&flier));
        assert_eq!(flier.suite.fms.on_missed(), is_missed);
        let waits = flier.suite.fms.sequence == Sequence::Suspended;
        assert_eq!(waits, !is_missed);
    }
}
