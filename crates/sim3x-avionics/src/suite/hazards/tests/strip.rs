//! The ground beside the line of the track, and what stands between two places of it.

use super::super::HazardKind;
use super::terrain::{alert, down_the_glide_path};
use crate::demo::{FIELD, FIELD_FT, Flier};
use crate::earth::{AlongAcross, FEET_PER_NM, LatLon};
use crate::suite::alerts::AlertLevel;

/// Higher than the aircraft flies here.
const HIGH_FT: f64 = 3_300.0;

/// Where `at` lies about the way of an aircraft that flies [`over`] the ground.
fn on_the_way(at: LatLon) -> AlongAcross {
    at.about(FIELD.moved(270.0, 30.0), 90.0)
}

/// Far west of the airport, level and toward the east, over ground as `relief` has it.
fn over(relief: fn(LatLon) -> f64) -> Flier {
    let mut flier = Flier::at(270.0, 30.0, 90.0);
    flier.world.relief = Some(relief);
    flier.fly(1.1);
    flier
}

/// A hill with steep sides, a tenth of a mile to one `side` of the track.
fn hill(at: LatLon, side: f64) -> f64 {
    let place = on_the_way(at);
    let on_it =
        (1.1..1.3).contains(&place.along_nm) && (0.1..0.4).contains(&(place.across_nm * side));
    if on_it { HIGH_FT } else { FIELD_FT }
}

#[test]
fn a_hill_beside_the_track_warns_as_a_mast_there_does() {
    for relief in [|at| hill(at, 1.0), |at| hill(at, -1.0)] as [fn(LatLon) -> f64; 2] {
        let mut flier = over(relief);
        let found = alert(&flier).expect("an alert of the hill");
        assert_eq!(found.kind, HazardKind::Terrain);
        // Its place is on the hill, not on the line.
        let at = found.at.unwrap();
        assert!(relief(at) > FIELD_FT, "{at:?}");
        let warned = |f: &Flier| alert(f).is_some_and(|a| a.level == AlertLevel::Warning);
        assert!(flier.fly_until(30.0, warned));
        assert!(flier.fly_until(40.0, |f| alert(f).is_none()), "passed");
    }
}

/// A ridge right across the way, as thin as a rampart.
fn thin_ridge(at: LatLon) -> f64 {
    let thin = (2.0..2.05).contains(&on_the_way(at).along_nm);
    if thin { HIGH_FT } else { FIELD_FT }
}

/// The places looked at move with the aircraft. A ridge must not slip through between them, or
/// the alert would come and go and its voice begin anew.
#[test]
fn a_thin_ridge_across_the_way_is_never_lost_again() {
    let mut flier = over(thin_ridge);
    assert!(flier.fly_until(60.0, |f| alert(f).is_some()));
    let ahead = |f: &Flier| 2.05 - on_the_way(f.at).along_nm;
    let mut looks = 0;
    while ahead(&flier) > 0.0 {
        let found = alert(&flier);
        let on_it = found.and_then(|it| it.at).map(thin_ridge);
        assert_eq!(on_it, Some(HIGH_FT), "{} NM before it", ahead(&flier));
        flier.fly(1.0);
        looks += 1;
    }
    assert!(looks > 50, "{looks}");
}

/// Walls along both sides of the way, a little farther out than the way looked along reaches
/// in a minute at this speed.
fn walls(at: LatLon) -> f64 {
    let outside = on_the_way(at).across_nm.abs() > 0.25;
    if outside { HIGH_FT } else { FIELD_FT }
}

#[test]
fn walls_just_outside_the_way_are_silent() {
    let mut flier = over(walls);
    for _ in 0..60 {
        assert_eq!(alert(&flier), None);
        flier.fly(1.0);
    }
}

/// A valley that leads to the airport. Its floor is as wide as the clear way that is wanted for
/// an approach on instruments: 400 feet to each side at the runway, and 36 feet more for each
/// thousand before it. Beside that its walls rise by one foot in seven, as the ground may beside
/// a runway.
fn valley(at: LatLon) -> f64 {
    let place = at.about(FIELD, 270.0);
    let floor = 400.0 + 0.036 * place.along_nm.max(0.0) * FEET_PER_NM;
    let up = (place.across_nm.abs() * FEET_PER_NM - floor) / 7.0;
    FIELD_FT + up.clamp(0.0, 3_000.0)
}

#[test]
fn an_approach_through_a_valley_is_not_cautioned_against() {
    for kt in [90.0, 120.0] {
        let mut flier = Flier::at(270.0, 10.0, 90.0);
        flier.world.relief = Some(valley);
        flier.tas_kt = kt;
        down_the_glide_path(&mut flier, |flier| {
            let out = flier.at.distance_nm(FIELD);
            assert_eq!(alert(flier), None, "{kt} knots, {out} NM before the runway");
            flier.tas_kt = kt;
        });
    }
}

/// Heights that are not known are told of the line of the track alone: at the edge of the way
/// they would take the watch of the ground from the crew too often. What is known warns.
#[test]
fn unknown_ground_beside_the_track_is_not_told_and_hides_no_hill() {
    let mut flier = over(|at| hill(at, 1.0));
    let beside = |ahead: f64, right: f64| flier.at.moved(90.0, ahead).moved(180.0, right);
    flier.world.uncharted = alloc::vec![(beside(0.8, 0.12), 0.05), (beside(0.5, -0.12), 0.05)];
    flier.fly(1.1);
    assert!(!flier.suite.hazards.uncharted_ahead);
    assert!(alert(&flier).is_some());
}
