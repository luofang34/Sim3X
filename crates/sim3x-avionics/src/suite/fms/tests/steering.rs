//! Which navigator steers: every state against every event, and the same in flight.

use super::{eastbound, idents, insert_airport};
use crate::aircraft::{GlideControl, Navigators, OwnProcedures};
use crate::command::{Command, NavCommand};
use crate::demo::{Flier, STEP_S, point};
use crate::navdata::{AltitudeLimit, FixRole, PointKind};
use crate::refusal::{PlanRefusal, Refusal};
use crate::sensed::{GpsFix, NavigatorLink, Sensed};
use crate::suite::fms::Health::{Lost, Returning, Working};
use crate::suite::fms::PlanSource::{Internal as Own, Navigator as Theirs};
use crate::suite::fms::Steering::{self, External, Internal, Reverted};
use crate::suite::fms::{CdiScale, FlightPhase, LegKind, NavigatorCommand, PlanCommand, PlanEdit};
use crate::suite::nav::NavSource;
use alloc::borrow::ToOwned;
use alloc::boxed::Box;

/// What fails, done to what the sensors give.
type Failure = fn(&mut Sensed);

const TOLD: &str = "Using internal GPS flight plan for navigation";

pub(super) fn plan(command: PlanCommand) -> Command {
    Command::Plan(command)
}

pub(in crate::suite) fn at_navigator(command: PlanCommand) -> Command {
    Command::Navigator(NavigatorCommand::Plan(command))
}

pub(super) fn silent(sensed: &mut Sensed) {
    sensed.navigator.link = NavigatorLink::Silent;
}

fn told(flier: &Flier, text: &str) -> bool {
    let mut messages = flier.suite.alerts.messages.iter();
    messages.any(|message| message.text == text)
}

/// Loads the approach from the west, flown from its first fix when `activate`.
fn approach(activate: bool) -> PlanCommand {
    PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: Some("ALPHA".to_owned()),
        activate,
    }
}

#[test]
fn health_goes_through_every_state() {
    let table = [
        (Working, true, Working),
        (Working, false, Lost),
        (Lost, false, Lost),
        (Lost, true, Returning(10.0)),
        (Returning(9.0), true, Returning(9.0)),
        (Returning(9.0), false, Lost),
        (Returning(5.0), true, Working),
        // The display's clock has begun anew.
        (Returning(40.0), true, Returning(10.0)),
    ];
    for (before, followed, after) in table {
        assert_eq!(before.next(followed, 10.0), after, "{before:?} {followed}");
    }
}

#[test]
fn the_pilot_chooses_whatever_works() {
    let refused = Err(PlanRefusal::NavigatorLost);
    let fitted = |external| Navigators {
        external,
        own_procedures: OwnProcedures::None,
        emergency_glide: GlideControl::None,
    };
    for state in [External, Internal, Reverted] {
        for (health, external) in [
            (Working, Ok(External)),
            (Returning(0.0), Ok(External)),
            (Lost, refused),
        ] {
            for (fitted, external) in [(fitted(true), external), (fitted(false), refused)] {
                let own = state.choose(Own, health, fitted);
                assert_eq!(own, Ok(Internal), "{state:?}");
                let theirs = state.choose(Theirs, health, fitted);
                assert_eq!(theirs, external, "{state:?}");
            }
        }
    }
    let first = |chosen, external| Steering::first(chosen, fitted(external));
    assert_eq!(
        (first(Theirs, true), first(Own, true)),
        (External, Internal)
    );
    assert_eq!(
        (first(Theirs, false), first(Own, false)),
        (Internal, Internal)
    );
}

#[test]
fn a_failure_reverts_and_a_recovery_gives_the_lead_back() {
    for went_on in [false, true] {
        let back = if went_on { Internal } else { External };
        let table = [
            (External, Working, External),
            (External, Returning(0.0), External),
            (External, Lost, Reverted),
            (Internal, Working, Internal),
            (Internal, Returning(0.0), Internal),
            (Internal, Lost, Internal),
            (Reverted, Working, back),
            (Reverted, Returning(0.0), Reverted),
            (Reverted, Lost, Reverted),
        ];
        for (before, health, after) in table {
            let next = before.follow(health, went_on);
            assert_eq!(next, after, "{before:?} {health:?} {went_on}");
        }
    }
    assert_eq!(
        [External, Internal, Reverted].map(super::super::Steering::source),
        [Theirs, Own, Own]
    );
}

