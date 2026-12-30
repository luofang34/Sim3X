//! A satellite approach whose level of service is lost: navigator's guide, "Flying the LPV
//! Approach" and "Flying the LP Approach".

use super::steering::at_navigator;
use crate::aircraft::{GlideControl, Navigators, OwnProcedures};
use crate::command::Command;
use crate::demo::{FIELD, Flier, Procedure, World};
use crate::navdata::ApproachGuidance;
use crate::sensed::Sensed;
use crate::suite::Suite;
use crate::suite::fms::{NavigatorCommand, NavigatorMessage, PlanCommand, PlanSource};
use alloc::borrow::ToOwned;

/// The final fix lies so far west of the airport, nautical miles.
const FINAL_NM: f64 = 6.5;

fn uncorrected(sensed: &mut Sensed) {
    sensed.gps.iter_mut().for_each(|fix| fix.augmented = false);
}

fn no_altitude(sensed: &mut Sensed) {
    sensed.gps.iter_mut().for_each(|fix| fix.altitude_ft = None);
}

fn unbounded(sensed: &mut Sensed) {
    let fixes = sensed.gps.iter_mut();
    fixes.for_each(|fix| fix.integrity_lost = true);
}

/// On vectors to the final course of the approach `key`, `before_nm` before the final fix.
fn inbound(mut flier: Flier, key: &str, before_nm: f64) -> Flier {
    flier.at = FIELD.moved(270.0, FINAL_NM + before_nm);
    flier.altitude_ft = 2_000.0;
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: key.to_owned(),
        transition: None,
        activate: true,
    };
    flier.ask(Command::Plan(load)).unwrap();
    flier.fly(0.2);
    flier
}

fn by_navigator(key: &str, before_nm: f64) -> Flier {
    inbound(Flier::at(270.0, 20.0, 90.0), key, before_nm)
}

/// A world whose approach from the west is published with `guidance`, under the key `MORE`.
fn with_guidance(guidance: ApproachGuidance) -> World {
    use crate::navdata::NavDb;
    let mut world = World::default();
    let mut heads = world.procedures("KTST").into_iter();
    let head = heads.find(|head| head.key == "R09").unwrap();
    let legs = world.procedure("KTST", "R09", None);
    world.procedures.push(Procedure {
        airport: "KTST".to_owned(),
        head: crate::navdata::ProcedureHead {
            key: "MORE".to_owned(),
            guidance,
            ..head
        },
        ways: [(None, legs)].into(),
    });
    world
}

fn label(flier: &Flier) -> &'static str {
    flier.suite.fms.phase_label()
}

fn tells(flier: &Flier, message: NavigatorMessage) -> bool {
    flier.suite.fms.navigator.messages.contains(&message)
}

/// The navigator's crew reads what it tells.
fn read(flier: &mut Flier) {
    let read = Command::Navigator(NavigatorCommand::ReadMessages);
    flier.ask(read).unwrap();
    flier.fly(0.1);
}

#[test]
fn what_is_lost_early_can_come_back() {
    let mut flier = by_navigator("R09", 6.0);
    assert!(flier.suite.fms.glidepath.is_some());
    flier.fault = uncorrected;
    flier.fly(5.0);
    let fms = &flier.suite.fms;
    assert!(fms.glidepath.is_none() && fms.guidance.is_some());
    assert!(fms.navigator.messages.is_empty());
    flier.fault = |_| {};
    flier.fly(1.0);
    assert!(flier.suite.fms.glidepath.is_some());
}

#[test]
fn before_the_final_fix_the_approach_goes_down_to_lateral_guidance() {
    let mut flier = by_navigator("R09", 1.0);
    assert_eq!(label(&flier), "LPV");
    flier.fault = uncorrected;
    flier.fly(0.1);
    assert!(tells(&flier, NavigatorMessage::Downgraded));
    assert!(flier.suite.fms.navigator.unread);
    assert_eq!(label(&flier), "LNAV");
    let across = |f: &Flier| f.suite.nav.cdi.right.is_some();
    assert!(across(&flier) && flier.suite.fms.glidepath.is_none());
    // It stays so, down to the runway, and only the narrowness of the course changes.
    flier.fault = |_| {};
    let past = |f: &Flier| f.suite.fms.past_final_fix();
    assert!(flier.fly_until(120.0, past));
    flier.fly(1.0);
    assert_eq!(label(&flier), "LNAV");
    assert!(across(&flier) && flier.suite.fms.glidepath.is_none());
    assert!(flier.suite.fms.glidepath_lost());
    // The next attempt has the published level again.
    let mut flier = inbound(flier, "R09", 1.0);
    flier.fly(1.0);
    assert_eq!(label(&flier), "LPV");
    assert!(!tells(&flier, NavigatorMessage::Downgraded));
}

