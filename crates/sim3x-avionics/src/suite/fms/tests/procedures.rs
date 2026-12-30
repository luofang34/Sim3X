//! Approaches in the plan.

use super::{eastbound, idents, insert_airport};
use crate::aircraft::{GlideControl, Navigators, OwnProcedures};
use crate::command::Command;
use crate::demo::{FIELD, Flier, Procedure, World, point};
use crate::legs::{Code, Fix, Given, Leg, Path, Segment};
use crate::navdata::{
    ApproachGuidance, FixRole, PointKind, ProcedureHead, ProcedureKind, ProcedureLeg,
};
use crate::refusal::{PlanRefusal, Refusal};
use crate::suite::fms::{
    LegKind, NavigatorCommand, PlanCommand, PlanEdit, PlanLeg, PlanSource, StoredCommand,
};
use alloc::borrow::ToOwned;
use alloc::vec;
use alloc::vec::Vec;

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

/// Navigator's guide, table "Loading and Activating an Approach".
#[test]
fn an_approach_follows_the_destination_of_the_navigators_plan() {
    let mut flier = arriving();
    // A plan is called after its ends, whatever they are.
    let mut away = flier.suite.fms.plan.clone();
    away.legs.reverse();
    assert_eq!(away.title(), "KTST-ALPHA");
    flier.send(load("R09", None, false));
    let flown = [
        "ALPHA", "BRAVO", "CHARL", "KTST", "INTER", "FINAL", "RW09", "MISSD",
    ];
    assert_eq!(idents(&flier), flown);
    let plan = &flier.suite.fms.plan;
    assert_eq!(plan.destination().unwrap().ident, "KTST");
    assert_eq!(plan.title(), "ALPHA-KTST");
    let landing = flier.suite.fms.landing().unwrap();
    assert_eq!(flier.suite.fms.ahead()[landing].ident(), "RW09");
    // Another approach takes the first one's place, and the airport is there once.
    flier.send(load("I09", None, false));
    assert_eq!(idents(&flier), flown);
    let remove = PlanEdit::RemoveProcedure(ProcedureKind::Approach);
    flier.send(edit(remove));
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL", "KTST"]);
}

/// The arrival `IN1`, which ends with `more` behind its two fixes.
fn arrival(more: Option<ProcedureLeg>) -> Procedure {
    let place = |ident, nm| point(ident, PointKind::Fix, 300.0, nm);
    let legs = [place("INA", 18.0), place("INB", 12.0)];
    let legs = legs.map(|at| ProcedureLeg::to(at, FixRole::Enroute));
    Procedure {
        airport: "KTST".to_owned(),
        head: ProcedureHead {
            key: "IN1".to_owned(),
            title: "IN1".to_owned(),
            kind: ProcedureKind::Arrival,
            runway: None,
            guidance: ApproachGuidance::Visual,
            also: Vec::new(),
            transitions: Vec::new(),
        },
        ways: vec![(None, legs.into_iter().chain(more).collect())],
    }
}

/// An arrival leads to its approach, and nobody flies over the airport between the two.
#[test]
fn between_an_arrival_and_its_approach_the_destination_gives_way() {
    let whole = [
        "ALPHA", "BRAVO", "CHARL", "INA", "INB", "INTER", "FINAL", "RW09", "MISSD",
    ];
    for order in [["IN1", "R09"], ["R09", "IN1"]] {
        let mut flier = arriving();
        flier.world.procedures.push(arrival(None));
        for key in order {
            flier.ask(load(key, None, false)).unwrap();
        }
        assert_eq!(idents(&flier), whole, "{order:?}");
        assert_eq!(flier.suite.fms.plan.title(), "ALPHA-KTST");
        let kinds = [
            ProcedureKind::Departure,
            ProcedureKind::Arrival,
            ProcedureKind::Approach,
        ];
        let begins = kinds.map(|kind| flier.suite.fms.plan.begin_of(kind));
        assert_eq!(begins, [None, Some(3), Some(5)], "{order:?}");
        flier
            .ask(edit(PlanEdit::RemoveProcedure(ProcedureKind::Approach)))
            .unwrap();
        let left = ["ALPHA", "BRAVO", "CHARL", "INA", "INB", "KTST"];
        assert_eq!(idents(&flier), left, "{order:?}");
    }
}

