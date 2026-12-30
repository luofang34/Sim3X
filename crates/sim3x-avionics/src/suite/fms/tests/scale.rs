//! The full scale of the needle: what the external navigator sets, and what its crew may.

use super::steering::{at_navigator, plan};
use super::{insert, insert_airport};
use crate::command::Command;
use crate::demo::{FIELD, Flier, Procedure, World, point};
use crate::earth::{FEET_PER_METRE, FEET_PER_NM};
use crate::legs::{Code, Fix, Given, Leg};
use crate::navdata::{
    AltitudeLimit, ApproachGuidance, FixRole, NavDb, PathPoint, PointKind, ProcedureHead,
    ProcedureKind, ProcedureLeg,
};
use crate::suite::fms::{NavigatorCommand, PlanCommand, PlanSource, WidestScale};
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// The threshold of the runway, west of the airport's middle.
const THRESHOLD_NM: f64 = 0.5;

fn scale(flier: &Flier) -> f64 {
    flier.suite.fms.guidance.unwrap().full_scale_nm
}

fn named(flier: &Flier) -> &'static str {
    flier.suite.fms.unit_phase_name()
}

/// The full scale and the phase with the aircraft set down `nm` west of the airport.
fn west(flier: &mut Flier, nm: f64) -> (f64, &'static str) {
    flier.at = FIELD.moved(270.0, nm);
    flier.fly(0.1);
    (scale(flier), named(flier))
}

fn is_scaled(found: (f64, &str), wanted: (f64, &str)) {
    let near = (found.0 - wanted.0).abs() < 0.01;
    assert!(near && found.1 == wanted.1, "{found:?}, not {wanted:?}");
}

fn widest(flier: &mut Flier, scale: WidestScale) {
    let command = Command::Navigator(NavigatorCommand::Scale(scale));
    flier.ask(command).unwrap();
}

/// Full scale two degrees off the final course and 350 ft over the threshold, `out_nm`
/// before that.
fn angular(out_nm: f64) -> f64 {
    350.0 / FEET_PER_NM + out_nm * libm::tan(2.0_f64.to_radians())
}

/// The same with a path point: `half_ft` over the threshold, and growing from a thousand feet
/// behind the far end of a runway of a mile.
fn recorded(half_ft: f64, out_nm: f64) -> f64 {
    let opens_ft = FEET_PER_NM + 305.0 * FEET_PER_METRE;
    half_ft * (1.0 + out_nm * FEET_PER_NM / opens_ft) / FEET_PER_NM
}

/// Loads the procedure `key` of the airport and flies its leg with a `role`.
fn flying(flier: &mut Flier, key: &str, role: FixRole) {
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: key.to_owned(),
        transition: None,
        activate: false,
    };
    flier.ask(at_navigator(load)).unwrap();
    let mut legs = flier.suite.fms.plan.legs.iter();
    let index = legs.position(|leg| leg.role() == role).unwrap();
    let leg = PlanCommand::ActivateLeg(index);
    flier.ask(at_navigator(leg)).unwrap();
}

/// A world with one more procedure, which has the `legs` and serves runway 09.
fn with_procedure(kind: ProcedureKind, guidance: ApproachGuidance, legs: Vec<Coded>) -> World {
    let legs = legs.into_iter().map(|(code, place, role, given)| {
        let point = place.map(|(ident, deg, nm)| point(ident, PointKind::Fix, deg, nm));
        let fix = point.as_ref().map(|point| Fix {
            ident: point.ident,
            at: point.at,
        });
        let mut leg = Leg::coded(code, &Given { fix, ..given }).unwrap();
        leg.role = role;
        if role == FixRole::MissedApproachPoint && guidance.has_glidepath() {
            leg.altitude = Some(AltitudeLimit::At(100.0));
            leg.angle_deg = Some(-3.0);
        }
        ProcedureLeg { leg, point }
    });
    let head = ProcedureHead {
        key: "MORE".to_owned(),
        title: "MORE".to_owned(),
        kind,
        runway: Some("09".to_owned()),
        guidance,
        also: Vec::new(),
        transitions: Vec::new(),
    };
    World {
        procedures: [Procedure {
            airport: "KTST".to_owned(),
            head,
            ways: [(None::<String>, legs.collect())].into(),
        }]
        .into(),
        ..World::default()
    }
}

