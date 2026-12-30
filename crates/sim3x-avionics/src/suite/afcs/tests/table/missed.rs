//! Going around: the missed approach in the plan, and the course the needle shows from then on.

use alloc::string::String;

use super::approach::{approach, approach_from_afar, inbound, satellite};
use super::*;
use crate::navdata::FixRole;
use crate::refusal::Refusal;
use crate::suite::fms::NavigatorCommand;
use crate::suite::nav::SourceKind;
use crate::suite::tests::beside::StandIn;

/// The leg being flown: where it ends, and what that is on the approach.
fn flown_to(flier: &Flier) -> (String, FixRole) {
    let leg = flier.suite.fms.leg.as_ref().unwrap();
    (leg.to.ident().to_owned(), leg.to.role())
}

/// Down the glidepath of the satellite approach.
fn by_satellites() -> Flier {
    let mut flier = satellite();
    approach(&mut flier);
    until_vertical(&mut flier, 1_500.0, Vertical::Glidepath);
    flier
}

/// The same with a station beside the runway on the needle, as one who checks it would do.
fn with_a_station_shown() -> Flier {
    let mut flier = by_satellites();
    tune(&mut flier, VOR_KHZ);
    flier.fly(1.0);
    choose(&mut flier, NavSource::Vloc(0));
    flier
}

/// Down the glide slope, with the source changed to the localizer by itself.
fn by_radio() -> Flier {
    let mut flier = inbound();
    approach_from_afar(&mut flier);
    until_vertical(&mut flier, 1_500.0, Vertical::Glideslope);
    assert_eq!(flier.suite.nav.source, NavSource::Vloc(0));
    flier
}

/// As far as the missed approach point, where the plan waits.
fn at_missed_point() -> Flier {
    let mut flier = by_radio();
    assert!(flier.fly_until(600.0, |f| f.suite.fms.is_suspended()));
    assert_eq!(flown_to(&flier).1, FixRole::MissedApproachPoint);
    flier
}

fn navigator(flier: &mut Flier, command: PlanCommand) {
    flier.send(Command::Navigator(NavigatorCommand::Plan(command)));
}

fn is_missed(flier: &Flier) -> bool {
    flown_to(flier).1 == FixRole::Missed
}

/// Flies on until the plan has come to the missed approach.
fn until_missed(flier: &mut Flier) {
    let before = flown_to(flier);
    assert!(!is_missed(flier), "{before:?}");
    assert!(flier.fly_until(600.0, is_missed), "{:?}", flown_to(flier));
}

/// The plan leads down the final course to the missed approach point first, whatever the needle
/// shows, and from there on by satellite.
#[test]
fn going_around_from_an_approach_flies_its_missed_approach_by_satellite() {
    for from in [by_satellites, with_a_station_shown, by_radio] {
        let mut flier = from();
        let (before, source) = (flown_to(&flier), flier.suite.nav.source);
        press(&mut flier, &[AfcsKey::TakeoffGoAround]);
        assert_eq!(flown_to(&flier), before);
        flier.fly(0.1);
        assert_eq!(status_box(&flier), "AP | GA | GA [ALTS]");
        assert_eq!(flier.suite.nav.source, source);
        // Pressed again it is still the same missed approach.
        press(&mut flier, &[AfcsKey::TakeoffGoAround]);
        until_missed(&mut flier);
        assert!(!flier.suite.fms.is_suspended());
        assert_eq!(flier.suite.nav.source, NavSource::Gps);
        assert_eq!(flier.suite.nav.cdi.kind, SourceKind::Gps);
        // Again on the way out it does not begin anew.
        flier.fly_until(900.0, |f| !is_missed(f));
        let before = flown_to(&flier);
        press(&mut flier, &[AfcsKey::TakeoffGoAround]);
        assert_eq!(flown_to(&flier), before);
    }
}

