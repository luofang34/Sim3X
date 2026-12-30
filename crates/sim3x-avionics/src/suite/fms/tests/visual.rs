//! Visual approach procedures synthesized from runway geometry (190-01004-03 Rev. P, sec. 6.13).

use alloc::borrow::ToOwned;
use alloc::vec;
use alloc::vec::Vec;

use libm::tan;

use crate::aircraft::{GlideControl, Navigators, OwnProcedures};
use crate::command::Command;
use crate::demo::{FIELD, FIELD_FT, Flier, STEP_S, World};
use crate::earth::FEET_PER_NM;
use crate::navdata::{ApproachGuidance, FixRole, NavDb, Obstacle, ProcedureKind};
use crate::suite::fms::{
    PlanCommand, STRAIGHT_IN_NM, VISUAL_GPA_DEG, VISUAL_TCH_FT, visual_approaches,
    visual_vertical_limit_nm,
};
use crate::suite::nav::VerticalKind;

use super::{eastbound, idents, insert_airport};

fn load_visual(runway: &str, activate: bool) -> Command {
    Command::Plan(PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: alloc::format!("VISUAL {runway}"),
        transition: None,
        activate,
    })
}

fn glide_ft(out_nm: f64) -> f64 {
    FIELD_FT + VISUAL_TCH_FT + out_nm * tan(VISUAL_GPA_DEG.to_radians()) * FEET_PER_NM
}

fn vdi_at(flier: &mut Flier, nm_from_field: f64, altitude_ft: f64) -> Option<f64> {
    (flier.at, flier.altitude_ft, flier.vs_fpm) =
        (FIELD.moved(270.0, nm_from_field), altitude_ft, 0.0);
    flier.fly(STEP_S);
    let vdi = flier.suite.nav.vdi?;
    vdi.up.filter(|_| vdi.kind == VerticalKind::Glidepath)
}

#[test]
fn lists_visual_approaches_for_every_runway_end() {
    let world = World::default();
    let heads = visual_approaches("KTST", &world);
    let titles: Vec<_> = heads.iter().map(|h| h.title.as_str()).collect();
    assert_eq!(titles, ["VISUAL 09", "VISUAL 27"]);
    for head in &heads {
        assert_eq!(head.kind, ProcedureKind::Approach);
        assert_eq!(head.guidance, ApproachGuidance::Visual);
        assert!(head.transitions.is_empty());
        assert!(head.runway.is_some());
    }
    assert!(visual_approaches("NONE", &world).is_empty());
}

#[test]
fn visual_approach_loads_straight_in_final_and_threshold() {
    let mut flier = eastbound();
    insert_airport(&mut flier);
    flier.send(load_visual("09", false));
    assert_eq!(
        idents(&flier),
        ["ALPHA", "BRAVO", "CHARL", "KTST", "VFF09", "RW09"]
    );
    let loaded = flier.suite.fms.approach().unwrap();
    assert_eq!(loaded.guidance, ApproachGuidance::Visual);
    assert_eq!(loaded.runway.as_deref(), Some("09"));
    assert_eq!(loaded.title, "VISUAL 09");

    let threshold = FIELD.moved(270.0, 0.5);
    let legs = &flier.suite.fms.plan.legs;
    let faf = &legs[4];
    let rw = &legs[5];
    assert_eq!(faf.role(), FixRole::Final);
    assert_eq!(rw.role(), FixRole::MissedApproachPoint);
    assert!((faf.place().unwrap().distance_nm(threshold) - STRAIGHT_IN_NM).abs() < 0.01);
    assert!((faf.place().unwrap().course_deg(threshold) - 90.0).abs() < 0.1);
    assert!((faf.leg().altitude.unwrap().named_ft() - glide_ft(STRAIGHT_IN_NM)).abs() < 1.0);
    assert!((rw.leg().altitude.unwrap().named_ft() - (FIELD_FT + VISUAL_TCH_FT)).abs() < 0.1);
    assert_eq!(rw.leg().angle_deg, Some(-VISUAL_GPA_DEG));
}

