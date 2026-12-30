//! Plans that wait for the crew or for an altitude: in holds, on climbs and on headings, and
//! what becomes of all that in the display's own plan.

use super::legs::published;
use super::steering::{at_navigator, plan, silent};
use crate::aircraft::GlideControl;
use crate::command::Command;
use crate::demo::{Flier, World, point};
use crate::earth::{LatLon, wrap_180};
use crate::legs::{Code, Given, Length, Side};
use crate::navdata::PointKind;
use crate::refusal::Refusal;
use crate::suite::afcs::AfcsKey;
use crate::suite::emergency_glide::GlideCommand;
use crate::suite::fms::{PlanCommand, PlanLeg, PlanSource};
use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// A place about the field.
fn at(course_deg: f64, nm: f64) -> LatLon {
    point("", PointKind::Fix, course_deg, nm).at
}

/// Flown by the autopilot along `legs` of the external navigator, the first of them from
/// where the aircraft is: eight miles west of the field and toward it.
fn along(legs: Vec<PlanLeg>) -> Flier {
    let mut flier = Flier::at(270.0, 8.0, 90.0);
    flier.suite.fms.navigator.flown.plan.legs = legs;
    flier
        .ask(at_navigator(PlanCommand::ActivateLeg(0)))
        .unwrap();
    flier.fly(0.1);
    flier.send(Command::Afcs(AfcsKey::Autopilot));
    flier.send(Command::Afcs(AfcsKey::Navigation));
    flier
}

fn fix(ident: &str, place: LatLon) -> PlanLeg {
    published(Code::Tf, ident, place, Given::default())
}

fn hold(code: Code) -> PlanLeg {
    let given = Given {
        course_deg: Some(90.0),
        turn: Some(Side::Right),
        length: Some(Length::Distance(2.0)),
        altitude_ft: Some(5_000.0),
        ..Given::default()
    };
    published(code, "HOLD", at(270.0, 6.0), given)
}

fn toward(code: Code, deg: f64, altitude_ft: f64) -> PlanLeg {
    let given = Given {
        course_deg: Some(deg),
        altitude_ft: Some(altitude_ft),
        ..Given::default()
    };
    published(code, "", at(270.0, 6.0), given)
}

/// To a hold published as `code` and on from there to the field.
fn before_hold(code: Code) -> Flier {
    along(
        [
            fix("HOLD", at(270.0, 6.0)),
            hold(code),
            fix("FIELD", at(0.0, 0.0)),
        ]
        .into(),
    )
}

fn is_holding(flier: &Flier) -> bool {
    flier.suite.fms.navigator.flown.is_holding()
}

fn index(flier: &Flier) -> usize {
    flier.suite.fms.active_index().unwrap()
}

fn crew(flier: &mut Flier, command: PlanCommand) {
    flier.ask(at_navigator(command)).unwrap();
}

/// Four turns of a minute and four straight parts of two miles are flown in this time.
const TWICE_ROUND_S: f64 = 550.0;

#[test]
fn a_hold_ends_as_it_is_published_and_tells_so() {
    // Once round, until the crew ends it, and until an altitude is reached.
    for (code, waits) in [(Code::Hf, false), (Code::Hm, true), (Code::Ha, true)] {
        let mut flier = before_hold(code);
        assert!(!flier.suite.fms.is_suspended(), "{code:?}");
        assert!(flier.fly_until(120.0, is_holding));
        assert_eq!(flier.suite.fms.is_suspended(), waits, "{code:?}");
        // Behind the first fix of an approach the navigator is in its terminal phase.
        let label = if waits { "SUSP" } else { "TERM" };
        assert_eq!(flier.suite.fms.phase_label(), label);
        flier.fly(TWICE_ROUND_S);
        assert_eq!(index(&flier), if waits { 1 } else { 2 }, "{code:?}");
    }
}

/// No distance is left to the fix there, but the way round is.
#[test]
fn a_hold_begun_right_over_its_fix_is_flown() {
    for code in [Code::Hf, Code::Hm, Code::Ha] {
        let mut flier = before_hold(code);
        flier.at = at(270.0, 6.0);
        flier.fly(0.1);
        assert_eq!((index(&flier), is_holding(&flier)), (1, true), "{code:?}");
        flier.fly(60.0);
        assert_eq!(index(&flier), 1, "{code:?}");
    }
}