#[test]
fn the_display_takes_over_from_a_navigator_that_fails() {
    let lines = [
        "Not receiving external GPS 1 RS-232 Aviation data",
        "Not receiving data on ARINC 429 channel 1",
        "ARINC 429 receiver error",
    ];
    let failures: [(Failure, [bool; 3]); 4] = [
        (silent, [true, true, false]),
        (
            |sensed| sensed.navigator.link = NavigatorLink::PlanLost,
            [true, false, false],
        ),
        (
            |sensed| sensed.navigator.unreadable = true,
            [false, false, true],
        ),
        (|sensed| sensed.navigator.fix = None, [false; 3]),
    ];
    for (failure, expected) in failures {
        let mut flier = eastbound();
        let before = flier.suite.fms.guidance.unwrap();
        flier.navigator = failure;
        flier.fly(0.1);
        let fms = &flier.suite.fms;
        assert_eq!((fms.steering, fms.source), (Reverted, Own));
        // The same leg is flown on.
        assert_eq!(fms.active_index(), Some(1));
        let now = fms.guidance.unwrap();
        assert!((now.shown_deg - before.shown_deg).abs() < 0.1);
        assert!((now.across_nm.unwrap() - before.across_nm.unwrap()).abs() < 0.01);
        assert!(told(&flier, TOLD));
        assert_eq!(lines.map(|line| told(&flier, line)), expected);
        // The failed one cannot be chosen, and the crew hears why.
        let refused = flier.ask(plan(PlanCommand::Source(Theirs)));
        assert_eq!(refused, Err(Refusal::Plan(PlanRefusal::NavigatorLost)));
        assert_eq!(flier.suite.fms.steering, Reverted);
        // It has to work for a while before it steers again.
        flier.navigator = |_| {};
        flier.fly(4.0);
        assert_eq!(flier.suite.fms.steering, Reverted);
        flier.fly(2.0);
        assert_eq!(flier.suite.fms.steering, External);
        flier.fly(40.0);
        assert!(!told(&flier, TOLD));
    }
}

#[test]
fn a_failure_of_both_receivers_is_no_reason_to_revert() {
    let mut flier = eastbound();
    flier.gps = false;
    flier.fly(1.0);
    let fms = &flier.suite.fms;
    assert_eq!((fms.steering, fms.guidance), (External, None));
}

#[test]
fn a_failure_while_the_displays_own_plan_is_chosen_changes_nothing() {
    let mut flier = eastbound();
    flier.send(plan(PlanCommand::Source(Own)));
    flier.navigator = silent;
    flier.fly(1.0);
    assert_eq!(flier.suite.fms.steering, Internal);
    assert!(told(&flier, TOLD));
    let refused = flier.ask(plan(PlanCommand::Source(Theirs)));
    assert_eq!(refused, Err(Refusal::Plan(PlanRefusal::NavigatorLost)));
    flier.navigator = |_| {};
    flier.fly(10.0);
    assert_eq!(flier.suite.fms.steering, Internal);
    assert_eq!(flier.ask(plan(PlanCommand::Source(Theirs))), Ok(()));
    assert_eq!(flier.suite.fms.steering, External);
}

#[test]
fn a_pilot_who_went_on_alone_keeps_the_lead() {
    let direct = PlanCommand::DirectTo(Box::new(point("KTST", PointKind::Airport, 0.0, 0.0)), None);
    let own_ways = [
        // A leg is never shared.
        (true, PlanCommand::ActivateLeg(2), Internal),
        (true, direct, Internal),
        // A changed plan is, unless the pilot does not want it.
        (true, PlanCommand::Edit(PlanEdit::Remove(2)), External),
        (false, PlanCommand::Edit(PlanEdit::Remove(2)), Internal),
    ];
    for (crossfill, way, expected) in own_ways {
        let mut flier = eastbound();
        flier.send(plan(PlanCommand::Crossfill(crossfill)));
        flier.navigator = silent;
        flier.fly(0.1);
        assert_eq!(flier.ask(plan(way.clone())), Ok(()));
        let flown = flier.suite.fms.own.leg.clone();
        flier.navigator = |_| {};
        flier.fly(6.0);
        let fms = &flier.suite.fms;
        assert_eq!(fms.steering, expected, "{way:?}");
        assert_eq!(
            fms.leg.as_ref().unwrap().to.point(),
            flown.unwrap().to.point()
        );
    }
}

