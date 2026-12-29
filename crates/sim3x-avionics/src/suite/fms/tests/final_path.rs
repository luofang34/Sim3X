//! The way down of approaches of every kind.

use alloc::borrow::ToOwned;
use alloc::vec;
use alloc::vec::Vec;

use libm::tan;

use crate::command::Command;
use crate::demo::{FIELD, FIELD_FT, Flier, Procedure, STEP_S, World, point};
use crate::navdata::{
    AltitudeLimit, ApproachGuidance, FixRole, NavDb, PathPoint, PointKind, ProcedureHead,
    ProcedureKind, ProcedureLeg,
};
use crate::suite::fms::{FinalPath, PlanCommand};
use crate::suite::nav::VerticalKind;

/// Feet in a nautical mile.
const MILE_FT: f64 = 6_076.115;

/// The leg to a missed approach point `nm` before the middle of the airport, which has the
/// altitude `ft` and a way down of `deg`.
fn to_the_point(nm: f64, ft: f64, deg: Option<f64>) -> ProcedureLeg {
    let fix = point("YIKRU", PointKind::Fix, 270.0, nm);
    let mut to = ProcedureLeg::to(fix, FixRole::MissedApproachPoint);
    to.leg.altitude = Some(AltitudeLimit::At(ft));
    to.leg.angle_deg = deg.map(|deg| -deg);
    to
}

/// The legs of an approach whose last one before the missed approach is `last`.
fn legs(last: ProcedureLeg) -> Vec<ProcedureLeg> {
    let mut legs = World::default().procedure("KTST", "R09", None);
    let was = legs.iter().position(|leg| leg.leg.role == last.leg.role);
    legs[was.unwrap()] = last;
    legs
}

/// Four miles before the airport on an approach to `runway` by `guidance`, `legs` long.
fn on(guidance: ApproachGuidance, runway: Option<&str>, legs: Vec<ProcedureLeg>) -> Flier {
    in_world(World::default(), guidance, runway, legs)
}

fn in_world(
    world: World,
    guidance: ApproachGuidance,
    runway: Option<&str>,
    legs: Vec<ProcedureLeg>,
) -> Flier {
    let mut flier = Flier::at(270.0, 4.0, 90.0);
    flier.world = world;
    flier.world.procedures = vec![Procedure {
        airport: "KTST".to_owned(),
        head: ProcedureHead {
            key: "R09-Z".to_owned(),
            title: "RNAV Z 09".to_owned(),
            kind: ProcedureKind::Approach,
            runway: runway.map(ToOwned::to_owned),
            guidance,
            also: Vec::new(),
            transitions: Vec::new(),
        },
        ways: vec![(None, legs)],
    }];
    flier.altitude_ft = 2_000.0;
    flier.send(Command::Plan(PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09-Z".to_owned(),
        transition: None,
        activate: false,
    }));
    flier.send(Command::Plan(PlanCommand::ActivateLeg(2)));
    flier.fly(0.2);
    flier
}

/// The height `nm` before a place at `ft`, `deg` above it.
fn up(ft: f64, deg: f64, nm: f64) -> f64 {
    ft + nm * MILE_FT * tan(deg.to_radians())
}

/// The needle of the glidepath, with the aircraft `nm` before the airport at `ft`.
fn needle(flier: &mut Flier, nm: f64, ft: f64) -> Option<f64> {
    (flier.at, flier.altitude_ft, flier.vs_fpm) = (FIELD.moved(270.0, nm), ft, 0.0);
    flier.fly(STEP_S);
    let vdi = flier.suite.nav.vdi?;
    vdi.up.filter(|_| vdi.kind == VerticalKind::Glidepath)
}

#[test]
fn the_way_down_leads_through_the_fix_of_its_leg() {
    use ApproachGuidance::{LnavPlusV, LnavVnav, LpPlusV};
    // The missed approach point lies a mile and a half before the runway, and one approach
    // leads to none.
    for (guidance, runway) in [
        (LnavVnav, Some("09")),
        (LnavPlusV, Some("09")),
        (LpPlusV, Some("09")),
        (LnavPlusV, None),
    ] {
        let mut flier = on(
            guidance,
            runway,
            legs(to_the_point(2.0, 1_191.0, Some(3.76))),
        );
        let path = flier.suite.fms.final_path.unwrap();
        let end = FIELD.moved(270.0, if runway.is_some() { 0.5 } else { 2.0 });
        assert!(path.end.distance_nm(end) < 0.001, "{guidance:?} {runway:?}");
        // At the final approach fix, two miles before the point, and just before it.
        for nm in [6.4, 4.0, 2.05] {
            let on_path = up(1_191.0, 3.76, nm - 2.0);
            let shown = needle(&mut flier, nm, on_path).unwrap();
            assert!(shown.abs() < 0.01, "{guidance:?} {runway:?} {nm}: {shown}");
            assert!(needle(&mut flier, nm, on_path - 300.0).unwrap() > 0.4);
        }
    }
}

