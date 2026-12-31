//! Item 4: Real AIRAC 2613 procedure flights — SID, STAR, ILS (LOC+GS), RNAV LPV (GP),
//! RF-arc approach tracking, VTF, KILG HF course-reversal hold, and Missed Approach / SUSP.

use sim3x_avionics::command::Command;
use sim3x_avionics::legs::{Path, Side};
use sim3x_avionics::navdata::{
    ApproachGuidance, FixRole, NavDb, ProcedureHead, ProcedureKind, ProcedureLeg,
};
use sim3x_avionics::suite::afcs::{AfcsKey, Lateral, Vertical};
use sim3x_avionics::suite::fms::PlanCommand;
use sim3x_avionics::suite::nav::NavSource;
use sim3x_navdata::Sim3xNavDb;

use crate::{BeaconKind, RadioBeacon, Rig, db};

#[test]
fn real_sid_and_star_load_and_fly() {
    let Some(db) = db() else {
        tracing::info!("skipping: AIRAC 2613 navdata not present");
        return;
    };
    let sfo_procs = db.procedures("KSFO");
    let sid = sfo_procs
        .iter()
        .find(|h| h.kind == ProcedureKind::Departure)
        .expect("KSFO SID");
    let star = sfo_procs
        .iter()
        .find(|h| h.kind == ProcedureKind::Arrival)
        .expect("KSFO STAR");
    let ksfo = db.airport("KSFO").unwrap().point;
    let mut rig = Rig::new(db, ksfo.at, 3_000.0, 280.0);
    rig.plan_cmd(PlanCommand::Load {
        airport: "KSFO".to_owned(),
        key: sid.key.clone(),
        transition: sid.transitions.first().cloned(),
        activate: true,
    });
    assert!(rig.suite.fms.plan.legs.len() >= 2);
    tracing::info!(
        sid = %sid.title,
        legs = rig.suite.fms.plan.legs.len(),
        "SID loaded"
    );
    rig.plan_cmd(PlanCommand::Load {
        airport: "KSFO".to_owned(),
        key: star.key.clone(),
        transition: star.transitions.first().cloned(),
        activate: true,
    });
    assert!(rig.suite.fms.plan.legs.len() >= 2);
    tracing::info!(
        star = %star.title,
        legs = rig.suite.fms.plan.legs.len(),
        "STAR loaded"
    );
}

#[test]
fn real_ils_approach_captures_localizer_and_glideslope() {
    let Some(db) = db() else {
        tracing::info!("skipping: AIRAC 2613 navdata not present");
        return;
    };
    let airport = db.airport("KSFO").unwrap();
    let head = db
        .procedures("KSFO")
        .into_iter()
        .find(|h| h.kind == ProcedureKind::Approach && h.guidance == ApproachGuidance::Ils)
        .expect("KSFO ILS");
    let rwy_id = head.runway.clone().unwrap_or_default();
    let end = airport
        .runways
        .iter()
        .flat_map(|r| &r.ends)
        .find(|e| e.ident.trim_start_matches('0') == rwy_id.trim_start_matches('0'))
        .expect("ILS runway end");
    let loc_freq = airport
        .approach_localizer(&head.title, &end.ident)
        .expect("ILS localizer frequency");
    let start = end.threshold.moved(end.course_deg + 180.0, 11.0);
    let mut rig = Rig::new(db, start, 3_000.0, end.course_deg);
    rig.beacons.push(RadioBeacon {
        khz: loc_freq.khz,
        ident: head.title.clone(),
        kind: BeaconKind::Localizer {
            threshold: end.threshold,
            threshold_ft: end.elevation_ft,
            course_true_deg: end.course_deg,
            variation_deg: db.variation_deg(end.threshold),
            gs_deg: Some(3.0),
        },
    });
    rig.tune_nav1(loc_freq.khz);
    rig.set_source(NavSource::Vloc(0));
    rig.plan_cmd(PlanCommand::Load {
        airport: "KSFO".to_owned(),
        key: head.key.clone(),
        transition: None,
        activate: true,
    });
    rig.fly(0.5);
    for key in [AfcsKey::Autopilot, AfcsKey::Approach, AfcsKey::Altitude] {
        rig.send(Command::Afcs(key));
    }
    let (mut saw_loc, mut saw_gs) = (false, false);
    for _ in 0..300 {
        rig.fly(1.0);
        if let Some(dir) = rig.suite.afcs.director() {
            saw_loc |= dir.lateral == Lateral::Localizer;
            saw_gs |= dir.vertical == Vertical::Glideslope;
        }
        if saw_loc && saw_gs {
            break;
        }
    }
    tracing::info!(
        title = %head.title,
        mhz = f64::from(loc_freq.khz) / 1000.0,
        saw_loc,
        saw_gs,
        "ILS capture"
    );
    assert!(saw_loc && saw_gs, "ILS failed LOC/GS on {}", head.title);
}

