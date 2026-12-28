//! Approaches in the plan.

use super::{eastbound, idents, insert_airport};
use crate::aircraft::{GlideControl, Navigators, OwnProcedures};
use crate::command::Command;
use crate::demo::{FIELD, Flier};
use crate::navdata::{FixRole, ProcedureKind};
use crate::refusal::{PlanRefusal, Refusal};
use crate::suite::fms::{
    LegKind, NavigatorCommand, PlanCommand, PlanEdit, PlanLeg, PlanSource, StoredCommand,
};
use alloc::borrow::ToOwned;

fn load(key: &str, transition: Option<&str>, activate: bool) -> Command {
    Command::Plan(PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: key.to_owned(),
        transition: transition.map(str::to_owned),
        activate,
    })
}

fn edit(edit: PlanEdit) -> Command {
    Command::Plan(PlanCommand::Edit(edit))
}

/// The eastbound plan with the airport at its end.
fn arriving() -> Flier {
    let mut flier = eastbound();
    insert_airport(&mut flier);
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL", "KTST"]);
    flier
}

#[test]
fn an_approach_is_loaded_replaced_and_removed() {
    let mut flier = eastbound();
    flier.send(load("I09", Some("ALPHA"), false));
    assert_eq!(flier.suite.fms.plan.legs.len(), 8);
    assert!(flier.suite.fms.final_path.is_some());
    flier.send(load("R09", None, false));
    assert_eq!(flier.suite.fms.plan.legs.len(), 7);
    let title = flier.suite.fms.approach().map(|loaded| loaded.key.clone());
    assert_eq!(title.as_deref(), Some("R09"));
    flier.send(Command::Plan(PlanCommand::VectorsToFinal));
    let to = flier.suite.fms.leg.clone().unwrap().to;
    assert_eq!(to.role(), FixRole::Final);
    let remove = PlanCommand::Edit(PlanEdit::RemoveProcedure(ProcedureKind::Approach));
    flier.send(Command::Plan(remove));
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL"]);
}

#[test]
fn an_approach_takes_the_place_of_the_destination() {
    let mut flier = arriving();
    // A plan is called after its ends, whatever they are.
    let mut away = flier.suite.fms.plan.clone();
    away.legs.reverse();
    assert_eq!(away.title(), "KTST-ALPHA");
    flier.send(load("R09", None, false));
    let flown = ["ALPHA", "BRAVO", "CHARL", "INTER", "FINAL", "RW09", "MISSD"];
    assert_eq!(idents(&flier), flown);
    let plan = &flier.suite.fms.plan;
    assert_eq!(plan.destination().unwrap().ident, "KTST");
    assert_eq!(plan.title(), "ALPHA-KTST");
    let landing = flier.suite.fms.landing().unwrap();
    assert_eq!(flier.suite.fms.ahead()[landing].ident(), "RW09");
    // Another approach takes the first one's place, and the airport comes back once.
    flier.send(load("I09", None, false));
    assert_eq!(idents(&flier), flown);
    let remove = PlanEdit::RemoveProcedure(ProcedureKind::Approach);
    flier.send(edit(remove));
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL", "KTST"]);
}

/// Navigator's guide, "Points to Remember for All Procedures".
#[test]
fn vectors_that_begin_beyond_the_final_fix_wait_until_that_is_ahead() {
    let mut flier = Flier::at(270.0, 4.0, 90.0);
    flier.send(load("R09", None, true));
    flier.fly(30.0);
    let label = |flier: &Flier| flier.suite.fms.phase_label();
    assert!(flier.suite.fms.on_vectors());
    assert_eq!(label(&flier), "SUSP");
    // Before the fix, but far beside the course.
    flier.at = FIELD.moved(270.0, 9.0).moved(0.0, 4.0);
    flier.fly(1.0);
    assert_eq!(label(&flier), "SUSP");
    flier.at = FIELD.moved(270.0, 9.0).moved(0.0, 0.3);
    flier.fly(1.0);
    assert_ne!(label(&flier), "SUSP");
    flier.at = FIELD.moved(270.0, 9.0);
    let is_over = |f: &Flier| !f.suite.fms.on_vectors();
    assert!(flier.fly_until(200.0, is_over));
    assert_eq!(flier.suite.fms.leg.as_ref().unwrap().to.ident(), "RW09");
    // Another leg ends the wait, and so does the crew.
    for on in [PlanCommand::Resume, PlanCommand::ActivateApproach] {
        let mut flier = Flier::at(270.0, 4.0, 90.0);
        flier.send(load("R09", None, true));
        assert_eq!(label(&flier), "SUSP");
        flier.ask(Command::Plan(on)).unwrap();
        assert_ne!(label(&flier), "SUSP");
    }
}

#[test]
fn loading_leaves_the_leg_and_activating_flies_to_the_first_fix() {
    let mut flier = arriving();
    flier.send(load("R09", Some("ALPHA"), false));
    assert_eq!(flier.suite.fms.active_index(), Some(1));
    assert!(!flier.suite.fms.approach_active());
    flier.send(load("R09", Some("ALPHA"), true));
    let leg = flier.suite.fms.leg.clone().unwrap();
    assert_eq!(leg.kind, LegKind::DirectToPlan(3));
    assert_eq!(leg.to.role(), FixRole::Initial);
    assert!(flier.suite.fms.approach_active());
}

