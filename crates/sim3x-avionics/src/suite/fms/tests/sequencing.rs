//! The plan going on by itself, held and waiting: every state against every event, and the
//! same in flight.

use super::eastbound;
use super::steering::{at_navigator, plan};
use crate::aircraft::OwnProcedures;
use crate::demo::{Flier, point};
use crate::navdata::{FixRole, PointKind};
use crate::refusal::Refusal;
use crate::suite::fms::Sequence::{Beyond, Held, Running, Stopped, Suspended};
use crate::suite::fms::sequence::SequenceEvent::{
    BegunBeyond, CameBefore, Hold, NewLeg, ReachedMissedApproach, Release, Resume, Suspend,
};
use crate::suite::fms::{FlightPhase, PlanCommand, PlanEdit, PlanSource, Transition};
use alloc::borrow::ToOwned;
use alloc::boxed::Box;

/// On the final leg of the approach, a mile and a half before the runway.
pub(super) fn on_final() -> Flier {
    let mut flier = Flier::at(270.0, 2.0, 90.0);
    flier.altitude_ft = 1_300.0;
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: None,
        activate: false,
    };
    flier.ask(at_navigator(load)).unwrap();
    let missed = role_at(&flier, FixRole::MissedApproachPoint);
    let leg = PlanCommand::ActivateLeg(missed);
    flier.ask(at_navigator(leg)).unwrap();
    flier.fly(0.2);
    flier
}

fn role_at(flier: &Flier, role: FixRole) -> usize {
    let mut points = flier.suite.fms.plan.legs.iter();
    points.position(|p| p.role() == role).unwrap()
}

#[test]
fn every_event_in_every_state() {
    let table = [
        (Running, Hold(90.0), Held(90.0)),
        (Running, Release, Running),
        (Running, ReachedMissedApproach, Suspended),
        (Running, NewLeg, Running),
        (Running, Suspend, Stopped),
        (Running, Resume, Running),
        (Held(90.0), Hold(95.0), Held(95.0)),
        (Held(90.0), Release, Running),
        (Held(90.0), ReachedMissedApproach, Held(90.0)),
        (Held(90.0), NewLeg, Running),
        (Held(90.0), Suspend, Held(90.0)),
        (Held(90.0), Resume, Held(90.0)),
        (Stopped, Hold(90.0), Held(90.0)),
        (Stopped, Release, Stopped),
        (Stopped, ReachedMissedApproach, Suspended),
        (Stopped, NewLeg, Running),
        (Stopped, Suspend, Stopped),
        (Stopped, Resume, Running),
        (Suspended, Hold(90.0), Held(90.0)),
        (Suspended, Release, Suspended),
        (Suspended, ReachedMissedApproach, Suspended),
        (Suspended, NewLeg, Running),
        (Suspended, Suspend, Suspended),
        (Suspended, Resume, Suspended),
        (Beyond, Hold(90.0), Held(90.0)),
        (Beyond, Release, Beyond),
        (Beyond, ReachedMissedApproach, Beyond),
        (Beyond, NewLeg, Running),
        (Beyond, Suspend, Stopped),
        (Beyond, Resume, Running),
        (Running, BegunBeyond, Beyond),
        (Held(90.0), BegunBeyond, Held(90.0)),
        (Stopped, BegunBeyond, Stopped),
        (Suspended, BegunBeyond, Suspended),
        (Beyond, BegunBeyond, Beyond),
        (Running, CameBefore, Running),
        (Held(90.0), CameBefore, Held(90.0)),
        (Stopped, CameBefore, Stopped),
        (Suspended, CameBefore, Suspended),
        (Beyond, CameBefore, Running),
    ];
    for (before, event, after) in table {
        assert_eq!(before.after(event), after, "{before:?} {event:?}");
    }
}

#[test]
fn a_plan_waits_at_the_missed_approach_point_until_the_crew_flies_on() {
    let mut flier = on_final();
    let missed = role_at(&flier, FixRole::MissedApproachPoint);
    assert_eq!(flier.suite.fms.sequence, Running);
    assert!(flier.fly_until(120.0, |f| f.suite.fms.is_suspended()));
    flier.fly(20.0);
    assert_eq!(flier.suite.fms.active_index(), Some(missed));
    assert_eq!(flier.suite.fms.phase_label(), "SUSP");
    flier.ask(at_navigator(PlanCommand::Resume)).unwrap();
    flier.fly(1.0);
    let fms = &flier.suite.fms;
    assert_eq!(
        (fms.sequence, fms.active_index()),
        (Running, Some(missed + 1))
    );
    let leg = fms.leg.as_ref().unwrap();
    assert_eq!(leg.to.role(), FixRole::Missed);
}

