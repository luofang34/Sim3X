//! Phase stability when entering and flying a holding pattern at the final approach fix.

use alloc::borrow::ToOwned;
use alloc::vec::Vec;

use crate::aircraft::{GlideControl, Navigators, OwnProcedures};
use crate::command::Command;
use crate::demo::{Flier, World};
use crate::navdata::FixRole;
use crate::suite::afcs::AfcsKey;
use crate::suite::fms::PlanCommand;

use super::{at_navigator, plan};

fn bounces_apr_term_apr(seen: &[&'static str]) -> bool {
    seen.windows(3)
        .any(|w| w[0] != "TERM" && w[1] == "TERM" && w[2] != "TERM")
}

/// Phase must not bounce APR -> TERM -> APR during a holding pattern at the final approach fix
/// (for either stepped or even scaling).
#[test]
fn phase_does_not_flicker_during_hold_at_final_fix() {
    for (key, internal, tas_kt, wind) in [
        ("I09X", false, 100.0, [0.0, 0.0]),
        ("R09X", false, 100.0, [0.0, 0.0]),
        ("R09X", false, 70.0, [0.0, 15.0]),
        ("R09X", false, 100.0, [15.0, 15.0]),
        ("R09X", true, 100.0, [0.0, 0.0]),
        ("I09X", true, 100.0, [0.0, 0.0]),
        ("R09X", false, 100.0, [-15.0, 0.0]),
    ] {
        let mut flier = Flier::at(309.0, 18.0, 140.0);
        if internal {
            let mut aircraft = crate::aircraft::c172s("N12345");
            aircraft.navigators = Navigators {
                external: false,
                own_procedures: OwnProcedures::All,
                emergency_glide: GlideControl::None,
            };
            flier.suite = crate::suite::Suite::new(aircraft);
            flier.fly(1.0);
        }
        flier.world = World::coded();
        flier.altitude_ft = 2_000.0;
        flier.tas_kt = tas_kt;
        flier.wind = wind;
        let load = PlanCommand::Load {
            airport: "KTST".to_owned(),
            key: key.to_owned(),
            transition: Some("ASIDE".to_owned()),
            activate: true,
        };
        flier
            .ask(if internal {
                plan(load)
            } else {
                at_navigator(load)
            })
            .unwrap();
        flier.ask(Command::Afcs(AfcsKey::Approach)).unwrap();
        let mut seen_phases: Vec<&'static str> = Vec::new();
        for _ in 0..15_000 {
            flier.fly(0.1);
            let phase = flier.suite.fms.phase_name();
            if seen_phases.last().copied() != Some(phase) {
                seen_phases.push(phase);
            }
            if flier.suite.fms.past_final_fix() {
                break;
            }
        }
        assert!(
            !bounces_apr_term_apr(&seen_phases),
            "{key} internal={internal} tas={tas_kt} wind={wind:?}: {seen_phases:?}"
        );
    }
}

/// When the leg entering a course-reversal hold at the final approach fix is itself marked
/// `Final` (and shares the fix with the hold), phase must stay `TERM` through entry instead of
/// flashing `APR -> TERM -> APR`.
#[test]
fn phase_does_not_flash_approach_before_entering_hold_at_final_fix() {
    for (bearing, nm, hdg, activate_leg, manual_hold) in [
        (295.0, 14.0, 115.0, None, false),
        (270.0, 10.0, 90.0, Some(1), false),
        (270.0, 10.0, 90.0, Some(2), true),
        (309.0, 18.0, 140.0, None, true),
    ] {
        let mut flier = Flier::at(bearing, nm, hdg);
        let mut world = World::coded();
        let proc = world
            .procedures
            .iter_mut()
            .find(|p| p.head.key == "I09X")
            .unwrap();
        proc.ways[0].1[1].leg.role = FixRole::Final;
        if manual_hold {
            let mut hm = proc.ways[0].1[6].leg.clone();
            hm.role = FixRole::Final;
            proc.ways[0].1[2].leg = hm;
        }
        flier.world = world;
        flier.altitude_ft = 2_000.0;
        let load = PlanCommand::Load {
            airport: "KTST".to_owned(),
            key: "I09X".to_owned(),
            transition: Some("ASIDE".to_owned()),
            activate: activate_leg.is_none(),
        };
        flier.ask(at_navigator(load)).unwrap();
        if let Some(leg_idx) = activate_leg {
            flier
                .ask(at_navigator(PlanCommand::ActivateLeg(leg_idx)))
                .unwrap();
        }
        flier.ask(Command::Afcs(AfcsKey::Approach)).unwrap();
        let mut seen_phases: Vec<&'static str> = Vec::new();
        for _ in 0..8_000 {
            flier.fly(0.1);
            let phase = flier.suite.fms.phase_name();
            if seen_phases.last().copied() != Some(phase) {
                seen_phases.push(phase);
            }
            if flier.suite.fms.past_final_fix() {
                break;
            }
        }
        assert!(
            !bounces_apr_term_apr(&seen_phases),
            "I09X ({bearing}, {nm}, {hdg}) leg={activate_leg:?} hm={manual_hold}: {seen_phases:?}"
        );
    }
}