/// A leg: its code, the place of its fix, the role of that and the rest.
type Coded = (Code, Option<(&'static str, f64, f64)>, FixRole, Given);

fn along(course_deg: f64, altitude_ft: f64) -> Given {
    Given {
        course_deg: Some(course_deg),
        altitude_ft: Some(altitude_ft),
        ..Given::default()
    }
}

#[test]
fn it_narrows_evenly_toward_the_destination_and_widens_behind_the_departure() {
    let mut coming = Flier::at(270.0, 60.0, 90.0);
    let field = Box::new(point("KTST", PointKind::Airport, 0.0, 0.0));
    coming
        .ask(at_navigator(PlanCommand::DirectTo(field, None)))
        .unwrap();
    for (nm, wanted) in [
        (60.0, (2.0, "ENR")),
        (31.2, (2.0, "ENR")),
        (30.5, (1.5, "TERM")),
        (29.0, (1.0, "TERM")),
    ] {
        is_scaled(west(&mut coming, nm), wanted);
    }
    let mut leaving = Flier::at(270.0, 5.0, 270.0);
    insert_airport(&mut leaving);
    insert(&mut leaving, "FARWE", 270.0, 80.0);
    for (nm, wanted) in [
        (5.0, (1.0, "TERM")),
        (29.0, (1.0, "TERM")),
        (30.25, (1.25, "ENR")),
        (32.0, (2.0, "ENR")),
    ] {
        is_scaled(west(&mut leaving, nm), wanted);
    }
}

#[test]
fn an_airport_on_the_way_does_not_narrow_it() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    insert(&mut flier, "FARWE", 270.0, 80.0);
    insert_airport(&mut flier);
    insert(&mut flier, "FAREA", 90.0, 80.0);
    // The display's own receiver goes by every airport of the plan.
    for (source, wanted) in [
        (PlanSource::Navigator, (2.0, "ENR")),
        (PlanSource::Internal, (1.25, "TERM")),
    ] {
        flier.ask(plan(PlanCommand::Source(source))).unwrap();
        let destination = flier.suite.fms.plan.destination().is_some();
        assert!(destination, "it is the last airport of the plan");
        let far = Box::new(point("KFAR", PointKind::Airport, 90.0, 90.0));
        let beyond = crate::suite::fms::PlanEdit::Insert(usize::MAX, far);
        flier.ask(plan(PlanCommand::Edit(beyond))).unwrap();
        is_scaled(west(&mut flier, 20.0), wanted);
    }
}

/// Full scale as the path point of the approach has it (navigator's guide, "Flying the LPV
/// Approach").
#[test]
fn on_an_approach_with_a_path_point_it_is_as_wide_as_that_has_it() {
    let mut flier = Flier::at(270.0, 9.5, 90.0);
    let record = flier.world.path_point("KTST", "R09").unwrap();
    let narrow = PathPoint {
        half_width_ft: 200.0,
        ..record
    };
    let points = &mut flier.world.path_points;
    points.push(("R09".to_owned(), narrow));
    flying(&mut flier, "R09", FixRole::MissedApproachPoint);
    for out_nm in [5.0, 2.0, 0.1] {
        let (found, name) = west(&mut flier, out_nm + THRESHOLD_NM);
        assert_eq!(name, "LPV");
        let wanted = recorded(200.0, out_nm);
        assert!((found - wanted).abs() < 0.002, "{out_nm}: {found}");
    }
}

#[test]
fn on_an_approach_it_narrows_to_the_beam_of_the_final_course() {
    let mut flier = Flier::at(270.0, 9.5, 90.0);
    flying(&mut flier, "R09", FixRole::Final);
    let at_fix = recorded(350.0, 6.5 - THRESHOLD_NM);
    for (before_nm, wanted) in [
        (2.2, (1.0, "TERM")),
        (1.0, ((1.0 + at_fix) / 2.0, "LPV")),
        (0.02, (at_fix, "LPV")),
    ] {
        is_scaled(west(&mut flier, 6.5 + before_nm), wanted);
    }
    flying(&mut flier, "R09", FixRole::MissedApproachPoint);
    for out_nm in [5.0, 2.0, 0.1] {
        let wanted = (recorded(350.0, out_nm), "LPV");
        is_scaled(west(&mut flier, out_nm + THRESHOLD_NM), wanted);
    }
    // Over the runway it stays as it was at the threshold.
    is_scaled(west(&mut flier, 0.2), (recorded(350.0, 0.0), "LPV"));
}

#[test]
fn it_narrows_before_the_final_approach_fix_only_on_the_way_in() {
    let mut flier = Flier::at(270.0, 7.5, 0.0);
    flying(&mut flier, "R09", FixRole::Final);
    is_scaled(west(&mut flier, 7.5), (1.0, "TERM"));
    flier.heading_true = 90.0;
    assert!(west(&mut flier, 7.5).0 < 0.7);
    // Abeam the fix, where its bearing is far off the course, nothing changes.
    flier.at = FIELD.moved(270.0, 6.5).moved(0.0, 0.1);
    flier.fly(0.1);
    let at_fix = recorded(350.0, 6.5 - THRESHOLD_NM);
    is_scaled((scale(&flier), named(&flier)), (at_fix, "LPV"));
}

#[test]
fn without_an_approved_glidepath_it_is_no_wider_than_on_the_missed_approach() {
    use ApproachGuidance::{Lnav, LnavPlusV, LnavVnav, Lp, LpPlusV, Lpv};
    let far_out = angular(10.0);
    assert!(far_out > 0.4);
    for (guidance, wanted) in [
        (Lpv, far_out),
        (LnavVnav, far_out),
        (LpPlusV, 0.3),
        (Lp, 0.3),
        (LnavPlusV, 0.3),
        (Lnav, 0.3),
    ] {
        let legs = Vec::from([
            (
                Code::If,
                Some(("OUTER", 270.0, 12.5)),
                FixRole::Final,
                Given::default(),
            ),
            (
                Code::Tf,
                Some(("RW09", 270.0, THRESHOLD_NM)),
                FixRole::MissedApproachPoint,
                Given::default(),
            ),
        ]);
        let mut flier = Flier::at(270.0, 11.0, 90.0);
        flier.world = with_procedure(ProcedureKind::Approach, guidance, legs);
        flying(&mut flier, "MORE", FixRole::MissedApproachPoint);
        let found = west(&mut flier, 10.0 + THRESHOLD_NM).0;
        assert!((found - wanted).abs() < 0.01, "{guidance:?}: {found}");
    }
}

/// An approach that goes down to lateral guidance before its final fix is one without a path:
/// navigator's guide, "Flying the LPV Approach".
#[test]
fn a_path_that_has_been_lost_leaves_an_approach_without_one() {
    use ApproachGuidance::{Lnav, LnavPlusV, LnavVnav, Lp, LpPlusV, Lpv};
    for guidance in [Lpv, LnavVnav, LpPlusV, Lp, LnavPlusV, Lnav] {
        let legs = Vec::from([
            (
                Code::If,
                Some(("BEFOR", 270.0, 17.5)),
                FixRole::Enroute,
                Given::default(),
            ),
            (
                Code::Tf,
                Some(("OUTER", 270.0, 12.5)),
                FixRole::Final,
                Given::default(),
            ),
            (
                Code::Tf,
                Some(("RW09", 270.0, THRESHOLD_NM)),
                FixRole::MissedApproachPoint,
                Given::default(),
            ),
        ]);
        let mut flier = Flier::at(270.0, 13.0, 90.0);
        flier.world = with_procedure(ProcedureKind::Approach, guidance, legs);
        flying(&mut flier, "MORE", FixRole::Final);
        flier.fly(1.0);
        flier.navigator = |sensed| {
            if let Some(fix) = &mut sensed.navigator.fix {
                fix.augmented = false;
            }
        };
        flier.fly(1.0);
        // The needle of an approach that is lateral alone has its flag until that is read.
        let read = Command::Navigator(NavigatorCommand::ReadMessages);
        flier.ask(read).unwrap();
        let is_past = |f: &Flier| f.suite.fms.past_final_fix();
        assert!(flier.fly_until(120.0, is_past));
        let found = west(&mut flier, 10.0 + THRESHOLD_NM).0;
        assert!((found - 0.3).abs() < 0.001, "{guidance:?}: {found}");
    }
}

#[test]
fn a_missed_approach_is_narrow_as_long_as_it_follows_the_final_course() {
    let mut flier = Flier::at(270.0, 1.5, 90.0);
    flier.world = World::coded();
    flier.altitude_ft = 400.0;
    let load = |key: &str| PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: key.to_owned(),
        transition: None,
        activate: false,
    };
    flier.fly(0.2);
    flier.ask(at_navigator(load("R09Y"))).unwrap();
    let mut legs = flier.suite.fms.plan.legs.iter();
    let climb = legs.position(|leg| leg.role() == FixRole::Missed).unwrap();
    let on = |flier: &mut Flier, index: usize| {
        let leg = at_navigator(PlanCommand::ActivateLeg(index));
        flier.ask(leg).unwrap();
        flier.fly(0.1);
        (scale(flier), named(flier))
    };
    // Straight on to an altitude, then on a heading to the north, and to the hold.
    is_scaled(on(&mut flier, climb), (0.3, "MAPR"));
    assert_eq!(flier.suite.fms.phase_name(), "TERM", "on the display");
    is_scaled(on(&mut flier, climb + 1), (1.0, "TERM"));
    // Along the final course again, but behind a leg that was not.
    is_scaled(on(&mut flier, climb + 2), (1.0, "TERM"));
}