#[test]
fn an_approach_without_a_transition_is_flown_from_vectors() {
    let mut flier = arriving();
    flier.send(load("R09", None, true));
    let fms = &flier.suite.fms;
    assert!(fms.on_vectors());
    let leg = fms.leg.clone().unwrap();
    assert_eq!(leg.to.ident(), "FINAL");
    // The final course reaches back beyond the fix, and the needle shows it.
    assert!((fms.guidance.unwrap().shown_deg - 90.0).abs() < 0.5);
    // Five miles to the right of it the course is far to the left, and in the middle on it.
    for (south_nm, wanted) in [(5.0, -1.0), (0.0, 0.0)] {
        flier.at = FIELD.moved(270.0, 25.0).moved(180.0, south_nm);
        flier.fly(0.1);
        let shown = flier.suite.nav.cdi.right.unwrap().clamp(-1.0, 1.0);
        assert!((shown - wanted).abs() < 0.05, "{south_nm}: {shown}");
    }
    flier.send(Command::Plan(PlanCommand::ActivateApproach));
    let fms = &flier.suite.fms;
    assert!(!fms.on_vectors() && fms.approach_active());
    assert_eq!(fms.leg.clone().unwrap().to.ident(), "INTER");
}

#[test]
fn loading_an_approach_ends_a_direct_to() {
    let mut flier = Flier::at(270.0, 34.0, 90.0);
    let field = crate::demo::point("KTST", crate::navdata::PointKind::Airport, 0.0, 0.0);
    let direct = PlanCommand::DirectTo(alloc::boxed::Box::new(field), None);
    flier.send(Command::Plan(direct));
    flier.send(load("R09", None, false));
    let leg = flier.suite.fms.leg.clone().unwrap();
    assert_eq!(leg.kind, LegKind::DirectToPlan(0));
    assert_eq!(leg.to.ident(), "INTER");
}

#[test]
fn an_approach_stays_whole() {
    let mut flier = arriving();
    flier.send(load("R09", None, false));
    let whole = idents(&flier);
    let part = Err(Refusal::Plan(PlanRefusal::PartOfApproach));
    assert_eq!(flier.ask(edit(PlanEdit::Remove(4))), part);
    assert_eq!(flier.ask(edit(PlanEdit::Remove(5))), part);
    assert_eq!(flier.ask(edit(PlanEdit::Move(0, 4))), part);
    let turned = flier.ask(edit(PlanEdit::Invert));
    assert_eq!(turned, Err(Refusal::Plan(PlanRefusal::HasApproach)));
    assert_eq!(idents(&flier), whole);
}

/// A display without an external navigator, on its way to the airport.
fn alone() -> Flier {
    let mut flier = Flier::at(270.0, 34.0, 90.0);
    let mut aircraft = crate::aircraft::c172s("N12345");
    aircraft.navigators = Navigators {
        external: false,
        own_procedures: OwnProcedures::FinalCourse,
        emergency_glide: GlideControl::None,
    };
    flier.suite = crate::suite::Suite::new(aircraft);
    flier.fly(1.0);
    insert_airport(&mut flier);
    flier
}

#[test]
fn a_display_that_stands_alone_flies_the_final_course() {
    let mut flier = alone();
    flier.send(load("R09", Some("ALPHA"), true));
    flier.fly(1.0);
    assert_eq!(idents(&flier), ["FINAL", "RW09"]);
    let fms = &flier.suite.fms;
    assert_eq!(fms.leg.clone().unwrap().kind, LegKind::DirectToPlan(0));
    // Its receiver gives no glidepath, and there is no missed approach to fly.
    assert_eq!((fms.glidepath, fms.approach_guidance()), (None, None));
    let missed = Command::Plan(PlanCommand::MissedApproach);
    assert_eq!(flier.ask(missed), Err(Refusal::NoMissedApproach));
    flier.send(Command::Plan(PlanCommand::VectorsToFinal));
    assert!(flier.suite.fms.on_vectors());
    // There is no navigator to be asked for anything.
    let asked = NavigatorCommand::Plan(PlanCommand::Clear);
    let refused = Err(Refusal::Plan(PlanRefusal::NavigatorOff));
    assert_eq!(flier.ask(Command::Navigator(asked)), refused);
}

#[test]
fn plans_in_memory_have_the_final_course_too_and_keep_it() {
    let mut flier = alone();
    flier.send(load("I09", None, false));
    flier.send(Command::Plan(PlanCommand::Stored(StoredCommand::Save(
        None,
    ))));
    let again = StoredCommand::Load {
        index: 0,
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: Some("ALPHA".to_owned()),
    };
    flier.send(Command::Plan(PlanCommand::Stored(again)));
    let aircraft = flier.suite.aircraft.clone();
    let mut suite = crate::suite::Suite::remembering(aircraft, flier.suite.memory());
    suite.look_up_plans(&flier.world);
    let fms = &suite.fms;
    for plan in [&fms.plan, &fms.stored[0]] {
        let idents: alloc::vec::Vec<_> = plan.legs.iter().map(PlanLeg::ident).collect();
        assert_eq!(idents, ["FINAL", "RW09"]);
    }
}

#[test]
fn the_internal_receiver_flies_no_approach() {
    let mut flier = Flier::at(270.0, 10.0, 90.0);
    insert_airport(&mut flier);
    flier.send(load("R09", None, true));
    flier.fly(1.0);
    assert!(flier.suite.fms.glidepath.is_some());
    let source = |source| Command::Plan(PlanCommand::Source(source));
    flier.send(source(PlanSource::Internal));
    flier.fly(1.0);
    let fms = &flier.suite.fms;
    assert_eq!((fms.glidepath, fms.approach_guidance()), (None, None));
    assert!(fms.guidance.is_some(), "the points can still be flown over");
    let refused = Err(Refusal::Plan(PlanRefusal::NavigatorOnly));
    assert_eq!(flier.ask(load("I09", None, false)), refused);
    let vectors = Command::Plan(PlanCommand::VectorsToFinal);
    assert_eq!(flier.ask(vectors.clone()), refused);
    flier.send(source(PlanSource::Navigator));
    assert_eq!(flier.ask(vectors), Ok(()));
}
