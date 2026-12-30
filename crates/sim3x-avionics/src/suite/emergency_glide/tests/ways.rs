//! How a glide changes its way.

mod leading;
mod tuning;

use alloc::borrow::ToOwned;
use alloc::boxed::Box;

use super::super::measured::Measured;
use super::super::{Destination, GlideCommand};
use super::{LOOKS_S, ask, destination, hear, last_sound, said, silent};
use crate::aircraft::GlideControl;
use crate::command::Command;
use crate::demo::Flier;
use crate::earth::FEET_PER_NM;
use crate::navdata::{NavPoint, PointKind};
use crate::refusal::Refusal;
use crate::suite::afcs::{AfcsKey, Lateral};
use crate::suite::alerts::Sound;
use crate::suite::fms::{NavigatorCommand, PlanCommand, PlanEdit};
use crate::suite::radios::GUARD_KHZ;
use GlideCommand::{Activate, Cancel, FlyOffered, NavigatorKey, Switch};

/// Puts an airport `nm` from the aircraft on the true course `course_deg`.
fn airport(flier: &mut Flier, ident: &str, course_deg: f64, nm: f64) {
    let at = flier.at.moved(course_deg, nm);
    let point = NavPoint {
        at,
        ..crate::demo::point(ident, PointKind::Airport, 0.0, 0.0)
    };
    flier.world.more.push(point);
}

/// How far the ring lies ahead of an aircraft that flies north.
fn ring_ahead(flier: &Flier) -> f64 {
    flier.suite.glide.ring[0].distance_nm(flier.at)
}

#[test]
fn a_better_airport_does_not_lead_it_elsewhere() {
    let mut flier = silent(30.0, 6_000.0, 360.0);
    airport(&mut flier, "KABL", 0.0, 5.0);
    flier.fly(LOOKS_S);
    ask(&mut flier, Activate).unwrap();
    assert_eq!(destination(&flier), Some("KABL"));
    // One with a longer runway, and nearer.
    airport(&mut flier, "KCOL", 0.0, 3.0);
    flier.fly(LOOKS_S);
    assert_eq!(flier.suite.glide.best.as_ref().unwrap().ident, "KCOL");
    assert_eq!(destination(&flier), Some("KABL"));
    assert_eq!(flier.suite.offered_airport(), None);
    assert_eq!(ask(&mut flier, FlyOffered), Err(Refusal::NoSuchItem));
}

/// Flies direct to the airport `ident`, along `course` if one is given.
fn direct(flier: &Flier, ident: &str, course: Option<f64>) -> PlanCommand {
    let there = flier.world.more.iter().find(|point| point.ident == ident);
    PlanCommand::DirectTo(Box::new(there.unwrap().clone()), course)
}

fn at_navigator(plan: PlanCommand) -> Command {
    Command::Navigator(NavigatorCommand::Plan(plan))
}

#[test]
fn an_airport_in_reach_that_the_crew_flies_to_at_the_navigator_is_its_new_end() {
    for course in [None, Some(40.0)] {
        let mut flier = silent(30.0, 6_000.0, 360.0);
        airport(&mut flier, "KABL", 0.0, 6.0);
        airport(&mut flier, "KCOL", 90.0, 4.0);
        let far = crate::demo::point("ALPHA", PointKind::Fix, 0.0, 12.0);
        let entered = PlanEdit::Insert(usize::MAX, Box::new(far));
        flier.send(Command::Plan(PlanCommand::Edit(entered)));
        flier.fly(LOOKS_S);
        let before = flier.suite.fms.clone();
        ask(&mut flier, Activate).unwrap();
        let first = destination(&flier).unwrap().to_owned();
        let other = if first == "KABL" { "KCOL" } else { "KABL" };
        flier.fly(5.0);
        flier.send(at_navigator(direct(&flier, other, course)));
        assert_eq!(destination(&flier), Some(other));
        assert!(matches!(last_sound(&flier), Sound::AirportAt(_)));
        flier.fly(1.0);
        let suite = &flier.suite;
        assert_eq!(suite.fms.leg.as_ref().unwrap().to.ident(), other);
        let guidance = suite.fms.guidance.unwrap();
        assert!(guidance.across_nm.unwrap().abs() < 0.05, "{guidance:?}");
        assert!((guidance.full_scale_nm - 0.3).abs() < 1e-9);
        assert!(suite.afcs.is_engaged());
        assert_eq!(suite.afcs.lateral(), Some(Lateral::Gps));
        // The plan of the crew is still the one from before the first airport.
        ask(&mut flier, Cancel).unwrap();
        assert_eq!(flier.suite.fms.plan, before.plan);
        assert_eq!(flier.suite.fms.leg, before.leg);
    }
}

