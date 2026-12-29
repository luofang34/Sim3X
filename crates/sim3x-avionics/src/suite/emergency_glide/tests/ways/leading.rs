//! The external navigator that leads the glide, when somebody else than the suite speaks for it.

use super::*;
use crate::demo::STEP_S;
use crate::sensed::NavigatorLink;
use crate::suite::fms::{PlanCommand, PlanSource, Steering};
use crate::suite::tests::beside::StandIn;

fn with(flier: &mut Flier, command: GlideCommand, units: &mut StandIn) -> Result<(), Refusal> {
    let command = Command::EmergencyGlide(command);
    flier.suite.command_with(command, &flier.world, units)
}

/// Steps with the readings of the last one, and the line to the navigator `link`.
fn step(flier: &mut Flier, link: NavigatorLink, units: &mut StandIn) {
    let mut sensed = flier.suite.sensed.clone();
    sensed.navigator.link = link;
    let suite = &mut flier.suite;
    suite.step_with(sensed, STEP_S, &flier.world, units);
}

fn scale(flier: &Flier) -> Option<f64> {
    flier.suite.fms.navigator.flown.scale_nm
}

#[test]
fn it_is_led_to_the_airport_by_one_request_and_given_its_plan_back() {
    let mut flier = silent(5.0, 6_000.0, 90.0);
    let before = flier.suite.fms.navigator.flown.clone();
    let mut units = StandIn::default();
    assert_eq!(with(&mut flier, Activate, &mut units), Ok(()));
    assert_eq!(units.asks, ["lead to"]);
    assert_eq!(destination(&flier), Some("KTST"));
    assert!(scale(&flier).is_some());
    units.asks.clear();
    assert_eq!(with(&mut flier, Cancel, &mut units), Ok(()));
    assert_eq!(units.asks, ["release scale", "give back"]);
    let flown = &flier.suite.fms.navigator.flown;
    assert_eq!((&flown.plan, &flown.leg), (&before.plan, &before.leg));
    assert_eq!(scale(&flier), None);
}

/// Nothing has changed on either side then, and the aircraft glides straight on.
#[test]
fn a_navigator_that_refuses_leads_nowhere() {
    let mut flier = silent(5.0, 6_000.0, 90.0);
    let before = flier.suite.fms.clone();
    let mut units = StandIn::navigator_answering(Some(Refusal::UnitFailed));
    assert_eq!(with(&mut flier, Activate, &mut units), Ok(()));
    assert_eq!(units.asks, ["lead to"]);
    assert_eq!(destination(&flier), None);
    let suite = &flier.suite;
    assert_eq!(suite.afcs.lateral(), Some(Lateral::Roll));
    assert_eq!(
        (&suite.fms.own, &suite.fms.recent),
        (&before.own, &before.recent)
    );
    assert_eq!(suite.fms.navigator.flown, before.navigator.flown);
}

/// Over a broken line the scale cannot be released. That is asked again, once, when the line
/// is whole.
#[test]
fn a_scale_that_is_held_over_a_broken_line_is_released_when_it_is_whole() {
    let mut flier = silent(5.0, 6_000.0, 90.0);
    ask(&mut flier, Activate).unwrap();
    let mut units = StandIn::navigator_answering(Some(Refusal::UnitSilent));
    for _ in 0..3 {
        step(&mut flier, NavigatorLink::PlanLost, &mut units);
    }
    assert_eq!(flier.suite.emergency_glide.active, None);
    assert_eq!(units.asks, ["release scale"], "not over the broken line");
    assert!(scale(&flier).is_some());
    let mut units = StandIn::default();
    for _ in 0..3 {
        step(&mut flier, NavigatorLink::Working, &mut units);
    }
    assert_eq!(units.asks, ["release scale"]);
    assert_eq!(scale(&flier), None);
}

#[test]
fn a_course_laid_anew_is_asked_for_in_the_step() {
    let mut flier = silent(5.0, 6_000.0, 90.0);
    ask(&mut flier, Activate).unwrap();
    // The wind and the crew have carried it off the line.
    let mut sensed = flier.suite.sensed.clone();
    if let Some(fix) = &mut sensed.gps {
        fix.at = fix.at.moved(0.0, 0.25);
    }
    if let Some(fix) = &mut sensed.navigator.fix {
        fix.at = fix.at.moved(0.0, 0.25);
    }
    let mut units = StandIn::default();
    let suite = &mut flier.suite;
    suite.step_with(sensed.clone(), STEP_S, &flier.world, &mut units);
    assert_eq!(units.asks, ["fly straight on"]);
    suite.step_with(sensed, STEP_S, &flier.world, &mut units);
    assert_eq!(units.asks, ["fly straight on"], "it is on the line again");
}

/// Its plan could not be given back: it still flies to the airport, and still steers.
#[test]
fn a_navigator_that_keeps_the_glide_s_plan_goes_on_steering() {
    for (refuses, steering) in [
        (None, Steering::Internal),
        (Some(Refusal::UnitFailed), Steering::External),
    ] {
        let mut flier = silent(5.0, 6_000.0, 90.0);
        flier.send(Command::Plan(PlanCommand::Source(PlanSource::Internal)));
        ask(&mut flier, Activate).unwrap();
        assert_eq!(flier.suite.fms.steering, Steering::External);
        let mut units = StandIn::navigator_answering(refuses);
        assert_eq!(with(&mut flier, Cancel, &mut units), Ok(()));
        assert_eq!(flier.suite.emergency_glide.active, None);
        assert_eq!(flier.suite.fms.steering, steering);
    }
}