/// A glide puts the plan aside. Given back in the middle of a hold, the hold is flown again
/// from where the aircraft is by then.
#[test]
fn a_hold_is_entered_afresh_when_a_glide_is_cancelled() {
    let mut flier = before_hold(Code::Hm);
    flier.suite.aircraft.navigators.emergency_glide = GlideControl::Switch;
    // High enough for the glide to have an airport to go to.
    flier.altitude_ft += 5_000.0;
    assert!(flier.fly_until(120.0, is_holding));
    flier.fly(75.0);
    let plan = flier.suite.fms.plan.clone();
    let glide = |flier: &mut Flier, command| flier.ask(Command::EmergencyGlide(command));
    glide(&mut flier, GlideCommand::Activate).unwrap();
    flier.fly(20.0);
    assert!(!is_holding(&flier) && flier.suite.fms.plan.legs.is_empty());
    glide(&mut flier, GlideCommand::Cancel).unwrap();
    assert_eq!(flier.suite.fms.plan, plan);
    flier.fly(0.1);
    assert_eq!(index(&flier), 1);
    let guidance = flier.suite.fms.guidance.unwrap();
    assert!(guidance.across_nm.is_some(), "{guidance:?}");
    flier.send(Command::Afcs(AfcsKey::Navigation));
    assert!(flier.fly_until(300.0, is_holding));
    assert!(flier.suite.fms.is_suspended());
    flier.fly(TWICE_ROUND_S);
    assert_eq!((index(&flier), is_holding(&flier)), (1, true));
}

#[test]
fn a_climb_in_a_hold_ends_it_at_its_fix() {
    let mut flier = before_hold(Code::Ha);
    assert!(flier.fly_until(120.0, is_holding));
    flier.fly(100.0);
    flier.altitude_ft = 5_100.0;
    assert!(flier.fly_until(TWICE_ROUND_S, |f| index(f) == 2));
    assert!(flier.at.distance_nm(at(270.0, 6.0)) < 0.05);
}

#[test]
fn the_crew_leaves_a_hold_at_its_fix() {
    let mut flier = before_hold(Code::Hm);
    assert!(flier.fly_until(120.0, is_holding));
    // On the way outbound, which is cut short.
    flier.fly(75.0);
    crew(&mut flier, PlanCommand::Resume);
    flier.fly(1.0);
    assert!(is_holding(&flier) && !flier.suite.fms.is_suspended());
    assert!(flier.fly_until(120.0, |f| index(f) == 2));
    assert!(flier.at.distance_nm(at(270.0, 6.0)) < 0.05);
}

#[test]
fn a_stopped_plan_flies_a_published_round_again_until_it_goes_on() {
    let mut flier = before_hold(Code::Hf);
    assert!(flier.fly_until(120.0, is_holding));
    crew(&mut flier, PlanCommand::Suspend);
    assert_eq!(flier.suite.fms.phase_label(), "SUSP");
    flier.fly(TWICE_ROUND_S);
    assert_eq!((index(&flier), is_holding(&flier)), (1, true));
    // Round and round, and not on beyond the fix.
    assert!(flier.at.distance_nm(at(270.0, 6.0)) < 4.0);
    assert!(flier.suite.fms.guidance.unwrap().across_nm.unwrap().abs() < 0.1);
    crew(&mut flier, PlanCommand::Resume);
    assert!(flier.fly_until(300.0, |f| index(f) == 2));
    // Stopped and let go before the hold, it is flown as if nothing had been.
    let mut flier = before_hold(Code::Hf);
    crew(&mut flier, PlanCommand::Suspend);
    flier.fly(5.0);
    crew(&mut flier, PlanCommand::Resume);
    assert!(flier.fly_until(120.0, is_holding));
    assert!(!flier.suite.fms.is_suspended());
    assert!(flier.fly_until(300.0, |f| index(f) == 2));
}

#[test]
fn a_stopped_plan_flies_on_beyond_the_end_of_its_leg_and_then_to_the_next() {
    let mut flier = along([fix("ONE", at(270.0, 6.0)), fix("TWO", at(0.0, 5.0))].into());
    crew(&mut flier, PlanCommand::Suspend);
    crew(&mut flier, PlanCommand::Suspend);
    flier.fly(150.0);
    let fms = &flier.suite.fms;
    let way = fms.guidance.unwrap();
    assert_eq!(
        (index(&flier), way.to, fms.phase_label()),
        (0, false, "SUSP")
    );
    assert!((flier.heading_true - 90.0).abs() < 1.0);
    crew(&mut flier, PlanCommand::Resume);
    flier.fly(1.0);
    assert_eq!((index(&flier), flier.suite.fms.is_suspended()), (1, false));
}