#[test]
fn a_navigator_without_power_goes_on_where_the_aircraft_is_by_then() {
    let mut flier = eastbound();
    flier.navigator = silent;
    assert!(flier.fly_until(300.0, |f| f.suite.fms.active_index() == Some(2)));
    let theirs = &flier.suite.fms.navigator;
    assert_eq!(
        (theirs.flown.active_index(), theirs.is_on()),
        (Some(1), false)
    );
    let refused = flier.ask(at_navigator(PlanCommand::Clear));
    assert_eq!(refused, Err(Refusal::Plan(PlanRefusal::NavigatorOff)));
    flier.navigator = |_| {};
    flier.fly(6.0);
    let fms = &flier.suite.fms;
    assert_eq!((fms.steering, fms.active_index()), (External, Some(2)));
}

#[test]
fn a_procedure_becomes_a_row_of_waypoints_in_the_displays_plan() {
    for reverts in [false, true] {
        let mut flier = Flier::at(270.0, 24.0, 90.0);
        insert_airport(&mut flier);
        flier.send(plan(approach(true)));
        flier.send(plan(PlanCommand::VectorsToFinal));
        let low = PlanEdit::Limit(0, Some(AltitudeLimit::At(2_000.0)));
        flier.send(plan(PlanCommand::Edit(low)));
        flier.fly(0.5);
        let theirs = flier.suite.fms.navigator.flown.clone();
        assert!(theirs.approach().is_some());
        assert!(theirs.plan.legs.iter().any(|p| p.limit().is_some()));
        if reverts {
            flier.navigator = silent;
        } else {
            flier.send(plan(PlanCommand::Source(Own)));
        }
        flier.fly(0.1);
        let fms = &flier.suite.fms;
        let places = |points: &[super::super::PlanLeg]| -> alloc::vec::Vec<_> {
            points.iter().map(|p| p.point().unwrap().clone()).collect()
        };
        assert_eq!(places(&fms.own.plan.legs), places(&theirs.plan.legs));
        assert!(fms.own.plan.legs.iter().all(|p| p.limit().is_none()
            && p.role() == FixRole::Enroute
            && p.origin == super::super::PointOrigin::Pilot));
        assert_eq!((fms.approach(), fms.final_path), (None, None));
        let leg = fms.leg.as_ref().unwrap();
        let end = theirs.active_index().unwrap();
        assert_eq!(
            (leg.kind, leg.from),
            (LegKind::Plan(end), theirs.leg.unwrap().from)
        );
        // The navigator has kept its approach for the way back.
        flier.navigator = |_| {};
        flier.fly(6.0);
        flier.send(plan(PlanCommand::Source(Theirs)));
        assert!(flier.suite.fms.approach().is_some());
    }
}

#[test]
fn nothing_is_flown_after_a_failure_that_was_not_flown_before() {
    let mut flier = eastbound();
    // The display has a plan of its own, and the navigator has none.
    flier.send(plan(PlanCommand::Crossfill(false)));
    flier.send(plan(PlanCommand::Source(Own)));
    flier.send(plan(PlanCommand::Source(Theirs)));
    flier.send(plan(PlanCommand::Clear));
    let chosen = {
        let mut flier = flier.suite.clone();
        let world = crate::demo::World::default();
        flier
            .command(plan(PlanCommand::Source(Own)), &world)
            .unwrap();
        flier.fms.leg.clone()
    };
    assert!(chosen.is_some(), "the pilot goes back to a plan");
    flier.navigator = silent;
    flier.fly(1.0);
    let fms = &flier.suite.fms;
    assert_eq!(fms.steering, Reverted);
    assert_eq!((fms.leg.as_ref(), fms.guidance), (None, None));
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL"]);
}

/// More than a minute before the final fix nothing is settled: what is lost there comes back
/// (navigator's guide, "Flying the LPV Approach").
#[test]
fn a_position_nobody_vouches_for_takes_the_glidepath() {
    let mut flier = Flier::at(270.0, 10.0, 90.0);
    flier.altitude_ft = 3_200.0;
    flier.ask(plan(approach(false))).unwrap();
    flier.ask(plan(PlanCommand::VectorsToFinal)).unwrap();
    flier.fly(1.0);
    assert!(flier.suite.fms.glidepath.is_some());
    let faults: [fn(&mut GpsFix); 2] = [
        |fix| fix.integrity_lost = true,
        // From three satellites there is no altitude to come down by.
        |fix| (fix.altitude_ft, fix.vertical_fpm) = (None, None),
    ];
    for (n, fault) in faults.into_iter().enumerate() {
        let mut sensed = flier.suite.sensed.clone();
        sensed.gps.iter_mut().for_each(fault);
        sensed.navigator.fix.iter_mut().for_each(fault);
        flier.suite.step(sensed, STEP_S, &flier.world);
        let fms = &flier.suite.fms;
        assert!(fms.glidepath.is_none(), "{n}");
        // The navigator still steers: its display says what is the matter.
        assert!(fms.guidance.is_some() && fms.steering == External, "{n}");
        flier.fly(1.0);
        assert!(flier.suite.fms.glidepath.is_some(), "{n}");
    }
}

