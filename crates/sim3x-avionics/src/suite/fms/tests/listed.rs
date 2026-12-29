//! The figures beside the legs of a plan in a list, and the names of its legs.

use alloc::vec;
use alloc::vec::Vec;

use super::drawn::at;
use super::eastbound;
use super::legs::published;
use crate::demo::World;
use crate::legs::{Code, Given};
use crate::navdata::{FixRole, NavDb};
use crate::suite::fms::{FlightPlan, ListedLeg, leg_end, leg_name, leg_role};

/// The aircraft is on its way from ALPHA to BRAVO, four miles before that, and CHARL lies ten
/// miles behind.
#[test]
fn the_figures_count_from_the_aircraft_and_a_flown_leg_has_none() {
    let flier = eastbound();
    let [flown, active, next] = flier.suite.fms.listed(&[])[..] else {
        panic!("there are three legs");
    };
    assert_eq!(flown, ListedLeg::default());
    let near = |value: Option<f64>, expected: f64| (value.unwrap() - expected).abs() < 0.2;
    assert!(
        near(active.nm, 4.0) && near(active.total_nm, 4.0),
        "{active:?}"
    );
    assert!(near(next.nm, 10.0) && near(next.total_nm, 14.0), "{next:?}");
    let [_, from, to] = flier.suite.fms.plan.points().collect::<Vec<_>>()[..] else {
        panic!("each ends at a point");
    };
    let true_deg = from.at.course_deg(to.at);
    assert!((next.course_deg.unwrap() - true_deg).abs() < 1e-6);
}

#[test]
fn a_plan_that_nobody_flies_counts_from_its_beginning() {
    let flier = eastbound();
    let total: Vec<_> = flier
        .suite
        .fms
        .plan
        .listed()
        .iter()
        .map(|leg| leg.total_nm)
        .collect();
    let [None, Some(second), Some(third)] = total[..] else {
        panic!("there is no way to the first point: {total:?}");
    };
    assert!((second - 5.0).abs() < 0.1 && (third - 15.0).abs() < 0.1);
}

#[test]
fn nobody_knows_how_far_it_is_behind_a_leg_that_cannot_be_flown() {
    let flier = eastbound();
    let listed = flier.suite.fms.listed(&[1]);
    assert_eq!(listed[1], ListedLeg::default());
    assert_eq!(listed[2].total_nm, None);
    assert!(listed[2].nm.is_some());
}

/// The coded missed approach ends in a hold, which the data call a part of it as its other legs.
#[test]
fn the_last_leg_of_a_missed_approach_is_its_hold() {
    let world = World::coded();
    let heads = world.procedures("KTST");
    let head = heads.iter().find(|head| head.title == "RNAV Y 09").unwrap();
    let legs: Vec<_> = world.procedure("KTST", &head.key, None);
    let behind = |nth: usize| legs.get(nth + 1).map(|next| &next.leg);
    let roles = legs.iter().enumerate();
    let roles: Vec<_> = roles
        .map(|(nth, leg)| leg_role(&leg.leg, behind(nth)))
        .collect();
    let missed = legs
        .iter()
        .position(|leg| leg.leg.role.is_missed())
        .unwrap();
    let (hold, before) = roles[missed..].split_last().unwrap();
    assert_eq!(*hold, FixRole::MissedHold);
    assert!(
        before.iter().all(|role| *role == FixRole::Missed),
        "{roles:?}"
    );
    assert_eq!(roles[missed - 1], FixRole::MissedApproachPoint);
}

/// With its heading or its course beside it, a leg is called by what ends it alone.
#[test]
fn what_ends_a_leg_is_told_without_its_heading() {
    let leg = |code, altitude_ft| {
        let given = Given {
            course_deg: Some(90.0),
            altitude_ft,
            ..Given::default()
        };
        published(code, "FIXED", at(270.0, 5.0), given)
    };
    let next = leg(Code::If, None);
    let climb = Some(4_551.0);
    for (code, altitude_ft, name, end) in [
        (Code::Va, climb, "HDG 101\u{b0}", "4551FT"),
        (Code::Ca, climb, "4551FT", "4551FT"),
        (Code::Vi, None, "HDG 101\u{b0}", "HDG 101\u{b0}"),
        (Code::Ci, None, "CRS 101\u{b0}", "CRS 101\u{b0}"),
        (Code::Vm, None, "HDG 101\u{b0}", "Vectors"),
        (Code::Fm, None, "MANSEQ", "Vectors"),
        (Code::Cf, None, "FIXED", "FIXED"),
    ] {
        let leg = leg(code, altitude_ft);
        assert_eq!(leg_name(leg.leg(), -11.0), name, "{code:?}");
        assert_eq!(leg_end(&leg, Some(&next), -11.0), end, "{code:?}");
    }
    assert_eq!(leg_end(&leg(Code::Vm, None), None, -11.0), "MANSEQ");
}

/// A leg of a procedure that ends at no fix is called by what is flown until it ends.
#[test]
fn a_leg_without_a_fix_is_called_by_what_ends_it() {
    let world = World::coded();
    let mut names = Vec::new();
    for head in world.procedures("KTST") {
        for leg in world.procedure("KTST", &head.key, None) {
            if leg.point.is_none() {
                names.push(leg_name(&leg.leg, -11.0));
            }
        }
    }
    assert!(!names.is_empty());
    for name in &names {
        let is_known = ["HDG ", "CRS ", "MANSEQ", "R-", "D"]
            .iter()
            .any(|head| name.starts_with(head));
        assert!(
            is_known || name.ends_with("FT") || name.ends_with("NM"),
            "{name}"
        );
    }
    assert_eq!(FlightPlan::default().listed(), vec![]);
}
