//! The course to the airport is laid anew where the aircraft has left it.

use alloc::vec::Vec;

use super::super::GlideCommand;
use super::{LOOKS_S, ask, destination, hear, said, silent};
use crate::command::{Command, NavCommand, Select};
use crate::demo::{FIELD, Flier, point};
use crate::earth::{LatLon, wrap_180};
use crate::navdata::{NavPoint, PointKind};
use crate::suite::AROUND_EVERY_S;
use crate::suite::afcs::{AfcsKey, Lateral};
use crate::suite::alerts::Sound;
use crate::suite::fms::{GpsGuidance, PlanCommand, PlanEdit};
use crate::suite::nav::NavSource;
use GlideCommand::{Activate, Cancel};

/// Half the full scale of the needle, nautical miles.
const HALF_NM: f64 = 0.15;
/// One step of the test aircraft, seconds.
const STEP_S: f64 = 0.05;

/// Where the course that is flown begins.
fn begins(flier: &Flier) -> LatLon {
    flier.suite.fms.leg.as_ref().unwrap().from.unwrap()
}

fn guidance(flier: &Flier) -> GpsGuidance {
    flier.suite.fms.guidance.unwrap()
}

/// How far right of the course `guidance` has the aircraft, nautical miles.
fn beside(guidance: &GpsGuidance) -> f64 {
    guidance.across_nm.unwrap()
}

/// A course laid anew: how long after the first step, how far beside the old one, and how far
/// the track was from the way to the airport.
#[derive(Debug, Clone, Copy)]
struct Laid {
    at_s: f64,
    beside_nm: f64,
    to_turn_deg: f64,
}

/// The courses laid anew in the next `seconds`.
fn laid(flier: &mut Flier, seconds: f64) -> Vec<Laid> {
    let mut all = Vec::new();
    for step in 0..(seconds / STEP_S) as u32 {
        let (from, before) = (begins(flier), guidance(flier));
        flier.fly(STEP_S);
        if begins(flier) != from {
            let after = guidance(flier);
            assert!(beside(&after).abs() < 1e-6, "{after:?}");
            assert!((after.full_scale_nm - 0.3).abs() < 1e-9);
            let track = flier.suite.sensed.gps.unwrap().track_deg;
            all.push(Laid {
                at_s: f64::from(step) * STEP_S,
                beside_nm: beside(&before).abs(),
                to_turn_deg: wrap_180(after.bearing_deg.unwrap() - track).abs(),
            });
        }
    }
    all
}

/// Puts the aircraft `nm` to the right of where it is.
fn blow_aside(flier: &mut Flier, nm: f64) {
    flier.at = flier.at.moved(flier.heading_true + 90.0, nm);
}

fn airport(ident: &str, at: LatLon) -> NavPoint {
    NavPoint {
        at,
        ..point(ident, PointKind::Airport, 0.0, 0.0)
    }
}

/// A glide to the airport ahead, on its course.
fn gliding() -> Flier {
    let mut flier = silent(9.0, 7_500.0, 90.0);
    ask(&mut flier, Activate).unwrap();
    flier.fly(10.0);
    flier
}

#[test]
fn past_half_the_scale_the_course_is_laid_anew_once() {
    let mut flier = gliding();
    let first = begins(&flier);
    blow_aside(&mut flier, HALF_NM - 0.01);
    flier.fly(STEP_S);
    assert_eq!(begins(&flier), first);
    assert!(beside(&guidance(&flier)) > 0.13);

    blow_aside(&mut flier, 0.02);
    let here = flier.at;
    flier.fly(STEP_S);
    assert!(begins(&flier).distance_nm(here) < 1e-6);
    let laid_anew = guidance(&flier);
    assert!(beside(&laid_anew).abs() < 1e-6);
    assert!((laid_anew.course_deg - here.course_deg(FIELD)).abs() < 1e-6);
    assert!((laid_anew.distance_nm.unwrap() - here.distance_nm(FIELD)).abs() < 1e-6);
    // From there it is flown to the airport.
    assert!(laid(&mut flier, 200.0).is_empty());
    assert!(beside(&guidance(&flier)).abs() < 0.02);
}

#[test]
fn about_the_limit_it_does_not_swing_between_two_courses() {
    let mut flier = gliding();
    blow_aside(&mut flier, HALF_NM - 0.005);
    let mut courses = 0;
    for gust in 0..200 {
        blow_aside(&mut flier, if gust % 2 == 0 { 0.01 } else { -0.01 });
        courses += laid(&mut flier, STEP_S).len();
    }
    assert_eq!(courses, 1);
}

#[test]
fn a_long_turn_to_the_airport_ends_on_a_course_of_its_own() {
    for heading in [265.0, 275.0, 0.0, 200.0] {
        let mut flier = silent(7.0, 6_000.0, heading);
        ask(&mut flier, Activate).unwrap();
        let begun = begins(&flier);
        let courses = laid(&mut flier, 90.0);
        let [one] = courses[..] else {
            panic!("{heading}: {courses:?}");
        };
        // Not in the turn, though the needle was past the limit long before.
        assert!(one.to_turn_deg < 31.0, "{heading}: {one:?}");
        assert!(one.beside_nm > HALF_NM, "{heading}: {one:?}");
        assert!(begins(&flier).distance_nm(begun) > HALF_NM);
        let now = guidance(&flier);
        assert!(beside(&now).abs() < 0.01, "{heading}: {now:?}");
        let off = wrap_180(flier.heading_true - now.bearing_deg.unwrap()).abs();
        assert!(off < 1.0, "{heading}: {off}");
    }
}