/// The navigator's own ways to begin it from the missed approach point, where its plan waits
/// for the crew.
#[test]
fn the_missed_approach_of_the_navigator_is_flown_by_satellite_as_well() {
    for command in [PlanCommand::MissedApproach, PlanCommand::Resume] {
        let mut flier = at_missed_point();
        navigator(&mut flier, command.clone());
        assert!(is_missed(&flier), "{command:?}");
        assert_eq!(flier.suite.nav.source, NavSource::Gps, "{command:?}");
        // What followed the localizer ends as it does with any other change of the source.
        assert_eq!(status_box(&flier), "AP | LOC! ROL | GS! PIT [ALTS]");
        press(&mut flier, &[AfcsKey::Navigation]);
        flier.fly(11.0);
        assert_eq!(status_box(&flier), "AP | GPS | PIT [ALTS]", "{command:?}");
    }
}

/// Chosen before its point, the approach goes on as before: down the glide slope. At the point
/// the missed approach begins without another word.
#[test]
fn a_missed_approach_chosen_early_at_the_navigator_begins_at_its_point() {
    let mut flier = by_radio();
    let before = (flown_to(&flier), status_box(&flier));
    navigator(&mut flier, PlanCommand::MissedApproach);
    flier.fly(0.1);
    assert_eq!((flown_to(&flier), status_box(&flier)), before);
    assert_eq!(flier.suite.nav.source, NavSource::Vloc(0));
    let runway = FIELD.moved(270.0, 0.5);
    until_missed(&mut flier);
    assert!(flier.at.about(runway, 90.0).along_nm.abs() < 0.1);
    assert_eq!(flier.suite.nav.source, NavSource::Gps);
    assert_eq!(status_box(&flier), "AP | LOC! ROL | GS! PIT [ALTS]");
}

/// A plan that was stopped or held on a course goes on again. What the crew chooses instead of
/// the missed approach ends the wish for it.
#[test]
fn a_missed_approach_that_is_chosen_starts_the_plan_again() {
    let wishes = [
        None,
        Some(PlanCommand::Suspend),
        Some(PlanCommand::Obs(Some(101.0))),
    ];
    for wish in wishes {
        let mut flier = by_radio();
        if let Some(wish) = wish {
            navigator(&mut flier, wish);
        }
        navigator(&mut flier, PlanCommand::MissedApproach);
        let fms = &flier.suite.fms;
        assert!(fms.goes_missed() && !fms.is_suspended() && fms.obs_deg().is_none());
        until_missed(&mut flier);
    }
    for other in [PlanCommand::ActivateApproach, PlanCommand::VectorsToFinal] {
        let mut flier = by_radio();
        navigator(&mut flier, PlanCommand::MissedApproach);
        navigator(&mut flier, other);
        assert!(!flier.suite.fms.goes_missed());
    }
}

/// The localizer is still tuned, and received for a while. Only another approach brings it.
#[test]
fn the_needle_stays_on_the_satellite_course_until_the_next_approach() {
    let mut flier = by_radio();
    press(&mut flier, &[AfcsKey::TakeoffGoAround]);
    until_missed(&mut flier);
    press(&mut flier, &[AfcsKey::Navigation]);
    let mut received_s = 0;
    for _ in 0..60 {
        flier.fly(1.0);
        assert_eq!(flier.suite.nav.source, NavSource::Gps);
        assert_ne!(flier.suite.afcs.lateral_armed(), Some(Lateral::Localizer));
        let right = flier.suite.sensed.nav[0].as_ref();
        received_s += u32::from(right.is_some());
    }
    assert_eq!(received_s, 60);
    // Round again to the first fix.
    flier.at = FIELD.moved(270.0, 36.0);
    flier.fly(0.1);
    flier.send(Command::Plan(PlanCommand::ActivateApproach));
    let changed = |f: &Flier| f.suite.nav.source != NavSource::Gps;
    assert!(flier.fly_until(1_500.0, changed));
}

