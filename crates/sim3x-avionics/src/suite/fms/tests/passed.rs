//! What already lies behind the aircraft when the crew lets the plan go on, chooses the missed
//! approach point or turns the plan round.

use alloc::borrow::ToOwned;

use super::sequencing::on_final;
use super::steering::at_navigator;
use super::{eastbound, idents, insert, insert_airport};
use crate::demo::{FIELD, Flier};
use crate::navdata::FixRole;
use crate::suite::fms::{PlanCommand, PlanEdit};

fn flown(flier: &Flier) -> (usize, &str) {
    let fms = &flier.suite.fms;
    let leg = fms.leg.as_ref().unwrap();
    (fms.active_index().unwrap(), leg.to.ident())
}

#[test]
fn a_course_that_is_let_go_behind_several_points_leads_on_over_all_of_them() {
    let mut flier = eastbound();
    insert_airport(&mut flier);
    let hold = |course| at_navigator(PlanCommand::Obs(course));
    flier.ask(hold(Some(101.0))).unwrap();
    // BRAVO and CHARL lie behind.
    flier.at = FIELD.moved(270.0, 15.0);
    flier.fly(1.0);
    assert_eq!(flown(&flier), (1, "BRAVO"));
    flier.ask(hold(None)).unwrap();
    assert_eq!(flown(&flier), (3, "KTST"));
    flier.fly(1.0);
    assert_eq!(flown(&flier), (3, "KTST"));
    assert!(flier.suite.fms.guidance.unwrap().to);
    // Far beside them the same, though no leg was flown there.
    let mut flier = eastbound();
    insert_airport(&mut flier);
    flier.ask(hold(Some(41.0))).unwrap();
    flier.at = FIELD.moved(270.0, 15.0).moved(0.0, 9.0);
    flier.fly(1.0);
    flier.ask(hold(None)).unwrap();
    flier.fly(1.0);
    assert_eq!(flown(&flier), (3, "KTST"));
}

#[test]
fn a_missed_approach_point_that_is_chosen_from_beyond_it_waits_there() {
    let mut flier = Flier::at(90.0, 1.0, 90.0);
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: None,
        activate: false,
    };
    flier.ask(at_navigator(load)).unwrap();
    let mut legs = flier.suite.fms.plan.legs.iter();
    let point = legs.position(|leg| leg.role() == FixRole::MissedApproachPoint);
    let point = PlanCommand::ActivateLeg(point.unwrap());
    flier.ask(at_navigator(point)).unwrap();
    flier.fly(1.0);
    assert_eq!(flown(&flier).1, "RW09");
    assert_eq!(flier.suite.fms.phase_label(), "SUSP");
    // From there the missed approach is flown at once.
    let missed = at_navigator(PlanCommand::MissedApproach);
    flier.ask(missed).unwrap();
    assert!(flier.suite.fms.on_missed());
}

/// The point that is flown to stays the goal, and from there the plan goes back.
#[test]
fn a_plan_that_is_turned_round_goes_back_from_the_point_it_is_flown_to() {
    let turn = || at_navigator(PlanCommand::Edit(PlanEdit::Invert));
    let mut flier = eastbound();
    flier.ask(turn()).unwrap();
    assert_eq!(idents(&flier), ["CHARL", "BRAVO", "ALPHA"]);
    assert_eq!(flown(&flier), (1, "BRAVO"));
    let is_back = |f: &Flier| flown(f) == (2, "ALPHA");
    assert!(flier.fly_until(400.0, is_back), "{:?}", flown(&flier));
    // On the last leg of a round trip, whose end is its beginning too.
    let mut flier = eastbound();
    insert(&mut flier, "ALPHA", 270.0, 35.0);
    let last = PlanCommand::ActivateLeg(3);
    flier.ask(at_navigator(last)).unwrap();
    flier.fly(0.1);
    flier.ask(turn()).unwrap();
    assert_eq!(idents(&flier), ["ALPHA", "CHARL", "BRAVO", "ALPHA"]);
    assert_eq!(flown(&flier), (0, "ALPHA"));
}

/// On the final leg with the missed approach chosen, then without a position until the
/// aircraft is `along_nm` behind the runway and `beside_nm` north of it.
fn passed_unseen(along_nm: f64, beside_nm: f64, asked: &[PlanCommand]) -> Flier {
    let mut flier = on_final();
    let missed = at_navigator(PlanCommand::MissedApproach);
    flier.ask(missed).unwrap();
    for command in asked {
        flier.ask(at_navigator(command.clone())).unwrap();
    }
    flier.fly(1.0);
    assert_eq!(flown(&flier).1, "RW09");
    let lose = |flier: &mut Flier, is_lost| {
        for receiver in ["navigator-position", "gps"] {
            assert!(flier.failures.switch(receiver, is_lost));
        }
        flier.fly(0.2);
    };
    lose(&mut flier, true);
    flier.at = FIELD.moved(90.0, along_nm).moved(0.0, beside_nm);
    lose(&mut flier, false);
    flier.fly(1.0);
    flier
}

/// No step has seen the point crossed, and the crew has chosen what comes behind it.
#[test]
fn a_chosen_missed_approach_is_flown_when_its_point_was_passed_without_a_position() {
    for (along_nm, beside_nm) in [(1.5, 0.0), (4.0, 0.0), (1.5, 3.0), (4.0, -6.0)] {
        let flier = passed_unseen(along_nm, beside_nm, &[]);
        let fms = &flier.suite.fms;
        assert!(
            fms.on_missed(),
            "{along_nm} {beside_nm}: {:?}",
            flown(&flier)
        );
        assert!(!fms.goes_missed());
    }
}

/// The crew has the last word.
#[test]
fn a_plan_that_is_stopped_stays_at_a_point_that_was_passed_without_a_position() {
    let mut flier = passed_unseen(1.5, 3.0, &[PlanCommand::Suspend]);
    assert_eq!(flown(&flier).1, "RW09");
    assert!(!flier.suite.fms.on_missed());
    flier.ask(at_navigator(PlanCommand::Resume)).unwrap();
    flier.fly(1.0);
    assert!(flier.suite.fms.on_missed(), "{:?}", flown(&flier));
}

/// Beside the final course and before its point nothing has been passed yet.
#[test]
fn a_chosen_missed_approach_waits_for_its_point_beside_the_course() {
    let flier = passed_unseen(-1.0, 3.0, &[]);
    assert_eq!(flown(&flier).1, "RW09");
    assert!(flier.suite.fms.goes_missed());
}