#[test]
fn flown_away_by_hand_the_needle_follows_without_haste() {
    let mut flier = gliding();
    flier.send(Command::Afcs(AfcsKey::Autopilot));
    flier.hands = Some([0.0, 0.0]);
    flier.heading_true = 180.0;
    let courses = laid(&mut flier, 60.0);
    assert!(courses.len() > 3, "{courses:?}");
    for pair in courses.windows(2) {
        let [before, after] = pair else { continue };
        assert!(after.at_s - before.at_s > 4.0, "{courses:?}");
    }
}

#[test]
fn what_the_crew_has_chosen_stays_and_nothing_is_said() {
    let mut flier = gliding();
    let source = NavSource::Vloc(0);
    flier.send(Command::Nav(NavCommand::Source(source)));
    flier.send(Command::Select(Select::Heading(90.0)));
    flier.send(Command::Afcs(AfcsKey::Heading));
    // A nearer one with a longer runway is no reason to go elsewhere.
    let better = airport("KCOL", flier.at.moved(90.0, 4.0));
    flier.world.more.push(better);
    flier.fly(LOOKS_S);
    assert_eq!(flier.suite.glide.best.as_ref().unwrap().ident, "KCOL");
    let before = flier.suite.clone();
    blow_aside(&mut flier, 0.4);
    let from = begins(&flier);
    assert_eq!(said(&hear(&mut flier, 1.0)), []);
    assert_ne!(begins(&flier), from);
    let suite = &flier.suite;
    assert_eq!(destination(&flier), Some("KTST"));
    assert_eq!(suite.nav.source, source);
    assert_eq!(suite.afcs.lateral, Lateral::Heading);
    assert_eq!(suite.afcs.engaged, before.afcs.engaged);
    assert_eq!(suite.radios.com, before.radios.com);
    assert_eq!(suite.fms.recent, before.fms.recent);
}

#[test]
fn an_airport_lost_in_the_same_moment_is_told_once_and_the_plan_is_kept() {
    let mut flier = silent(9.0, 7_500.0, 90.0);
    let crew = point("ALPHA", PointKind::Fix, 0.0, 12.0);
    let entered = PlanEdit::Insert(usize::MAX, alloc::boxed::Box::new(crew));
    flier.send(Command::Plan(PlanCommand::Edit(entered)));
    flier.fly(1.0);
    let before = flier.suite.fms.clone();
    ask(&mut flier, Activate).unwrap();
    flier.fly(10.0);
    // First the course alone, then the course and the airport together.
    blow_aside(&mut flier, 0.2);
    assert_eq!(laid(&mut flier, 1.0).len(), 1);
    let near = airport("KDUN", flier.at.moved(90.0, 1.5));
    flier.world.more.push(near);
    blow_aside(&mut flier, 0.2);
    flier.altitude_ft -= 5_000.0;
    flier.suite.since_around_s = AROUND_EVERY_S;
    let from = begins(&flier);
    let heard = said(&hear(&mut flier, 0.1));
    assert!(
        matches!(heard[..], [Sound::AirportOutOfRange, Sound::Land(_)]),
        "{heard:?}"
    );
    assert_eq!(destination(&flier), Some("KDUN"));
    assert_ne!(begins(&flier), from);
    assert!(beside(&guidance(&flier)).abs() < 0.01);
    assert!(laid(&mut flier, 5.0).is_empty());
    ask(&mut flier, Cancel).unwrap();
    assert_eq!(flier.suite.fms.plan, before.plan);
    assert_eq!(flier.suite.fms.leg, before.leg);
}

#[test]
fn without_an_airport_no_course_is_touched() {
    // The plan of the crew stays when there is nowhere to go.
    let mut flier = silent(30.0, 3_300.0, 360.0);
    let far = point("ALPHA", PointKind::Fix, 90.0, 12.0);
    let direct = PlanCommand::DirectTo(alloc::boxed::Box::new(far), None);
    flier.send(Command::Plan(direct));
    ask(&mut flier, Activate).unwrap();
    assert_eq!(destination(&flier), None);
    left_behind(&mut flier, 6.0);

    // So does the way to an airport that was lost, with no other in reach.
    let mut flier = silent(30.0, 6_000.0, 90.0);
    let lost = airport("KABL", flier.at.moved(90.0, 7.0));
    flier.world.more.push(lost);
    flier.fly(LOOKS_S);
    ask(&mut flier, Activate).unwrap();
    assert_eq!(destination(&flier), Some("KABL"));
    flier.altitude_ft -= 4_500.0;
    let heard = said(&hear(&mut flier, LOOKS_S));
    assert_eq!(heard, [Sound::AirportOutOfRange, Sound::NoAirports]);
    left_behind(&mut flier, 0.4);
}

/// The aircraft leaves its course by `nm` to the north, and the course stays.
fn left_behind(flier: &mut Flier, nm: f64) {
    let before = begins(flier);
    flier.at = flier.at.moved(0.0, nm);
    flier.fly(1.0);
    let now = guidance(flier);
    assert!(beside(&now).abs() > now.full_scale_nm * 0.5, "{now:?}");
    assert_eq!(begins(flier), before);
}