#[test]
fn visual_approach_gives_lateral_and_advisory_vertical_guidance_when_clear() {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    flier.altitude_ft = glide_ft(4.5);
    flier.send(load_visual("09", true));
    let path = flier.suite.fms.final_path.unwrap();
    let descent = path.descent.unwrap();
    assert!((descent.altitude_ft - (FIELD_FT + VISUAL_TCH_FT)).abs() < 0.1);
    assert!((descent.angle_deg - VISUAL_GPA_DEG).abs() < 1e-9);
    assert!(flier.suite.fms.on_vectors());
    assert!(!flier.suite.fms.is_suspended());

    let shown = vdi_at(&mut flier, 4.5, glide_ft(4.0)).unwrap();
    assert!(shown.abs() < 0.02, "on path: {shown}");
    assert!(!flier.suite.nav.vdi.unwrap().preview);
    let low = vdi_at(&mut flier, 4.5, glide_ft(4.0) - 200.0).unwrap();
    assert!(low > 0.4, "below path: {low}");
    assert!(flier.suite.nav.cdi.right.unwrap().abs() < 0.02);
}

#[test]
fn visual_approach_suppresses_vertical_guidance_without_terrain_data() {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    flier.world.uncharted = vec![(FIELD, 5.0)];
    flier.altitude_ft = glide_ft(4.5);
    flier.send(load_visual("09", true));
    assert!(!flier.suite.fms.is_suspended());

    let path = flier.suite.fms.final_path.unwrap();
    assert_eq!(path.descent, None);
    assert_eq!(vdi_at(&mut flier, 4.5, glide_ft(4.0)), None);
    assert!(flier.suite.nav.cdi.right.is_some());
}

#[test]
fn visual_approach_suppresses_vertical_guidance_for_obstacle_within_3nm() {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    let threshold = FIELD.moved(270.0, 0.5);
    flier.world.obstacles = vec![Obstacle {
        at: threshold.moved(270.0, 2.0),
        top_msl_ft: glide_ft(2.0) + 150.0,
        height_ft: 800.0,
        lighted: true,
    }];
    flier.send(load_visual("09", true));
    assert!(!flier.suite.fms.is_suspended());

    let path = flier.suite.fms.final_path.unwrap();
    assert_eq!(path.descent, None);
    assert_eq!(flier.suite.fms.plan.legs[1].leg().angle_deg, None);
    assert_eq!(vdi_at(&mut flier, 4.5, glide_ft(4.0)), None);
    assert!(flier.suite.nav.cdi.right.is_some());
}

#[test]
fn visual_approach_shortens_vertical_limit_for_obstacle_or_terrain_beyond_3nm() {
    let mut world = World::default();
    let airport = world.airport("KTST").unwrap();
    let rw09 = &airport.runways[0].ends[0];
    let rw27 = &airport.runways[0].ends[1];

    // Clear demo terrain along runway 09 gives the full 28 NM advisory range.
    assert_eq!(visual_vertical_limit_nm(rw09, &world), Some(28.0));

    // Obstacle on the centerline 8 NM before threshold shortens vertical guidance to ~8 NM.
    world.obstacles = vec![Obstacle {
        at: rw09.threshold.moved(270.0, 8.0),
        top_msl_ft: glide_ft(8.0) + 200.0,
        height_ft: 1_000.0,
        lighted: true,
    }];
    let limit = visual_vertical_limit_nm(rw09, &world).unwrap();
    assert!((limit - 8.0).abs() < 0.05, "limit={limit}");

    // Tall obstacle abeam the centerline is ignored.
    world.obstacles = vec![Obstacle {
        at: rw09.threshold.moved(270.0, 2.0).moved(0.0, 2.0),
        top_msl_ft: 5_000.0,
        height_ft: 4_950.0,
        lighted: true,
    }];
    assert_eq!(visual_vertical_limit_nm(rw09, &world), Some(28.0));

    // Terrain ridge east of FIELD (starting 10 NM east) shortens runway 27 below 28 NM.
    world.obstacles.clear();
    world.ridge_ft = 4_000.0;
    let ridge_limit = visual_vertical_limit_nm(rw27, &world).unwrap();
    assert!(
        (9.0..=11.0).contains(&ridge_limit),
        "ridge_limit={ridge_limit}"
    );
}

#[test]
fn visual_approach_works_on_standalone_final_course_display() {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    let mut aircraft = crate::aircraft::c172s("N12345");
    aircraft.navigators = Navigators {
        external: false,
        own_procedures: OwnProcedures::FinalCourse,
        emergency_glide: GlideControl::None,
    };
    flier.suite = crate::suite::Suite::new(aircraft);
    flier.fly(1.0);
    insert_airport(&mut flier);
    flier.send(load_visual("09", true));
    assert_eq!(idents(&flier), ["VFF09", "RW09"]);
}