#[test]
fn a_flight_deck_may_have_one_navigator_that_flies_approaches() {
    let mut flier = Flier::at(270.0, 34.0, 90.0);
    let mut aircraft = crate::aircraft::c172s("N12345");
    aircraft.navigators = Navigators {
        external: false,
        own_procedures: OwnProcedures::All,
        emergency_glide: GlideControl::None,
    };
    flier.suite = crate::suite::Suite::new(aircraft);
    flier.fly(1.0);
    assert_eq!(flier.suite.fms.steering, Internal);
    let other = flier.ask(plan(PlanCommand::Source(Theirs)));
    assert_eq!(other, Err(PlanRefusal::NavigatorLost.into()));
    flier.ask(plan(approach(true))).unwrap();
    flier.fly(1.0);
    assert_eq!(flier.suite.fms.source, Own);
    assert!(flier.suite.fms.approach_active());
    flier.ask(plan(PlanCommand::Clear)).unwrap();
    flier.ask(plan(approach(false))).unwrap();
}

#[test]
fn the_navigator_lends_its_position() {
    let mut flier = eastbound();
    let told = |flier: &Flier| told(flier, "Using external GPS position data");
    assert!(!told(&flier));
    flier.navigator = |sensed| sensed.gps = None;
    flier.fly(1.0);
    assert!(told(&flier));
    let suite = &flier.suite;
    let given = suite.sensed.gps.unwrap().at;
    assert!(given.distance_nm(flier.at) < 0.01);
    assert_eq!(suite.fms.steering, External);
    assert!(suite.fms.guidance.is_some());
    // It lends none it does not have, nor over a broken line.
    flier.navigator = |sensed| {
        sensed.gps = None;
        sensed.navigator.link = NavigatorLink::PlanLost;
    };
    flier.fly(1.0);
    assert!(flier.suite.sensed.gps.is_none() && !flier.suite.fms.navigator.lends_position);
}

#[test]
fn the_navigator_chooses_its_scale_and_the_pilot_that_of_the_display() {
    let mut flier = eastbound();
    let fixed = plan(PlanCommand::Scale(CdiScale::Fixed(FlightPhase::Approach)));
    let refused = Err(Refusal::Plan(PlanRefusal::NavigatorScale));
    assert_eq!(flier.ask(fixed.clone()), refused);
    let width = |flier: &Flier| flier.suite.fms.guidance.unwrap().full_scale_nm;
    let automatic = width(&flier);
    flier.send(plan(PlanCommand::Source(Own)));
    assert_eq!(flier.ask(fixed), Ok(()));
    flier.fly(0.1);
    assert!((width(&flier) - 0.25).abs() < 1e-9);
    flier.send(plan(PlanCommand::Source(Theirs)));
    flier.fly(0.1);
    assert!((width(&flier) - automatic).abs() < 1e-9);
}

#[test]
fn the_director_lets_go_when_the_pilot_changes_the_navigator_and_not_when_it_fails() {
    use crate::suite::afcs::{AfcsKey, Lateral};
    let mut flier = eastbound();
    flier.send(Command::Afcs(AfcsKey::Navigation));
    flier.fly(5.0);
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Gps));
    flier.navigator = silent;
    flier.fly(1.0);
    assert_eq!(flier.suite.fms.steering, Reverted);
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Gps));
    flier.navigator = |_| {};
    flier.fly(8.0);
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Gps));
    flier.send(plan(PlanCommand::Source(Own)));
    flier.fly(0.1);
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Roll));
    // Along a station nothing of it is followed.
    flier.send(Command::Afcs(AfcsKey::Heading));
    flier.send(Command::Nav(NavCommand::Source(NavSource::Vloc(1))));
    flier.send(plan(PlanCommand::Source(Theirs)));
    flier.fly(0.1);
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Heading));
}
