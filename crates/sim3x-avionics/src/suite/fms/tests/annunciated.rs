//! Navigator's guide, table "Phase of Flight Annunciations".

use super::insert;
use super::steering::{at_navigator, plan};
use crate::demo::{FIELD, Flier};
use crate::navdata::FixRole;
use crate::suite::fms::{FlightPhase, PlanCommand, PlanSource};
use alloc::borrow::ToOwned;

#[test]
fn far_from_every_airport_the_flight_is_oceanic() {
    for (out_nm, phase, label) in [
        (260.0, FlightPhase::Oceanic, "OCN"),
        (190.0, FlightPhase::Enroute, "ENR"),
    ] {
        let mut flier = Flier::at(270.0, out_nm, 90.0);
        insert(&mut flier, "ALPHA", 270.0, out_nm + 1.0);
        insert(&mut flier, "BRAVO", 270.0, 150.0);
        flier.fly(10.0);
        let fms = &flier.suite.fms;
        let guidance = fms.guidance.unwrap();
        assert_eq!(guidance.phase, phase);
        assert_eq!(fms.phase_label(), label);
        assert!((guidance.full_scale_nm - 2.0).abs() < 1e-9);
        // The display's own receiver knows of no oceans.
        flier.send(plan(PlanCommand::Source(PlanSource::Internal)));
        flier.fly(1.0);
        assert_eq!(flier.suite.fms.phase_label(), "ENR");
    }
}

#[test]
fn too_low_before_the_final_fix_is_told_until_there() {
    let mut flier = Flier::at(270.0, 8.0, 90.0);
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: None,
        activate: false,
    };
    flier.ask(at_navigator(load)).unwrap();
    let legs = &flier.suite.fms.plan.legs;
    let index = legs.iter().position(|leg| leg.role() == FixRole::Final);
    let at_fix = legs[index.unwrap()].place().unwrap();
    let to_final = PlanCommand::ActivateLeg(index.unwrap());
    flier.ask(at_navigator(to_final)).unwrap();
    let path = flier.suite.fms.final_path.unwrap();
    let path_ft = path.height_ft(path.out_nm(at_fix)).unwrap();
    let mut is_told = |to_go_nm: f64, below_ft: f64| {
        flier.at = at_fix.moved(270.0, to_go_nm);
        flier.altitude_ft = path_ft - below_ft;
        flier.fly(1.0);
        flier.suite.fms.navigator.advice.low_altitude
    };
    assert!(!is_told(1.5, 0.0));
    assert!(!is_told(1.4, 150.0));
    assert!(is_told(1.3, 180.0));
    // Before the approach is annunciated and behind the fix nothing is told.
    assert!(!is_told(4.0, 180.0));
    assert!(!is_told(-0.5, 180.0));
    assert!(FIELD.distance_nm(at_fix) > 2.0);
}
