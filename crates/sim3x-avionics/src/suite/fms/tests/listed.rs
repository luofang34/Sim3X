//! The figures beside the legs of a plan in a list, and the names of its legs.

use alloc::vec;
use alloc::vec::Vec;

use super::eastbound;
use crate::demo::World;
use crate::navdata::NavDb;
use crate::suite::fms::{FlightPlan, ListedLeg, leg_name};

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
