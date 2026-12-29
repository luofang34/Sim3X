//! Navigation without a position: navigator's guide, "Dead Reckoning".

use super::steering::at_navigator;
use super::{eastbound, insert};
use crate::demo::{FIELD, Flier};
use crate::navdata::PointKind;
use crate::suite::fms::{PlanCommand, PlanEdit, Reckoned, Steering, enroute_s};
use alloc::boxed::Box;

fn lose(flier: &mut Flier, is_lost: bool) {
    assert!(flier.failures.switch("navigator-position", is_lost));
    flier.fly(0.1);
}

fn reckoned(flier: &Flier) -> Option<Reckoned> {
    flier.suite.fms.navigator.advice.reckoned
}

/// As the guidance of the plan has it, for whoever works out a time beside it.
#[test]
fn a_way_takes_no_time_for_an_aircraft_that_is_hardly_under_way() {
    let times = [0.0, 15.0, 15.1, 120.0].map(|kt| enroute_s(6.0, kt));
    let [None, None, Some(slow), Some(fast)] = times else {
        panic!("{times:?}");
    };
    assert!((slow - 6.0 / 15.1 * 3_600.0).abs() < 1e-9);
    assert!((fast - 180.0).abs() < 1e-9);
}

#[test]
fn it_goes_on_as_the_aircraft_flew() {
    let mut flier = eastbound();
    assert_eq!(reckoned(&flier), None);
    lose(&mut flier, true);
    flier.fly(60.0);
    let there = reckoned(&flier).unwrap();
    assert!(there.at.distance_nm(flier.at) < 0.1, "{there:?}");
    let bravo = flier.suite.fms.navigator.flown.plan.legs[1]
        .place()
        .unwrap();
    let to_nm = there.distance_nm.unwrap();
    assert!((to_nm - flier.at.distance_nm(bravo)).abs() < 0.1, "{to_nm}");
    assert!((there.bearing_deg.unwrap() - 90.0).abs() < 1.0);
    // Nobody else is told: the display guides by its own receiver.
    let fms = &flier.suite.fms;
    assert_eq!(fms.navigator.flown.guidance, None);
    assert_eq!(fms.steering, Steering::Reverted);
    // It is not steered to: a turn of the aircraft is not known of.
    flier.heading_true = 180.0;
    flier.fly(120.0);
    assert!(reckoned(&flier).unwrap().at.distance_nm(flier.at) > 2.0);
    lose(&mut flier, false);
    assert_eq!(reckoned(&flier), None);
    assert!(flier.suite.fms.navigator.flown.guidance.is_some());
}

/// With the airport as the end of the plan its terminal area begins thirty-one miles before it.
#[test]
fn it_ends_before_the_terminal_area_and_does_not_begin_in_one() {
    let mut flier = eastbound();
    let airport = crate::demo::point("KTST", PointKind::Airport, 0.0, 0.0);
    let insert = PlanEdit::Insert(usize::MAX, Box::new(airport));
    flier.ask(at_navigator(PlanCommand::Edit(insert))).unwrap();
    lose(&mut flier, true);
    assert!(reckoned(&flier).is_some());
    assert!(flier.fly_until(120.0, |f| reckoned(f).is_none()));
    let out_nm = flier.at.distance_nm(FIELD);
    assert!((out_nm - 31.0).abs() < 0.2, "{out_nm}");
    // It would be outside again, but there has been no position since.
    flier
        .ask(at_navigator(PlanCommand::Edit(PlanEdit::Remove(3))))
        .unwrap();
    flier.fly(1.0);
    assert_eq!(reckoned(&flier), None);
    lose(&mut flier, false);
    lose(&mut flier, true);
    assert!(reckoned(&flier).is_some());
}

#[test]
fn nothing_is_reckoned_without_a_plan_or_without_power() {
    let mut flier = Flier::at(270.0, 80.0, 90.0);
    flier.fly(0.1);
    lose(&mut flier, true);
    assert_eq!(reckoned(&flier), None);
    let mut flier = eastbound();
    insert(&mut flier, "DELTA", 270.0, 10.0);
    lose(&mut flier, true);
    assert!(reckoned(&flier).is_some());
    assert!(flier.failures.switch("navigator", true));
    flier.fly(0.1);
    assert_eq!(reckoned(&flier), None);
}