#[test]
fn a_climb_and_an_open_heading_wait_until_the_crew_goes_on() {
    for leg in [
        toward(Code::Ca, 90.0, 5_000.0),
        toward(Code::Va, 90.0, 5_000.0),
        toward(Code::Vm, 90.0, 0.0),
        toward(Code::Fm, 90.0, 0.0),
    ] {
        let told = format!("{leg:?}");
        let mut flier = along([leg, fix("NORTH", at(0.0, 9.0))].into());
        flier.fly(60.0);
        assert_eq!(index(&flier), 0, "{told}");
        assert_eq!(flier.suite.fms.phase_label(), "SUSP", "{told}");
        // What is counted is the way to the first place there is.
        let way = flier.suite.fms.guidance.unwrap();
        let ahead_nm = way.ahead_nm.unwrap();
        assert!(
            (ahead_nm - flier.at.distance_nm(at(0.0, 9.0))).abs() < 0.01,
            "{told}"
        );
        // What waits is not stopped once more.
        crew(&mut flier, PlanCommand::Suspend);
        crew(&mut flier, PlanCommand::Resume);
        assert_eq!(index(&flier), 1, "{told}");
        // Behind the last leg there is nothing to go on to.
        flier.suite.fms.navigator.flown.plan.legs.truncate(1);
        crew(&mut flier, PlanCommand::ActivateLeg(0));
        flier.fly(0.1);
        let on = flier.ask(at_navigator(PlanCommand::Resume));
        assert_eq!(on, Err(Refusal::NoNextLeg), "{told}");
    }
}

#[test]
fn a_climb_that_is_over_leads_on() {
    let mut flier = along([toward(Code::Ca, 90.0, 5_000.0), fix("NORTH", at(0.0, 9.0))].into());
    flier.fly(20.0);
    flier.altitude_ft = 5_000.0;
    flier.fly(1.0);
    assert_eq!((index(&flier), flier.suite.fms.is_suspended()), (1, false));
}

#[test]
fn a_heading_that_misses_the_next_line_is_held_by_the_compass_not_by_the_track() {
    // The next line runs beside this one, and nothing tells of the wind that drifts the
    // aircraft nine degrees: without the air data the track is all there is beside it.
    let next = published(Code::Cf, "NEXT", at(330.0, 9.0), toward_only(90.0));
    let mut flier = along([toward(Code::Vi, 90.0, 0.0), next].into());
    flier.fault = |sensed| sensed.air = None;
    flier.wind = [16.0, 0.0];
    assert!(flier.fly_until(40.0, |f| index(f) == 1));
}

fn toward_only(deg: f64) -> Given {
    Given {
        course_deg: Some(deg),
        ..Given::default()
    }
}

#[test]
fn a_heading_is_turned_to_on_its_side_unless_it_is_nearly_there() {
    use Side::{Left, Right};
    // The side published, the heading to turn to from the east, and the side turned to.
    for (turn, to_deg, turns) in [
        (None, 240.0, Right),
        (Some(Right), 240.0, Right),
        (Some(Left), 240.0, Left),
        (Some(Right), 300.0, Right),
        (Some(Left), 300.0, Left),
        (Some(Left), 120.0, Right),
        (Some(Right), 60.0, Left),
    ] {
        let given = Given {
            turn,
            ..toward_only(to_deg)
        };
        let leg = published(Code::Vm, "", at(0.0, 0.0), given);
        let mut flier = along([leg].into());
        flier.fly(4.0);
        let sign = if turns == Right { 1.0 } else { -1.0 };
        let told = format!("{turn:?} {to_deg}: {}", flier.roll_deg);
        assert!(flier.roll_deg * sign > 10.0, "{told}");
        // Turned too far by hand, it comes back and does not go all the way round.
        flier.heading_true = to_deg + sign * 15.0;
        flier.fly(20.0);
        let off_deg = wrap_180(flier.heading_true - to_deg);
        assert!(off_deg.abs() < 1.0, "{told} {off_deg}");
    }
}

/// The approach from the north, whose first leg is an arc.
fn on_arc() -> Flier {
    let mut flier = Flier::at(300.0, 12.0, 210.0);
    flier.world = World::coded();
    let approach = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09Y".to_owned(),
        transition: Some("NORTH".to_owned()),
        activate: false,
    };
    crew(&mut flier, approach);
    crew(&mut flier, PlanCommand::ActivateLeg(1));
    flier.fly(0.1);
    flier.send(Command::Afcs(AfcsKey::Autopilot));
    flier.send(Command::Afcs(AfcsKey::Navigation));
    flier.fly(20.0);
    flier
}