#[test]
fn behind_the_final_fix_the_approach_ends() {
    for fault in [uncorrected as fn(&mut Sensed), unbounded] {
        let mut flier = by_navigator("R09", 0.3);
        let past = |f: &Flier| f.suite.fms.past_final_fix();
        assert!(flier.fly_until(60.0, past));
        flier.fly(1.0);
        assert!(flier.suite.fms.glidepath.is_some());
        flier.fault = fault;
        flier.fly(0.1);
        assert!(tells(&flier, NavigatorMessage::ApproachEnded));
        assert!(!flier.suite.nav.cdi.is_guided(), "the needle has its flag");
        flier.fault = |_| {};
        flier.fly(5.0);
        assert!(!flier.suite.nav.cdi.is_guided(), "it is over for good");
        read(&mut flier);
        assert!(flier.suite.nav.cdi.is_guided());
        let guidance = flier.suite.fms.guidance.unwrap();
        assert!((guidance.full_scale_nm - 1.0).abs() < 1e-9);
        assert_eq!(label(&flier), "TERM");
        assert!(flier.suite.fms.glidepath.is_none());
        // To the missed approach at the same scale.
        flier
            .ask(at_navigator(PlanCommand::MissedApproach))
            .unwrap();
        assert!(flier.fly_until(400.0, |f| f.suite.fms.on_missed()));
        flier.fly(0.1);
        let guidance = flier.suite.fms.guidance.unwrap();
        assert!((guidance.full_scale_nm - 1.0).abs() < 1e-9);
        assert!(!tells(&flier, NavigatorMessage::ApproachEnded));
    }
}

#[test]
fn an_advisory_path_that_is_lost_is_no_downgrade() {
    for (guidance, name) in [
        (ApproachGuidance::LnavPlusV, "LNAV+V"),
        (ApproachGuidance::Lnav, "LNAV"),
    ] {
        for before_nm in [1.0, 0.1] {
            let mut flier = Flier::at(270.0, 20.0, 90.0);
            flier.world = with_guidance(guidance);
            let mut flier = inbound(flier, "MORE", before_nm);
            flier.fault = uncorrected;
            flier.fly(20.0);
            let fms = &flier.suite.fms;
            assert_eq!(label(&flier), name);
            assert!(fms.glidepath.is_none() && !fms.glidepath_lost());
            assert!(fms.guidance.is_some() && fms.navigator.messages.is_empty());
        }
    }
}

/// The display's guide, "Glidepath - GPS Source": it says that there is no path any more, and
/// goes on.
#[test]
fn the_displays_own_receiver_goes_on_with_lateral_guidance() {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    let mut aircraft = crate::aircraft::c172s("N12345");
    aircraft.navigators = Navigators {
        external: false,
        own_procedures: OwnProcedures::All,
        emergency_glide: GlideControl::None,
    };
    flier.suite = Suite::new(aircraft);
    flier.fly(1.0);
    let mut flier = inbound(flier, "R09", 0.3);
    assert_eq!(flier.suite.fms.source, PlanSource::Internal);
    assert!(flier.fly_until(60.0, |f| f.suite.fms.past_final_fix()));
    flier.fault = uncorrected;
    flier.fly(1.0);
    assert_eq!(label(&flier), "LNAV");
    assert!(flier.suite.nav.cdi.is_guided() && flier.suite.fms.glidepath_lost());
}

/// Navigator's guide, "Flying the LP Approach": losing advisory vertical guidance on LP+V must
/// not downgrade or end the lateral LP approach.
#[test]
fn lp_plus_v_without_altitude_keeps_lateral_guidance_and_drops_vertical() {
    for before_nm in [1.0, 0.3] {
        let mut flier = Flier::at(270.0, 20.0, 90.0);
        flier.world = with_guidance(ApproachGuidance::LpPlusV);
        let mut flier = inbound(flier, "MORE", before_nm);
        if before_nm < 0.5 {
            assert!(flier.fly_until(60.0, |f| f.suite.fms.past_final_fix()));
            flier.fly(0.5);
        }
        assert_eq!(label(&flier), "LP+V", "before_nm={before_nm}");
        assert!(flier.suite.fms.glidepath.is_some(), "before_nm={before_nm}");
        flier.fault = no_altitude;
        flier.fly(1.0);
        let fms = &flier.suite.fms;
        assert_eq!(label(&flier), "LP+V", "before_nm={before_nm}");
        assert!(flier.suite.nav.cdi.is_guided(), "before_nm={before_nm}");
        assert!(fms.guidance.is_some(), "before_nm={before_nm}");
        assert!(fms.glidepath.is_none(), "before_nm={before_nm}");
        assert!(!fms.glidepath_lost(), "before_nm={before_nm}");
        assert!(fms.navigator.messages.is_empty(), "before_nm={before_nm}");
    }
}

#[test]
fn lpv_without_altitude_still_loses_approved_vertical_level() {
    let mut flier = by_navigator("R09", 1.0);
    assert_eq!(label(&flier), "LPV");
    flier.fault = no_altitude;
    flier.fly(0.1);
    assert!(tells(&flier, NavigatorMessage::Downgraded));
    assert_eq!(label(&flier), "LNAV");

    let mut flier = by_navigator("R09", 0.3);
    assert!(flier.fly_until(60.0, |f| f.suite.fms.past_final_fix()));
    flier.fly(0.5);
    flier.fault = no_altitude;
    flier.fly(0.1);
    assert!(tells(&flier, NavigatorMessage::ApproachEnded));
    assert!(!flier.suite.nav.cdi.is_guided());
}