/// What the crew shows on the needle during the missed approach stays there.
#[test]
fn a_source_chosen_on_the_missed_approach_is_kept() {
    let mut flier = by_radio();
    press(&mut flier, &[AfcsKey::TakeoffGoAround]);
    until_missed(&mut flier);
    choose(&mut flier, NavSource::Vloc(0));
    press(&mut flier, &[AfcsKey::TakeoffGoAround]);
    navigator(&mut flier, PlanCommand::MissedApproach);
    flier.fly(5.0);
    assert_eq!(flier.suite.nav.source, NavSource::Vloc(0));
}

#[test]
fn going_around_without_an_approach_being_flown_leaves_plan_and_needle_alone() {
    let far_ahead = || {
        let mut flier = on_course();
        load(&mut flier, "I09");
        flier.fly(0.2);
        assert!(flier.suite.fms.approach().is_some());
        flier
    };
    let on_the_localizer = |mut flier: Flier| {
        tune(&mut flier, LOCALIZER_KHZ);
        choose(&mut flier, NavSource::Vloc(0));
        flier.fly(0.1);
        flier
    };
    for mut flier in [
        far_ahead(),
        on_the_localizer(far_ahead()),
        on_the_localizer(on_course()),
    ] {
        let source = flier.suite.nav.source;
        let before = flown_to(&flier);
        press(&mut flier, &[AfcsKey::Autopilot, AfcsKey::TakeoffGoAround]);
        assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::GoAround));
        assert_eq!(flown_to(&flier), before);
        assert_eq!(flier.suite.nav.source, source);
    }
}
/// A receiver without a signal says nothing of an approach. A range is as good a source as a
/// localizer.
#[test]
fn going_around_flies_the_missed_approach_only_with_a_source_that_is_received() {
    let dead: fn(&mut Flier) = |flier| flier.fault = |sensed| sensed.nav = [None, None];
    let untuned: fn(&mut Flier) = |flier| tune(flier, 113_000);
    let range: fn(&mut Flier) = |flier| tune(flier, crate::demo::VOR_KHZ);
    for (what, source, missed) in [
        ("a dead receiver", dead, false),
        ("no station on the frequency", untuned, false),
        ("a range", range, true),
    ] {
        let mut flier = inbound();
        approach_from_afar(&mut flier);
        until_vertical(&mut flier, 1_500.0, Vertical::Glideslope);
        source(&mut flier);
        flier.fly(0.1);
        assert!(matches!(flier.suite.nav.source, NavSource::Vloc(0)));
        let before = flown_to(&flier);
        press(&mut flier, &[AfcsKey::TakeoffGoAround]);
        assert_eq!(
            flier.suite.afcs.lateral(),
            Some(Lateral::GoAround),
            "{what}"
        );
        assert_eq!(flown_to(&flier), before, "{what}");
        let is_over = |f: &Flier| is_missed(f) || f.suite.fms.is_suspended();
        assert!(flier.fly_until(600.0, is_over), "{what}");
        assert_eq!(is_missed(&flier), missed, "{what}");
    }
}

/// The director goes around whether the navigator flies its missed approach or refuses.
#[test]
fn a_navigator_that_refuses_the_missed_approach_does_not_keep_the_director_from_going_around() {
    for refuses in [None, Some(Refusal::UnitFailed)] {
        let mut flier = by_radio();
        let before = flown_to(&flier);
        let mut units = StandIn::navigator_answering(refuses);
        let key = Command::Afcs(AfcsKey::TakeoffGoAround);
        let done = flier.suite.command_with(key, &flier.world, &mut units);
        assert_eq!((done, &units.asks[..]), (Ok(()), &["change"][..]));
        assert_eq!(flier.suite.afcs.vertical(), Some(Vertical::GoAround));
        assert_eq!(flown_to(&flier), before);
        assert_eq!(flier.suite.fms.goes_missed(), refuses.is_none());
    }
}