#[test]
fn one_out_of_reach_or_chosen_at_the_display_ends_it() {
    for (nm, at_display) in [(25.0, false), (4.0, true)] {
        let mut flier = silent(30.0, 6_000.0, 360.0);
        airport(&mut flier, "KABL", 0.0, 6.0);
        airport(&mut flier, "KCOL", 90.0, nm);
        flier.fly(LOOKS_S);
        ask(&mut flier, Activate).unwrap();
        let there = direct(&flier, "KCOL", None);
        flier.send(if at_display {
            Command::Plan(there)
        } else {
            at_navigator(there)
        });
        assert_eq!(flier.suite.emergency_glide.active, None, "{nm}");
        assert_eq!(last_sound(&flier), Sound::GlideCancelled, "{nm}");
        let leg = flier.suite.fms.leg.as_ref().unwrap();
        assert_eq!(leg.to.ident(), "KCOL", "{nm}");
    }
}

#[test]
fn a_glide_that_leads_nowhere_goes_to_the_airport_the_crew_names() {
    let mut flier = silent(30.0, 3_300.0, 360.0);
    ask(&mut flier, Activate).unwrap();
    assert_eq!(destination(&flier), None);
    airport(&mut flier, "KDUN", 0.0, 2.5);
    flier.send(at_navigator(direct(&flier, "KDUN", None)));
    assert_eq!(destination(&flier), Some("KDUN"));
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Gps));
}

#[test]
fn an_airport_that_falls_out_of_reach_gives_way_to_another() {
    let mut flier = silent(30.0, 6_000.0, 360.0);
    airport(&mut flier, "KABL", 0.0, 7.0);
    flier.fly(LOOKS_S);
    ask(&mut flier, Activate).unwrap();
    assert_eq!(destination(&flier), Some("KABL"));
    airport(&mut flier, "KDUN", 0.0, 3.0);
    // Something hangs down from the aircraft: it sinks far faster than it is configured to.
    flier.thrust = -1.8;
    let heard = hear(&mut flier, 40.0);
    let [
        (Sound::AirportOutOfRange, ..),
        (Sound::AirportAt(_) | Sound::Land(_), ..),
        ..,
    ] = heard[..]
    else {
        panic!("{heard:?}");
    };
    assert_eq!(destination(&flier), Some("KDUN"));
    let leg = flier.suite.fms.leg.as_ref().unwrap();
    assert_eq!(leg.to.ident(), "KDUN");
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Gps));
}

#[test]
fn with_nothing_left_in_reach_it_glides_straight_on_until_the_crew_takes_another() {
    let mut flier = silent(30.0, 6_000.0, 360.0);
    airport(&mut flier, "KABL", 0.0, 7.0);
    flier.fly(LOOKS_S);
    ask(&mut flier, Activate).unwrap();
    // The pilot has taken the controls, and nobody takes them away again.
    flier.send(Command::Afcs(AfcsKey::Autopilot));
    flier.send(Command::Afcs(AfcsKey::Protection(false)));
    flier.thrust = -1.8;
    let heard = said(&hear(&mut flier, 40.0));
    let told = [Sound::AirportOutOfRange, Sound::NoAirports];
    assert_eq!(heard, told);
    assert_eq!(destination(&flier), None);
    let suite = &flier.suite;
    assert_eq!(
        (suite.afcs.lateral(), suite.afcs.is_engaged()),
        (Some(Lateral::Roll), false)
    );
    assert_eq!(suite.radios.com[0].standby_khz, GUARD_KHZ);

    flier.thrust = 0.0;
    let ahead = flier.heading_true;
    airport(&mut flier, "KDUN", ahead, 1.0);
    flier.fly(LOOKS_S);
    assert_eq!(flier.suite.offered_airport().unwrap().ident, "KDUN");
    assert_eq!(destination(&flier), None);
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Roll));
    ask(&mut flier, FlyOffered).unwrap();
    assert_eq!(destination(&flier), Some("KDUN"));
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Gps));
    assert!(!flier.suite.afcs.is_engaged());
    assert_eq!(flier.suite.offered_airport(), None);
}