/// An arrival can end with a heading, and its record can name the airport. Nothing ends there: in a
/// plan without a destination the approach stands behind the heading, not in its place.
#[test]
fn the_last_heading_of_an_arrival_stays_before_the_approach() {
    let airport = point("KTST", PointKind::Airport, 0.0, 0.0);
    let fix = Fix {
        ident: airport.ident,
        at: airport.at,
    };
    let given = Given {
        fix: Some(fix),
        course_deg: Some(120.0),
        ..Given::default()
    };
    let heading = ProcedureLeg {
        leg: Leg::coded(Code::Vm, &given).unwrap(),
        point: Some(airport),
    };
    let mut flier = eastbound();
    flier.world.procedures.push(arrival(Some(heading)));
    for key in ["IN1", "R09"] {
        flier.ask(load(key, None, false)).unwrap();
    }
    let legs = flier.suite.fms.plan.legs.iter();
    let flown = legs.map(|leg| match leg.leg().path() {
        Path::Heading { .. } => "a heading",
        _ => leg.ident(),
    });
    let whole = [
        "ALPHA",
        "BRAVO",
        "CHARL",
        "INA",
        "INB",
        "a heading",
        "INTER",
        "FINAL",
        "RW09",
        "MISSD",
    ];
    assert_eq!(flown.collect::<Vec<_>>(), whole);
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
    assert_eq!(leg.kind, LegKind::DirectToPlan(4));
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

/// Navigator's guide, "Flying the Missed Approach": the keys of the page with the procedures. What
/// is flown already is not offered again.
#[test]
fn an_approach_tells_which_of_its_parts_can_be_activated() {
    let offers = |flier: &Flier| {
        let fms = &flier.suite.fms;
        [
            fms.offers_approach(),
            fms.offers_vectors(),
            fms.offers_missed(),
        ]
    };
    let plan = Command::Plan;
    let mut flier = arriving();
    assert_eq!(offers(&flier), [false; 3]);
    flier.send(load("R09", Some("ALPHA"), false));
    assert_eq!(offers(&flier), [true, true, false], "it is not flown yet");
    flier.send(plan(PlanCommand::ActivateApproach));
    assert_eq!(offers(&flier), [false, true, true]);
    flier.send(plan(PlanCommand::VectorsToFinal));
    assert_eq!(offers(&flier), [true, false, true]);
    // Chosen before its point the missed approach is flown from there by itself.
    flier.send(plan(PlanCommand::MissedApproach));
    assert_eq!(offers(&flier), [true, false, false]);
    assert_eq!(
        flier.ask(plan(PlanCommand::MissedApproach)),
        Err(Refusal::NoMissedApproach)
    );
    let missed = flier.suite.fms.plan.legs.len() - 1;
    flier.send(plan(PlanCommand::ActivateLeg(missed)));
    assert!(flier.suite.fms.on_missed());
    assert_eq!(offers(&flier), [true, true, false], "it can be flown again");
}

#[test]
fn an_approach_stays_whole() {
    let mut flier = arriving();
    flier.send(load("R09", None, false));
    let whole = idents(&flier);
    let part = Err(Refusal::Plan(PlanRefusal::PartOfApproach));
    assert_eq!(flier.ask(edit(PlanEdit::Remove(5))), part);
    assert_eq!(flier.ask(edit(PlanEdit::Remove(6))), part);
    assert_eq!(flier.ask(edit(PlanEdit::Move(0, 5))), part);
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

/// Nobody flies it, and the plan stays as it is.
#[test]
fn a_procedure_is_put_together_without_a_plan() {
    let flier = arriving();
    let fms = &flier.suite.fms;
    let along = |key| fms.along_procedure(("KTST", key), Some("ALPHA"), &flier.world);
    let way = along("R09").unwrap();
    let points = way.plan.legs.iter().map(|leg| leg.ident().to_owned());
    let points: Vec<_> = points.collect();
    assert_eq!(points, ["ALPHA", "INTER", "FINAL", "RW09", "MISSD"]);
    assert_eq!(way.active_index(), None);
    assert_eq!(along("NONE").unwrap_err(), Refusal::NoSuchProcedure);
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL", "KTST"]);

    // Round the field, as it would be flown.
    let coded = World::coded();
    let way = fms.along_procedure(("KTST", "R09Y"), Some("NORTH"), &coded);
    let lines = flier.suite.lines_along(&way.unwrap());
    let pieces = lines.iter().flat_map(|line| &line.strokes);
    let mut pieces = pieces.flat_map(|stroke| &stroke.pieces);
    let is_arc = |piece: &Segment| match piece {
        Segment::Arc { radius_nm, .. } => (radius_nm - 12.0).abs() < 0.1,
        Segment::Line { .. } => false,
    };
    assert!(pieces.any(is_arc), "{lines:?}");
}
