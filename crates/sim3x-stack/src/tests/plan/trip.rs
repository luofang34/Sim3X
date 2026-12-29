//! What the navigator is told for the planning of a trip (190-01004-03 Rev. P, sec. 14.4).

use std::vec;

use sim3x_avionics::suite::safe::SafeAltitudes;
use sim3x_navigator::{StretchFacts, StretchSide, StretchTouch, UtilityKey, UtilityTouch};

use super::*;
use crate::plan::stretch::way;

const DAY_S: f64 = 86_400.0;
/// The 25th of December 2026, twelve hours and forty minutes in.
const NOW_S: f64 = 1_798_202_400.0;

impl Planning {
    /// On the page for a trip.
    fn tripping(idents: &[&str]) -> Self {
        let mut planning = Self::with(idents);
        planning.bench.told.navigator.clock_utc_s = Some(NOW_S);
        planning.touch(Touch::Back);
        planning.touch(Touch::Home(HomeKey::Utilities));
        planning.touch(Touch::Utility(UtilityTouch::Key(UtilityKey::TripPlan)));
        planning
    }

    fn choose_trip(&mut self, touch: StretchTouch) {
        self.touch(Touch::Utility(UtilityTouch::Stretch(touch)));
    }

    fn trip(&self) -> StretchFacts {
        self.bench.told.navigator.plan.unwrap().stretch.unwrap()
    }

    fn clears_ft(&self) -> Option<f64> {
        self.trip().safe.map(|height| height.get())
    }

    /// The places over which the stretch leads.
    fn way(&self) -> Vec<LatLon> {
        way(&self.trip(), &self.bench.suite)
    }

    /// The height that clears the ground along these places.
    fn clear_over(&self, way: &[LatLon]) -> Option<f64> {
        let legs = way.windows(2);
        let heights: Option<Vec<f64>> = legs
            .map(|leg| SafeAltitudes::from(leg[0], Some(leg[1]), &self.world).route_ft)
            .collect();
        heights?.into_iter().reduce(f64::max)
    }

    fn places(&self, idents: &[&str]) -> Vec<LatLon> {
        let named = |ident: &&str| self.world.named(ident, self.at()).remove(0).at;
        idents.iter().map(named).collect()
    }
}

/// The highest over all legs, from the aircraft on.
#[test]
fn the_height_clears_the_ground_along_every_leg_of_the_plan() {
    let mut planning = Planning::tripping(&["BRAVO", "ALPHA", "KTST", "TSV"]);
    let ways = planning.places(&["BRAVO", "ALPHA", "KTST", "TSV"]);
    let first = planning.clear_over(&ways[..2]);
    assert_eq!(planning.clears_ft(), first, "between two places");
    planning.choose_trip(StretchTouch::Mode);
    let whole = [planning.at(), ways[1], ways[2], ways[3]];
    assert_eq!(planning.clears_ft(), planning.clear_over(&whole));
    planning.touch(Touch::Utility(UtilityTouch::Compute));
    for _ in 0..3 {
        planning.choose_trip(StretchTouch::Behind);
    }
    let last = planning.clear_over(&ways[2..]);
    assert_eq!(planning.clears_ft(), last);
    assert_ne!(
        last,
        planning.clear_over(&whole),
        "the test sees no difference"
    );
    // From the aircraft to a place.
    planning.touch(Touch::Back);
    planning.choose_trip(StretchTouch::Mode);
    planning.choose_trip(StretchTouch::Here);
    let here = [planning.at(), ways[1]];
    assert_eq!(planning.clears_ft(), planning.clear_over(&here));
}

/// The one that is not known could be the highest, wherever it stands in the plan.
#[test]
fn one_leg_without_a_height_leaves_the_plan_without() {
    let mut planning = Planning::tripping(&["BRAVO", "ALPHA", "KTST", "TSV"]);
    planning.choose_trip(StretchTouch::Mode);
    assert!(planning.clears_ft().is_some());
    let beyond = point("BEYND", PointKind::Fix, 180.0, 900.0);
    let add = PlanCommand::Edit(PlanEdit::Insert(4, beyond.into()));
    planning.display(add).unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.clears_ft(), None, "the last leg has none");
    let mut planning = Planning::tripping(&["BRAVO", "ALPHA", "KTST", "TSV"]);
    planning.world.grid.retain(|([_, west], _)| *west != -77);
    planning.choose_trip(StretchTouch::Mode);
    assert_eq!(planning.clears_ft(), None, "the first leg has none");
    planning.touch(Touch::Utility(UtilityTouch::Compute));
    for _ in 0..3 {
        planning.choose_trip(StretchTouch::Behind);
    }
    assert!(planning.clears_ft().is_some());
}

#[test]
fn a_leg_that_was_flown_has_no_height_any_more() {
    let mut planning = Planning::tripping(&["BRAVO", "ALPHA", "KTST"]);
    planning.choose_trip(StretchTouch::Mode);
    planning.touch(Touch::Utility(UtilityTouch::Compute));
    planning.choose_trip(StretchTouch::Behind);
    assert!(planning.clears_ft().is_some());
    planning.display(PlanCommand::ActivateLeg(2)).unwrap();
    planning.step();
    planning.step();
    let told = planning.trip();
    assert_eq!((told.distance, told.safe), (None, None));
}

