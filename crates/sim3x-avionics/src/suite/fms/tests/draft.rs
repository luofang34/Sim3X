//! A plan that the crew changes on a map.

use super::*;
use crate::earth::LatLon;
use crate::refusal::PlanRefusal;
use crate::suite::fms::PlanDraft;

mod tried;

/// A plan of three waypoints along the parallel of the airport.
fn begun() -> PlanDraft {
    PlanDraft::of(eastbound().suite.fms.plan.clone())
}

fn named(draft: &PlanDraft) -> Vec<&str> {
    draft.plan().legs.iter().map(|leg| leg.ident()).collect()
}

fn fix(ident: &str) -> crate::navdata::NavPoint {
    point(ident, PointKind::Fix, 0.0, 9.0)
}

#[test]
fn waypoints_go_into_the_leg_that_was_taken_one_behind_the_other() {
    let world = World::default();
    let (mut draft, before) = (begun(), begun());
    let old = named(&before);
    let [first, rest @ ..] = &old[..] else {
        panic!("{old:?}");
    };
    draft.take_leg(Some(1));
    draft.insert(fix("ONE"), &world).unwrap();
    draft.insert(fix("TWO"), &world).unwrap();
    assert_eq!(named(&draft), [&[*first, "ONE", "TWO"], rest].concat());
    assert_eq!(draft.edits().len(), 2);
    draft.take_leg(None);
    draft.insert(fix("LAST"), &world).unwrap();
    assert_eq!(named(&draft).last(), Some(&"LAST"));
}

#[test]
fn a_waypoint_stands_on_both_sides_of_its_place() {
    let mut draft = begun();
    let ends = |draft: &PlanDraft, index: usize| {
        let leg = &draft.plan().legs[index];
        leg.point().unwrap().clone()
    };
    let last = draft.plan().legs.len() - 1;
    assert!(draft.stands(&ends(&draft, last)));
    assert!(!draft.stands(&ends(&draft, 0)));
    draft.take_leg(Some(1));
    assert!(draft.stands(&ends(&draft, 0)) && draft.stands(&ends(&draft, 1)));
    assert!(!draft.stands(&fix("ONE")));
}

#[test]
fn a_change_that_cannot_be_leaves_all_as_it_was() {
    let world = World::default();
    let mut draft = begun();
    // A waypoint behind itself would be only one.
    let mut there_and_back = ["THERE", "BACK"].into_iter().cycle().take(400);
    let full = there_and_back.find_map(|name| draft.insert(fix(name), &world).err());
    assert_eq!(full, Some(PlanRefusal::PlanFull.into()));
    let kept = draft.clone();
    draft.insert(fix("MORE"), &world).unwrap_err();
    assert_eq!(draft, kept);
    let begun = begun().plan().legs.len();
    assert_eq!(draft.edits().len() + begun, draft.plan().legs.len());
}

#[test]
fn the_leg_near_a_place_is_the_nearest_of_those_that_are_not_too_far() {
    let draft = begun();
    let plan = draft.plan();
    let place = |index: usize| plan.legs[index].place().unwrap();
    let near = |at: LatLon, within_nm: f64| {
        plan.leg_near(|from, to| {
            let nm = at.about(from, from.course_deg(to)).across_nm.abs();
            let beyond = at.distance_nm(from).min(at.distance_nm(to));
            let is_beside = beyond < from.distance_nm(to);
            Some(nm).filter(|nm| is_beside && *nm < within_nm)
        })
    };
    for index in 1..plan.legs.len() {
        let [from, to] = [index - 1, index].map(place);
        let middle = from.moved(from.course_deg(to), from.distance_nm(to) / 2.0);
        let beside = middle.moved(0.0, 0.5);
        assert_eq!(near(beside, 1.0), Some(index));
        assert_eq!(near(beside, 0.3), None);
    }
}
