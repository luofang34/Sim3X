//! Item 1: Real AIRAC 2613 navigation database loading, manifest precedence, Bay Area & Delaware
//! coverage, SF Class B airspace, DOF obstacles, and Edition effective/expiry dates.

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::legs::Path;
use sim3x_avionics::navdata::{
    AirspaceClass, AirwayLevel, ApproachGuidance, FixRole, NavDb, PointKind, ProcedureKind,
};
use sim3x_navdata::Sim3xNavDb;

use crate::{db, navdata_dir};

const KSFO: LatLon = LatLon::new(37.619, -122.375);
const KILG: LatLon = LatLon::new(39.679, -75.607);

#[test]
fn real_airac_2613_manifest_precedence_and_editions() {
    let Some(dir) = navdata_dir() else {
        tracing::info!("skipping: AIRAC 2613 navdata not present");
        return;
    };
    let Some(db) = db() else { return };
    let preferred = dir.join("flightbag_nasr_manifest.json");
    let legacy = dir.join("manifest.json");
    assert!(preferred.is_file(), "missing flightbag_nasr_manifest.json");
    assert!(legacy.is_file(), "missing manifest.json");
    let pref_json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&preferred).unwrap()).unwrap();
    assert_eq!(pref_json["airac_code"].as_str(), Some("2613"));
    assert_eq!(pref_json["effective_date"].as_str(), Some("2026-12-24"));
    assert_eq!(pref_json["expires_date"].as_str(), Some("2027-01-21"));

    let editions = db.editions();
    for ed in &editions {
        tracing::info!(
            holds = ?ed.holds,
            coverage = %ed.coverage,
            cycle = %ed.cycle,
            effective = %ed.effective,
            expires = %ed.expires,
            "edition"
        );
    }
    let nav_editions: Vec<_> = editions.iter().filter(|e| !e.cycle.is_empty()).collect();
    assert!(
        nav_editions.len() >= 5,
        "expected >= 5 cycled editions, got {}",
        nav_editions.len()
    );
    let in_cycle_s = 1_798_653_600.0;
    let after_cycle_s = 1_800_900_000.0;
    for ed in &nav_editions {
        assert_eq!(ed.cycle, "2613", "unexpected cycle on {}", ed.coverage);
        assert_eq!(ed.expires, "21-JAN-2027", "bad expiry on {}", ed.coverage);
        assert!(!ed.expired(in_cycle_s), "{} expired in cycle", ed.coverage);
        assert!(
            ed.expired(after_cycle_s),
            "{} live past expiry",
            ed.coverage
        );
    }
}

#[test]
fn real_airac_2613_bay_area_and_delaware_coverage() {
    let Some(db) = db() else {
        tracing::info!("skipping: AIRAC 2613 navdata not present");
        return;
    };
    check_airports_and_vors(db);
    check_airways_airspace_and_obstacles(db);
    for ident in ["KSJC", "KOAK", "KSFO", "KILG"] {
        summarize_legs(db, ident);
    }
}

fn check_airports_and_vors(db: &Sim3xNavDb) {
    for ident in ["KSFO", "KOAK", "KSJC", "KHAF", "KILG", "KDOV"] {
        let Some(airport) = db.airport(ident) else {
            assert!(db.airport(ident).is_some(), "{ident} missing");
            continue;
        };
        assert!(!airport.runways.is_empty(), "{ident} has no runways");
        assert!(!airport.frequencies.is_empty(), "{ident} has no freqs");
        let procs = db.procedures(ident);
        let iaps = procs
            .iter()
            .filter(|h| h.kind == ProcedureKind::Approach)
            .count();
        tracing::info!(
            ident,
            rwys = airport.runways.len(),
            freqs = airport.frequencies.len(),
            procs = procs.len(),
            iaps,
            "airport coverage"
        );
        if ident == "KDOV" {
            assert_eq!(iaps, 0, "KDOV expected 0 civil IAPs in FAACIFP18");
        } else if ident != "KHAF" {
            assert!(iaps > 0, "{ident} expected civil IAPs");
        }
    }
    for (ident, near) in [
        ("SFO", KSFO),
        ("OSI", KSFO),
        ("OAK", KSFO),
        ("SJC", KSFO),
        ("DQO", KILG),
    ] {
        let found = db.nearest(PointKind::Vor, near, 25);
        assert!(
            found.iter().any(|p| p.ident == ident),
            "VOR {ident} not found near {near:?}"
        );
    }
}

fn check_airways_airspace_and_obstacles(db: &Sim3xNavDb) {
    let bay_legs = db.airway_legs(KSFO, 40.0, AirwayLevel::Low, 200);
    let de_legs = db.airway_legs(KILG, 40.0, AirwayLevel::Low, 200);
    assert!(!bay_legs.is_empty(), "expected low airways around KSFO");
    assert!(!de_legs.is_empty(), "expected low airways around KILG");

    let sfo_spaces = db.airspaces(KSFO, 25.0);
    let class_b: Vec<_> = sfo_spaces
        .iter()
        .filter(|a| a.class == AirspaceClass::B)
        .collect();
    assert!(class_b.len() >= 3, "expected SF Class B shelves");
    assert!(
        class_b.iter().any(|a| a.floor_ft == 0.0),
        "expected SF Class B surface core"
    );

    let bay_obs = db.obstacles(KSFO, 20.0);
    let de_obs = db.obstacles(KILG, 20.0);
    tracing::info!(
        class_b = class_b.len(),
        sfo_obs = bay_obs.len(),
        ilg_obs = de_obs.len(),
        "airspace and obstacles"
    );
    assert!(!bay_obs.is_empty(), "expected DOF obstacles around KSFO");
    assert!(!de_obs.is_empty(), "expected DOF obstacles around KILG");
}

fn summarize_legs(db: &Sim3xNavDb, ident: &str) {
    let (mut rf, mut hf, mut hm, mut course) = (0_usize, 0_usize, 0_usize, 0_usize);
    let (mut ils, mut lpv) = (0_usize, 0_usize);
    for head in db.procedures(ident) {
        ils = ils.wrapping_add(usize::from(head.guidance == ApproachGuidance::Ils));
        lpv = lpv.wrapping_add(usize::from(head.guidance == ApproachGuidance::Lpv));
        let transitions: Vec<Option<&str>> = head
            .transitions
            .iter()
            .map(|t| Some(t.as_str()))
            .chain([None])
            .collect();
        for tr in transitions {
            for leg in db.procedure(ident, &head.key, tr) {
                match leg.leg.path() {
                    Path::Arc { .. } => rf = rf.wrapping_add(1),
                    Path::Hold { .. } if leg.leg.role == FixRole::Missed => {
                        hm = hm.wrapping_add(1);
                    }
                    Path::Hold { .. } => hf = hf.wrapping_add(1),
                    Path::Course { .. } => course = course.wrapping_add(1),
                    _ => {}
                }
            }
        }
    }
    tracing::info!(ident, ils, lpv, rf, hf, hm, course, "procedure leg counts");
}