#[test]
fn with_a_switch_the_key_of_the_navigator_does_not_begin_it() {
    let mut flier = silent(7.0, 6_000.0, 90.0);
    assert_eq!(ask(&mut flier, NavigatorKey), Err(Refusal::NotInstalled));
    flier.suite.aircraft.navigators.emergency_glide = GlideControl::Keys;
    assert_eq!(ask(&mut flier, Switch), Err(Refusal::NotInstalled));
    ask(&mut flier, NavigatorKey).unwrap();
    let begun = flier.suite.emergency_glide.clone();
    // Holding the key once more begins nothing anew.
    ask(&mut flier, Activate).unwrap();
    assert_eq!(flier.suite.emergency_glide, begun);
}

#[test]
fn the_ring_is_that_of_the_glide_as_it_is() {
    let mut flier = silent(30.0, 9_000.0, 360.0);
    ask(&mut flier, Activate).unwrap();
    let configured = flier.suite.aircraft.glide_ratio;
    let ratio = |flier: &Flier| flier.suite.emergency_glide.active.as_ref().unwrap().ratio();
    assert!((ratio(&flier) / configured - 1.0).abs() < 0.01);
    flier.fly(60.0);
    let clean = ratio(&flier);
    let (from, height) = (flier.at, flier.altitude_ft);
    flier.fly(60.0);
    let real = flier.at.distance_nm(from) * FEET_PER_NM / (height - flier.altitude_ft);
    assert!((clean / real - 1.0).abs() < 0.05, "{clean} for {real}");
    // The aircraft of the tests glides better than it is configured to, and the ring says so.
    assert!(real > configured + 0.5);
    let above_nm = (flier.altitude_ft - crate::demo::FIELD_FT) / FEET_PER_NM;
    let shown = ring_ahead(&flier) / above_nm;
    assert!((shown - real).abs() < 0.8, "{shown} for {real}");
    // Flaps: within half a minute it is known what they cost.
    flier.thrust = -1.0;
    flier.fly(10.0);
    let soon = ratio(&flier);
    flier.fly(20.0);
    let later = ratio(&flier);
    flier.fly(40.0);
    assert!(soon < clean && later < soon);
    assert!((later / ratio(&flier) - 1.0).abs() < 0.07, "{later}");
}

#[test]
fn speed_given_up_is_no_glide() {
    // Slowing down by a knot a second in level flight costs what a glide of 19 to 1 does.
    let mut measured = Measured::from(9.0);
    for _ in 0..1_200 {
        measured.step(90.0, -1.0, 0.0, 0.05);
    }
    let ratio = measured.ratio();
    assert!((ratio - 19.06).abs() < 0.1, "{ratio}");
    // An aircraft that does not sink has no end of its glide, but the ring has.
    for _ in 0..4_000 {
        measured.step(90.0, 0.0, 500.0, 0.05);
    }
    assert!((measured.ratio() - 60.0).abs() < 1e-6);
    // Nothing is known of an aircraft that hardly moves.
    let still = measured;
    measured.step(10.0, 0.0, -500.0, 10.0);
    assert_eq!(measured, still);
}

#[test]
fn both_ends_of_the_runway_are_known() {
    let mut flier = silent(7.0, 6_000.0, 90.0);
    ask(&mut flier, Activate).unwrap();
    let active = flier.suite.emergency_glide.active.as_ref().unwrap();
    let Destination { runway, .. } = active.to.as_ref().unwrap();
    assert_eq!(runway.ends.as_deref(), Some("09-27"));
    assert!(matches!(last_sound(&flier), Sound::AirportAt(_)));
}