fn names(legs: &[PlanLeg]) -> Vec<String> {
    let named = |leg: &PlanLeg| format!("{} {}", leg.leg().code().letters(), leg.ident());
    legs.iter().map(named).collect()
}

#[test]
fn the_display_flies_the_chord_of_an_arc_it_takes_over() {
    for fails in [false, true] {
        let mut flier = on_arc();
        let arc = flier.suite.fms.guidance.unwrap();
        assert!(arc.bend_nm.is_some_and(|nm| (nm + 12.0).abs() < 0.1));
        assert!(arc.across_nm.unwrap().abs() < 0.02);
        if fails {
            flier.navigator = silent;
            flier.fly(0.1);
        } else {
            flier.send(plan(PlanCommand::Source(PlanSource::Internal)));
        }
        flier.fly(0.1);
        let fms = &flier.suite.fms;
        // Of the procedure its places are left, one after the other and once each.
        let expected = [
            "TF NORTH", "TF INTER", "TF FINAL", "TF STEPD", "TF RW09", "TF MISSN",
        ];
        assert_eq!(names(&fms.own.plan.legs), expected, "{fails}");
        assert_eq!(fms.active_index(), Some(1));
        // From the beginning of the arc to its end the straight line lies inside of it.
        let chord = fms.guidance.unwrap();
        let [from, to] = [at(315.0, 12.0), at(270.0, 12.0)];
        let place = flier.at.about(from, from.course_deg(to));
        assert!(
            chord.bend_nm.is_none() && place.across_nm > 0.4,
            "{place:?}"
        );
        assert!((chord.across_nm.unwrap() - place.across_nm).abs() < 0.01);
        assert!(!fms.is_suspended() && !fms.navigator.flown.is_suspended());
    }
}

#[test]
fn a_heading_is_held_until_the_crew_goes_on_to_the_next_point() {
    let next = published(Code::Df, "NORTH", at(0.0, 9.0), Given::default());
    for wind in [[0.0, 0.0], [18.0, -9.0], [-14.0, 14.0]] {
        let mut flier = along([toward(Code::Vm, 40.0, 0.0), next.clone()].into());
        flier.wind = wind;
        let mut most_deg = 0.0_f64;
        // Onto the heading in half a minute, and then along it for a minute and a half.
        flier.fly(30.0);
        for _ in 0..900 {
            flier.fly(0.1);
            most_deg = most_deg.max(wrap_180(flier.heading_true - 40.0).abs());
        }
        assert!(most_deg < 1.0, "{wind:?}: {most_deg}");
        let label = flier.suite.fms.phase_label();
        assert_eq!((index(&flier), label), (0, "SUSP"), "{wind:?}");
        // The way direct to the point begins where the crew goes on.
        crew(&mut flier, PlanCommand::Resume);
        assert!(flier.fly_until(400.0, |f| f.at.distance_nm(at(0.0, 9.0)) < 0.05));
        assert!(!flier.suite.fms.is_suspended(), "{wind:?}");
    }
}

#[test]
fn what_has_no_place_is_not_in_the_plan_of_the_display() {
    // On a heading and round a hold: the display goes to the next place there is.
    let open = [toward(Code::Vm, 90.0, 0.0), fix("NORTH", at(0.0, 9.0))];
    let mut on_heading = along(open.into());
    let mut in_hold = before_hold(Code::Hm);
    assert!(in_hold.fly_until(120.0, is_holding));
    // The fix of the hold lies under the aircraft, and with it the next leg has begun.
    for (flier, plan_left, ident) in [(&mut on_heading, 1, "NORTH"), (&mut in_hold, 2, "FIELD")] {
        assert!(flier.suite.fms.is_suspended());
        flier.send(plan(PlanCommand::Source(PlanSource::Internal)));
        flier.fly(0.1);
        let fms = &flier.suite.fms;
        assert_eq!(fms.own.plan.legs.len(), plan_left);
        assert_eq!(fms.leg.as_ref().unwrap().to.ident(), ident);
        assert!(!fms.is_suspended() && fms.guidance.unwrap().across_nm.is_some());
        // The navigator has kept its leg for the way back.
        assert!(fms.navigator.flown.is_suspended());
    }
}