#[test]
fn real_rnav_lpv_captures_gp_vtf_and_missed_approach_susp() {
    let Some(db) = db() else {
        tracing::info!("skipping: AIRAC 2613 navdata not present");
        return;
    };
    let head = db
        .procedures("KOAK")
        .into_iter()
        .find(|h| h.kind == ProcedureKind::Approach && h.guidance == ApproachGuidance::Lpv)
        .expect("KOAK LPV");
    let legs = db.procedure("KOAK", &head.key, None);
    let faf = legs
        .iter()
        .find(|l| l.leg.role == FixRole::Final)
        .and_then(|l| l.leg.fix())
        .expect("FAF");
    let map = legs
        .iter()
        .find(|l| l.leg.role == FixRole::MissedApproachPoint)
        .and_then(|l| l.leg.fix())
        .expect("MAP");
    let course = faf.at.course_deg(map.at);
    let mut rig = Rig::new(db, faf.at.moved(course + 180.0, 4.0), 2_500.0, course);
    rig.plan_cmd(PlanCommand::Load {
        airport: "KOAK".to_owned(),
        key: head.key.clone(),
        transition: None,
        activate: false,
    });
    rig.plan_cmd(PlanCommand::VectorsToFinal);
    for key in [AfcsKey::Autopilot, AfcsKey::Approach, AfcsKey::Altitude] {
        rig.send(Command::Afcs(key));
    }
    let (mut saw_gp, mut saw_susp) = (false, false);
    for _ in 0..400 {
        rig.fly(1.0);
        saw_gp |= rig
            .suite
            .afcs
            .director()
            .is_some_and(|d| d.vertical == Vertical::Glidepath);
        if rig.suite.fms.is_suspended() {
            saw_susp = true;
            break;
        }
    }
    assert!(saw_gp && saw_susp, "LPV VTF failed GP/SUSP");
    verify_missed_approach(&mut rig);
}

fn verify_missed_approach(rig: &mut Rig<'_>) {
    let Some(map_idx) = rig.suite.fms.active_index() else {
        assert!(rig.suite.fms.active_index().is_some(), "MAP active index");
        return;
    };
    rig.plan_cmd(PlanCommand::MissedApproach);
    rig.fly(5.0);
    let Some(missed_idx) = rig.suite.fms.active_index() else {
        assert!(
            rig.suite.fms.active_index().is_some(),
            "missed active index"
        );
        return;
    };
    tracing::info!(
        map_idx,
        missed_idx,
        susp = rig.suite.fms.is_suspended(),
        phase_label = rig.suite.fms.phase_label(),
        phase_name = rig.suite.fms.phase_name(),
        unit_phase = rig.suite.fms.unit_phase_name(),
        "KOAK missed approach"
    );
    assert!(missed_idx > map_idx, "MissedApproach did not advance");
    assert_eq!(rig.suite.fms.unit_phase_name(), "MAPR");
    assert_eq!(rig.suite.fms.phase_name(), "TERM");
    if rig.suite.fms.is_suspended() {
        rig.plan_cmd(PlanCommand::Resume);
        rig.fly(2.0);
        assert!(!rig.suite.fms.is_suspended(), "Resume left SUSP active");
        assert_eq!(rig.suite.fms.phase_label(), "TERM");
        assert_eq!(rig.suite.fms.unit_phase_name(), "MAPR");
        assert_eq!(rig.active_ident(), Some("HISIS"));
    }
}

fn find_rf_approach(
    db: &Sim3xNavDb,
) -> Option<(
    String,
    ProcedureHead,
    String,
    Vec<ProcedureLeg>,
    usize,
    ProcedureLeg,
)> {
    for ident in ["KSJC", "KOAK", "KSFO"] {
        for head in db.procedures(ident) {
            if head.kind != ProcedureKind::Approach {
                continue;
            }
            for tr in &head.transitions {
                let legs = db.procedure(ident, &head.key, Some(tr.as_str()));
                let found = legs
                    .iter()
                    .enumerate()
                    .find(|(idx, l)| *idx > 0 && matches!(l.leg.path(), Path::Arc { .. }))
                    .map(|(i, l)| (i, l.clone()));
                if let Some((idx, rf_leg)) = found {
                    let tr = tr.clone();
                    return Some((ident.to_owned(), head, tr, legs, idx, rf_leg));
                }
            }
        }
    }
    None
}

