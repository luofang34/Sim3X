//! From where the height is counted that is called on the way down.

use super::heard;
use crate::command::Command;
use crate::demo::{FIELD, FIELD_FT, Flier, point};
use crate::navdata::PointKind;
use crate::suite::alerts::Sound;
use crate::suite::fms::{PlanCommand, PlanEdit};
use alloc::borrow::ToOwned;
use alloc::boxed::Box;

/// The airport is held to lie so much higher than its runway, feet.
const HIGHER_FT: f64 = 200.0;

/// On the way in four miles west of an airport that is entered by hand as higher than its
/// runway, with the approach `key` in the plan.
fn coming_down(key: Option<&str>) -> Flier {
    let mut flier = Flier::at(270.0, 4.5, 90.0);
    let mut airport = point("KTST", PointKind::Airport, 0.0, 0.0);
    airport.elevation_ft = Some(FIELD_FT + HIGHER_FT);
    let insert = PlanEdit::Insert(0, Box::new(airport));
    flier.send(Command::Plan(PlanCommand::Edit(insert)));
    if let Some(key) = key {
        flier.send(Command::Plan(PlanCommand::Load {
            airport: "KTST".to_owned(),
            key: key.to_owned(),
            transition: None,
            activate: false,
        }));
    }
    flier.altitude_ft = FIELD_FT + 1_000.0;
    flier.fly(0.1);
    flier.hands = Some([0.0, -4.0]);
    flier
}

/// How high above the runway five hundred feet are called.
fn called_at(flier: &mut Flier) -> Option<f64> {
    let called = |f: &Flier| heard(f, Sound::FiveHundred) > 0;
    let is_called = flier.fly_until(60.0, called);
    is_called.then_some(flier.altitude_ft - FIELD_FT)
}

#[test]
fn five_hundred_is_called_above_the_runway_of_the_approach() {
    for (key, above_ft) in [(None, 500.0 + HIGHER_FT), (Some("R09"), 500.0)] {
        let mut flier = coming_down(key);
        let called_at = called_at(&mut flier).unwrap();
        assert!((above_ft - 20.0..=above_ft).contains(&called_at), "{key:?}");
    }
}

/// The approach stays in the plan, but the aircraft lands elsewhere.
#[test]
fn direct_to_another_airport_its_own_height_counts() {
    let mut flier = coming_down(Some("R09"));
    let mut other = point("KOTH", PointKind::Airport, 180.0, 1.0);
    other.elevation_ft = Some(FIELD_FT + HIGHER_FT);
    let direct = PlanCommand::DirectTo(Box::new(other), None);
    flier.send(Command::Plan(direct));
    assert!(flier.at.distance_nm(FIELD) < 5.0);
    let called_at = called_at(&mut flier).unwrap();
    let above_ft = 500.0 + HIGHER_FT;
    assert!((above_ft - 20.0..=above_ft).contains(&called_at));
}