#[test]
fn without_a_published_angle_there_is_no_way_down() {
    use ApproachGuidance::{LnavPlusV, LnavVnav};
    for guidance in [LnavPlusV, LnavVnav] {
        let mut flier = on(guidance, Some("09"), legs(to_the_point(0.5, 100.0, None)));
        let path = flier.suite.fms.final_path.unwrap();
        assert_eq!((path.descent, path.height_ft(1.0)), (None, None));
        assert!((path.course_deg - 90.0).abs() < 0.1, "{}", path.course_deg);
        assert_eq!(needle(&mut flier, 4.0, 1_000.0), None, "{guidance:?}");
        assert!(flier.suite.nav.cdi.right.is_some());
        let index = flier.suite.fms.active_index().unwrap();
        assert_eq!(flier.suite.fms.published_ft(index, flier.at), None);
    }
}

/// A path point at the threshold of the runway.
fn path_point(elevation_ft: f64) -> PathPoint {
    PathPoint {
        threshold: FIELD.moved(270.0, 0.5),
        elevation_ft,
        beyond: FIELD.moved(90.0, 0.7),
        crossing_ft: 42.0,
        angle_deg: Some(3.1),
        half_width_ft: 350.2,
    }
}

fn path(guidance: ApproachGuidance, record: Option<PathPoint>) -> FinalPath {
    let airport = World::default().airport("KTST").unwrap();
    let legs = legs(to_the_point(0.5, FIELD_FT + 50.0, Some(3.0)));
    let runway = airport.runways[0].ends.iter().find(|end| end.ident == "09");
    FinalPath::of(guidance, &legs, runway, record.as_ref()).unwrap()
}

#[test]
fn an_lpv_approach_is_flown_down_the_path_of_its_path_point() {
    let record = path_point(FIELD_FT);
    let of = |guidance, record| {
        let descent = path(guidance, record).descent.unwrap();
        (descent.altitude_ft, descent.angle_deg)
    };
    let near = |(ft, deg): (f64, f64), to: (f64, f64)| {
        assert!(
            (ft - to.0).abs() < 0.5 && deg.to_bits() == to.1.to_bits(),
            "{ft} {deg}"
        );
    };
    near(
        of(ApproachGuidance::Lpv, Some(record)),
        (FIELD_FT + 42.0, 3.1),
    );
    near(of(ApproachGuidance::Lpv, None), (FIELD_FT + 50.0, 3.0));
    near(
        of(ApproachGuidance::LpPlusV, Some(record)),
        (FIELD_FT + 50.0, 3.0),
    );
    // Seen from 305 metres behind the second place, 1.2 miles behind the threshold.
    let width = path(ApproachGuidance::Lpv, Some(record)).width.unwrap();
    assert!((width.at_end_ft - 350.2).abs() < 1e-9 && (width.opens_deg - 2.418).abs() < 0.002);
}

/// Its path is 8 feet lower over the threshold than that of the legs, and steeper.
#[test]
fn an_lpv_approach_shows_no_deviation_on_the_path_of_its_path_point() {
    let point = path_point(FIELD_FT);
    let world = World {
        path_points: vec![("R09-Z".to_owned(), point)],
        ..World::default()
    };
    let legs = legs(to_the_point(0.5, FIELD_FT + 50.0, Some(3.0)));
    let mut flier = in_world(world, ApproachGuidance::Lpv, Some("09"), legs);
    let over_the_threshold = FIELD_FT + 42.0;
    // At the final approach fix, two miles before the threshold, and just before it.
    for nm in [6.4, 2.5, 0.52] {
        let on_path = up(over_the_threshold, 3.1, nm - 0.5);
        let shown = needle(&mut flier, nm, on_path).unwrap();
        assert!(shown.abs() < 0.01, "{nm}: {shown}");
        let on_the_legs = up(FIELD_FT + 50.0, 3.0, nm - 0.5);
        let shown = needle(&mut flier, nm, on_the_legs).unwrap();
        assert!(shown.abs() > 0.05, "{nm}: {shown}");
    }
}

#[test]
fn a_damaged_path_point_gives_way_to_the_legs() {
    let published = path(ApproachGuidance::Lpv, None);
    for (off_ft, is_sound) in [(-41.0, true), (57.0, true), (59.0, false), (-900.0, false)] {
        let read = path(ApproachGuidance::Lpv, Some(path_point(FIELD_FT + off_ft)));
        assert_eq!(read != published, is_sound, "{off_ft}");
    }
}