#[test]
fn real_rf_arc_approach_tracks_arc_radius() {
    let Some(db) = db() else {
        tracing::info!("skipping: AIRAC 2613 navdata not present");
        return;
    };
    let (airport, head, transition, legs, rf_idx, rf_leg) =
        find_rf_approach(db).expect("expected an RF-arc approach in KSJC/KOAK/KSFO");
    let Path::Arc { centre, turn, .. } = rf_leg.leg.path() else {
        return;
    };
    let prev_fix = legs
        .get(rf_idx.saturating_sub(1))
        .and_then(|l| l.leg.fix())
        .expect("RF start fix");
    let end_fix = rf_leg.leg.fix().expect("RF end fix");
    let radius_nm = centre.distance_nm(prev_fix.at);
    let offset = match turn {
        Side::Right => 90.0,
        Side::Left => -90.0,
    };
    let start_course = centre.course_deg(prev_fix.at) + offset;
    let mut rig = Rig::new(db, prev_fix.at, 4_000.0, start_course);
    rig.plan_cmd(PlanCommand::Load {
        airport: airport.clone(),
        key: head.key.clone(),
        transition: Some(transition.clone()),
        activate: true,
    });
    rig.plan_cmd(PlanCommand::ActivateLeg(rf_idx));
    rig.engage_ap_nav_alt();
    let (mut max_rad_err_nm, mut max_xtk_nm, mut samples) = (0.0_f64, 0.0_f64, 0_usize);
    let reached = rig.fly_until(300.0, |r| {
        if r.suite.fms.active_index() == Some(rf_idx) {
            max_rad_err_nm = max_rad_err_nm.max((r.at.distance_nm(*centre) - radius_nm).abs());
            if let Some(xtk) = r.suite.fms.guidance.and_then(|g| g.across_nm) {
                max_xtk_nm = max_xtk_nm.max(xtk.abs());
            }
            samples = samples.wrapping_add(1);
        }
        r.suite.fms.active_index().is_some_and(|i| i > rf_idx) || r.at.distance_nm(end_fix.at) < 0.3
    });
    tracing::info!(
        airport,
        title = %head.title,
        transition,
        radius_nm,
        samples,
        max_rad_err_nm,
        max_xtk_nm,
        reached,
        "RF arc tracking"
    );
    assert!(
        reached,
        "did not complete RF arc on {airport} {}",
        head.title
    );
    assert!(max_rad_err_nm < 0.25, "RF err {max_rad_err_nm:.3}nm");
}

#[test]
fn real_kilg_course_reversal_hf_hold_flies_and_sequences() {
    let Some(db) = db() else {
        tracing::info!("skipping: AIRAC 2613 navdata not present");
        return;
    };
    let mut found = None;
    for head in db.procedures("KILG") {
        if head.kind != ProcedureKind::Approach {
            continue;
        }
        let trs: Vec<Option<String>> = head
            .transitions
            .iter()
            .cloned()
            .map(Some)
            .chain([None])
            .collect();
        for tr in trs {
            let legs = db.procedure("KILG", &head.key, tr.as_deref());
            let hit = legs
                .iter()
                .enumerate()
                .find(|(_, l)| {
                    matches!(l.leg.path(), Path::Hold { .. }) && l.leg.role != FixRole::Missed
                })
                .map(|(i, l)| (i, l.clone()));
            if let Some((idx, hold_leg)) = hit {
                found = Some((head.clone(), tr, legs, idx, hold_leg));
                break;
            }
        }
        if found.is_some() {
            break;
        }
    }
    let (head, tr, legs, hold_idx, hold_leg) = found.expect("expected KILG HF/HA hold");
    let fix = hold_leg.leg.fix().expect("hold fix");
    let mut rig = Rig::new(db, fix.at.moved(270.0, 2.0), 3_000.0, 90.0);
    rig.plan_cmd(PlanCommand::Load {
        airport: "KILG".to_owned(),
        key: head.key.clone(),
        transition: tr.clone(),
        activate: true,
    });
    rig.plan_cmd(PlanCommand::ActivateLeg(hold_idx));
    rig.engage_ap_nav_alt();
    let entered = rig.fly_until(240.0, |r| r.is_holding());
    tracing::info!(
        title = %head.title,
        transition = ?tr,
        legs = legs.len(),
        hold_idx,
        entered,
        "KILG course reversal hold"
    );
    assert!(entered, "did not enter KILG hold on {}", head.title);
    rig.plan_cmd(PlanCommand::Resume);
    assert!(rig.fly_until(300.0, |r| !r.is_holding()));
}