#[test]
fn a_course_held_past_the_missed_approach_point_leads_on_when_it_is_let_go() {
    let mut flier = on_final();
    let missed = role_at(&flier, FixRole::MissedApproachPoint);
    assert!(flier.fly_until(120.0, |f| f.suite.fms.is_suspended()));
    let hold = |course| at_navigator(PlanCommand::Obs(course));
    flier.ask(hold(Some(101.0))).unwrap();
    flier.fly(5.0);
    let fms = &flier.suite.fms;
    assert_eq!(
        (fms.sequence, fms.active_index()),
        (Held(101.0), Some(missed))
    );
    assert!(!fms.guidance.unwrap().to);
    flier.ask(hold(None)).unwrap();
    flier.fly(1.0);
    let fms = &flier.suite.fms;
    assert_eq!(
        (fms.sequence, fms.active_index()),
        (Running, Some(missed + 1))
    );
}

#[test]
fn without_a_missed_approach_there_is_nothing_to_fly_on_to() {
    let mut flier = on_final();
    assert!(flier.fly_until(120.0, |f| f.suite.fms.is_suspended()));
    let last = role_at(&flier, FixRole::Missed);
    flier.suite.fms.navigator.flown.plan.legs.truncate(last);
    let on = at_navigator(PlanCommand::Resume);
    assert_eq!(flier.ask(on), Err(Refusal::NoMissedApproach));
    // The way out is any other leg.
    flier
        .ask(at_navigator(PlanCommand::ActivateLeg(0)))
        .unwrap();
    assert_eq!(flier.suite.fms.sequence, Running);
}

#[test]
fn a_leg_gives_way_at_the_distance_the_pilot_set() {
    let left_at = |transition| {
        let mut flier = eastbound();
        flier
            .ask(plan(PlanCommand::Source(PlanSource::Internal)))
            .unwrap();
        // A turn of ninety degrees at BRAVO, which begins well ahead of it.
        let south = point("SOUTH", PointKind::Fix, 230.0, 32.0);
        let insert = PlanEdit::Insert(2, Box::new(south));
        flier.ask(plan(PlanCommand::Edit(insert))).unwrap();
        flier
            .ask(plan(PlanCommand::SetTransition(transition)))
            .unwrap();
        let bravo = flier.suite.fms.plan.legs[1].place().unwrap();
        assert!(flier.fly_until(400.0, |f| f.suite.fms.active_index() == Some(2)));
        flier.at.distance_nm(bravo)
    };
    for nm in [0.5, 1.5] {
        let left = left_at(Transition::Distance(nm));
        assert!((left - nm).abs() < 0.05, "{nm}: {left}");
    }
    let turning = left_at(Transition::Auto);
    assert!((0.1..1.5).contains(&turning), "{turning}");
}

#[test]
fn the_displays_own_scale_follows_the_phase_of_the_flight() {
    let mut aircraft = crate::aircraft::c172s("N12345");
    aircraft.navigators.own_procedures = OwnProcedures::All;
    let mut flier = Flier::at(270.0, 60.0, 90.0);
    flier.suite = crate::suite::Suite::new(aircraft);
    flier
        .ask(plan(PlanCommand::Source(PlanSource::Internal)))
        .unwrap();
    flier.fly(0.2);
    let airport = point("KTST", PointKind::Airport, 0.0, 0.0);
    let direct = PlanCommand::DirectTo(Box::new(airport), None);
    flier.ask(plan(direct)).unwrap();
    flier.fly(0.2);
    let scale = |flier: &Flier| {
        let guidance = flier.suite.fms.guidance.unwrap();
        (guidance.phase, guidance.full_scale_nm)
    };
    assert_eq!(scale(&flier), (FlightPhase::Enroute, 5.0));
    for (nm, wanted) in [
        (30.5, (FlightPhase::Enroute, 5.0)),
        (29.5, (FlightPhase::Terminal, 1.25)),
    ] {
        flier.at = crate::demo::FIELD.moved(270.0, nm);
        flier.fly(0.2);
        assert_eq!(scale(&flier), wanted, "{nm}");
    }
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: None,
        activate: false,
    };
    flier.ask(plan(load)).unwrap();
    // On the way to the final approach fix the needle narrows two miles before it.
    let fix = role_at(&flier, FixRole::Final);
    let to = flier.suite.fms.plan.legs[fix].place().unwrap();
    flier.ask(plan(PlanCommand::ActivateLeg(fix))).unwrap();
    for (nm, wanted) in [
        (2.2, (FlightPhase::Terminal, 1.25)),
        (1.8, (FlightPhase::Approach, 0.25)),
    ] {
        flier.at = to.moved(270.0, nm);
        flier.fly(0.1);
        assert_eq!(scale(&flier), wanted, "{nm}");
    }
    flier.ask(plan(PlanCommand::ActivateLeg(fix + 1))).unwrap();
    flier.fly(0.1);
    assert_eq!(scale(&flier), (FlightPhase::Approach, 0.25));
}