#[test]
fn a_departure_is_narrow_as_long_as_it_follows_the_runway() {
    let climbs = |deg| (Code::Ca, None, FixRole::Enroute, along(deg, 5_000.0));
    let to = |ident, deg, nm| {
        let place = Some((ident, deg, nm));
        (Code::Tf, place, FixRole::Enroute, Given::default())
    };
    for (legs, wanted) in [
        ([climbs(90.0), to("NEXTT", 90.0, 8.0)], ["DPRT", "DPRT"]),
        ([climbs(92.0), to("NEXTT", 0.0, 8.0)], ["DPRT", "TERM"]),
        ([climbs(94.0), to("NEXTT", 90.0, 8.0)], ["TERM", "TERM"]),
        (
            [to("FIRST", 90.0, 3.0), to("NEXTT", 90.0, 8.0)],
            ["DPRT", "TERM"],
        ),
    ] {
        let mut flier = Flier::at(90.0, 0.2, 90.0);
        flier.world = with_procedure(
            ProcedureKind::Departure,
            ApproachGuidance::Visual,
            legs.into(),
        );
        insert_airport(&mut flier);
        let load = PlanCommand::Load {
            airport: "KTST".to_owned(),
            key: "MORE".to_owned(),
            transition: None,
            activate: false,
        };
        flier.ask(at_navigator(load)).unwrap();
        let found = [1, 2].map(|index| {
            let leg = PlanCommand::ActivateLeg(index);
            flier.ask(at_navigator(leg)).unwrap();
            flier.fly(0.1);
            let wide = if named(&flier) == "DPRT" { 0.3 } else { 1.0 };
            assert!((scale(&flier) - wide).abs() < 1e-9);
            named(&flier)
        });
        assert_eq!(found, wanted);
    }
}