/// What was flown already does not count, nor what is flown only when the aircraft does not land.
#[test]
fn the_way_goes_from_the_aircraft_to_the_runway() {
    let mut planning = Planning::tripping(&["BRAVO", "ALPHA", "KTST"]);
    let ways = planning.places(&["ALPHA", "KTST"]);
    planning.choose_trip(StretchTouch::Mode);
    assert_eq!(planning.way(), [planning.at(), ways[0], ways[1]]);
    planning.display(PlanCommand::ActivateLeg(2)).unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.way(), [planning.at(), ways[1]]);
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "R09".into(),
        transition: None,
        activate: false,
    };
    planning.display(load).unwrap();
    planning.step();
    planning.step();
    let idents = planning.idents();
    let runway = idents.iter().position(|ident| *ident == "RW09").unwrap();
    assert!(runway + 1 < idents.len(), "nothing lies behind it");
    let legs = &planning.flown().plan.legs;
    assert_eq!(planning.way().last().copied(), legs[runway].place());
}

/// Looking them up is much work, so that they are kept as long as the way is the same.
#[test]
fn the_ground_is_looked_up_once_for_a_way() {
    let mut planning = Planning::tripping(&["BRAVO", "ALPHA", "KTST"]);
    let before = planning.clears_ft().unwrap();
    for (_, altitude_ft) in &mut planning.world.grid {
        *altitude_ft += 1_000.0;
    }
    planning.step();
    assert_eq!(planning.clears_ft(), Some(before));
    planning.choose_trip(StretchTouch::Here);
    planning.choose_trip(StretchTouch::Here);
    assert_eq!(planning.clears_ft(), Some(before + 1_000.0));
}

/// The way as far as it was known is the same, and yet it is another.
#[test]
fn one_waypoint_more_has_the_ground_looked_up_again() {
    let mut planning = Planning::tripping(&["BRAVO", "ALPHA"]);
    planning.choose_trip(StretchTouch::Mode);
    let before = planning.clears_ft().unwrap();
    for (_, altitude_ft) in &mut planning.world.grid {
        *altitude_ft += 1_000.0;
    }
    let field = planning.world.named("KTST", planning.at()).remove(0);
    let add = PlanCommand::Edit(PlanEdit::Insert(2, field.into()));
    planning.display(add).unwrap();
    planning.step();
    planning.step();
    assert!(planning.clears_ft().unwrap() >= before + 1_000.0);
}

#[test]
fn a_leg_has_a_track_and_the_whole_plan_has_none() {
    let mut planning = Planning::tripping(&["BRAVO", "ALPHA", "KTST"]);
    let track = |planning: &Planning| planning.trip().track.map(|track| track.get());
    let ways = planning.places(&["BRAVO", "ALPHA", "KTST"]);
    let is_near =
        |track: Option<f64>, deg: f64| track.is_some_and(|track| wrap_180(track - deg).abs() < 0.5);
    assert!(is_near(track(&planning), ways[0].course_deg(ways[1])));
    planning.choose_trip(StretchTouch::Mode);
    assert_eq!(track(&planning), None);
    planning.touch(Touch::Utility(UtilityTouch::Compute));
    planning.choose_trip(StretchTouch::Behind);
    planning.choose_trip(StretchTouch::Behind);
    assert!(is_near(track(&planning), ways[1].course_deg(ways[2])));
}

/// The sun of the day on the page, wherever the trip ends: noon there lies between the two times.
#[test]
fn the_sun_is_that_of_the_end_of_the_trip() {
    let mut planning = Planning::tripping(&["BRAVO", "KTST"]);
    let day = planning.bench.stack.navigator().unwrap().trip_day();
    let days = f64::from(day.unwrap().since_1970());
    let far = |ident: &str, lat_deg: f64, lon_deg: f64| {
        let mut far = point(ident, PointKind::Fix, 0.0, 0.0);
        far.at = LatLon { lat_deg, lon_deg };
        far
    };
    planning.world.more = vec![far("EASTN", 35.0, 170.0), far("NORTH", 89.0, 10.0)];
    for (ident, lon_deg) in [("KTST", -75.5), ("EASTN", 170.0)] {
        type_end(&mut planning, ident);
        let sun = planning.trip().sun.unwrap();
        assert_eq!(Some(sun.day), day);
        let [rises, sets] = [sun.rises, sun.sets].map(|at| at.get());
        assert!(rises < sets && sets - rises < DAY_S, "{ident}");
        let noon_s = (days + 0.5) * DAY_S - lon_deg * 240.0;
        let middle_s = f64::midpoint(rises, sets);
        assert!((middle_s - noon_s).abs() < 1_200.0, "{ident} {middle_s}");
    }
    // There it neither rises nor sets.
    type_end(&mut planning, "NORTH");
    assert_eq!(planning.trip().sun, None);
}

/// The crew types an identifier for the end of the trip.
fn type_end(planning: &mut Planning, ident: &str) {
    planning.choose_trip(StretchTouch::End(StretchSide::To));
    for sign in ident.chars() {
        planning.touch(Touch::Sign(sign));
    }
    planning.touch(Touch::Enter);
}

/// Fuel needs neither, and the databases are not asked in vain.
#[test]
fn the_ground_and_the_sun_are_told_for_a_trip_alone() {
    let mut planning = Planning::tripping(&["BRAVO", "KTST"]);
    assert!(planning.trip().safe.is_some() && planning.trip().sun.is_some());
    planning.touch(Touch::Back);
    let key = UtilityTouch::Key(UtilityKey::FuelPlan);
    planning.touch(Touch::Utility(key));
    let told = planning.trip();
    assert!(told.distance.is_some());
    assert_eq!((told.safe, told.sun), (None, None));
}