#[test]
fn the_crew_makes_it_narrower_and_never_wider() {
    let mut flier = Flier::at(270.0, 60.0, 90.0);
    let field = Box::new(point("KTST", PointKind::Airport, 0.0, 0.0));
    flier
        .ask(at_navigator(PlanCommand::DirectTo(field, None)))
        .unwrap();
    for (chosen, far, near) in [
        (WidestScale::Auto, 2.0, 1.0),
        (WidestScale::Enroute, 2.0, 1.0),
        (WidestScale::Terminal, 1.0, 1.0),
        (WidestScale::Approach, 0.3, 0.3),
    ] {
        widest(&mut flier, chosen);
        is_scaled(west(&mut flier, 60.0), (far, "ENR"));
        is_scaled(west(&mut flier, 20.0), (near, "TERM"));
    }
    // On the final course it narrows on.
    flying(&mut flier, "R09", FixRole::MissedApproachPoint);
    let found = west(&mut flier, 2.0 + THRESHOLD_NM);
    is_scaled(found, (recorded(350.0, 2.0), "LPV"));
    // It is kept without power, and the display's own receiver knows nothing of it.
    let kept = flier.suite.fms.memory(None);
    assert_eq!(kept.widest, Some(WidestScale::Approach));
    let fitted = flier.suite.aircraft.navigators;
    let again = crate::suite::fms::Fms::remembering(fitted, kept);
    assert_eq!(again.navigator.widest, WidestScale::Approach);
    flier
        .ask(plan(PlanCommand::Source(PlanSource::Internal)))
        .unwrap();
    is_scaled(west(&mut flier, 60.0), (5.0, "ENR"));
}

mod hold;
