//! Items 2 & 3: Direct-To (airport, VOR, fix, user waypoint; with & without course; resume) and
//! User-Defined Holds (Direct/Teardrop/Parallel entries, HoldOutbound time & distance, Exit Hold,
//! and DirectToHold in-plan & off-route).

use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::legs::{Length, Side};
use sim3x_avionics::navdata::{Ident, NavDb, NavPoint, PointKind, place_name, region};
use sim3x_avionics::suite::fms::{CrewHold, HoldOutbound, PlanCommand, PlanEdit};

use crate::{Rig, db};

const KSFO: LatLon = LatLon::new(37.619, -122.375);

fn bay_points(db: &dyn NavDb) -> Option<(NavPoint, NavPoint, NavPoint)> {
    let khaf = db.airport("KHAF")?.point;
    let sfo = db
        .nearest(PointKind::Vor, KSFO, 5)
        .into_iter()
        .find(|p| p.ident == "SFO")?;
    let koak = db.airport("KOAK")?.point;
    Some((khaf, sfo, koak))
}

#[test]
fn direct_to_airport_vor_fix_user_with_and_without_course_and_resume() {
    let Some(db) = db() else {
        tracing::info!("skipping: AIRAC 2613 navdata not present");
        return;
    };
    let (khaf, sfo, koak) = bay_points(db).expect("KHAF/SFO/KOAK");
    let real_fix = db
        .nearest(PointKind::Fix, KSFO, 20)
        .into_iter()
        .find(|p| p.at.distance_nm(KSFO) > 3.0)
        .expect("real fix near KSFO");
    let mut user_wpt = sfo.clone();
    user_wpt.ident = Ident::new("USERT").unwrap();
    user_wpt.name = place_name("User Test");
    user_wpt.region = region("US");
    user_wpt.kind = PointKind::User;
    user_wpt.at = sfo.at.moved(90.0, 5.0);
    user_wpt.elevation_ft = None;
    user_wpt.khz = None;

    let mut rig = Rig::new(db, khaf.at.moved(270.0, 4.0), 3_500.0, 90.0);
    for (idx, pt) in [khaf, sfo.clone(), koak].into_iter().enumerate() {
        rig.plan_cmd(PlanCommand::Edit(PlanEdit::Insert(idx, Box::new(pt))));
    }
    rig.engage_ap_nav_alt();

    let ksfo = db.airport("KSFO").unwrap().point;
    rig.plan_cmd(PlanCommand::DirectTo(Box::new(ksfo), None));
    rig.fly(5.0);
    let g = rig.suite.fms.guidance.expect("direct guidance");
    assert!(g.distance_nm.unwrap() > 1.0 && g.ete_s.unwrap() > 10.0);
    assert!(g.shown_deg.is_finite());

    let crs_mag = wrap_360(90.0 - db.variation_deg(sfo.at));
    rig.plan_cmd(PlanCommand::DirectTo(Box::new(sfo), Some(crs_mag)));
    let captured = rig.fly_until(300.0, |r| {
        r.suite
            .fms
            .guidance
            .and_then(|g| g.across_nm)
            .is_some_and(|xtk| xtk.abs() < 0.25)
    });
    assert!(captured, "AP NAV failed to capture manual Direct-To course");

    rig.plan_cmd(PlanCommand::DirectTo(Box::new(real_fix.clone()), None));
    rig.fly(2.0);
    assert_eq!(rig.active_ident(), Some(real_fix.ident.as_str()));
    rig.plan_cmd(PlanCommand::DirectTo(Box::new(user_wpt), None));
    rig.fly(2.0);
    assert_eq!(rig.active_ident(), Some("USERT"));
    rig.plan_cmd(PlanCommand::CancelDirect);
    rig.fly(2.0);
    assert!(rig.active_ident().is_some(), "resume left no active leg");
}

#[test]
fn crew_hold_entry_sectors_outbound_and_exit_over_sfo() {
    let Some(db) = db() else {
        tracing::info!("skipping: AIRAC 2613 navdata not present");
        return;
    };
    let (khaf, sfo, koak) = bay_points(db).expect("KHAF/SFO/KOAK");
    let inbound_mag = wrap_360(90.0 - db.variation_deg(sfo.at));
    for (label, from_brg, length) in [
        ("direct_time", 270.0, Length::Time(60.0)),
        ("teardrop_dist", 60.0, Length::Distance(3.0)),
        ("parallel_time", 135.0, Length::Time(60.0)),
    ] {
        fly_hold_case(db, &khaf, &sfo, &koak, inbound_mag, label, from_brg, length);
    }
}

#[allow(clippy::too_many_arguments)]
fn fly_hold_case(
    db: &sim3x_navdata::Sim3xNavDb,
    khaf: &NavPoint,
    sfo: &NavPoint,
    koak: &NavPoint,
    inbound_mag: f64,
    label: &str,
    from_brg: f64,
    length: Length,
) {
    let start = sfo.at.moved(from_brg, 3.0);
    let mut rig = Rig::new(db, start, 4_000.0, start.course_deg(sfo.at));
    for (idx, pt) in [khaf.clone(), sfo.clone(), koak.clone()]
        .into_iter()
        .enumerate()
    {
        rig.plan_cmd(PlanCommand::Edit(PlanEdit::Insert(idx, Box::new(pt))));
    }
    let how = CrewHold {
        inbound_deg: inbound_mag,
        turn: Side::Right,
        length,
        cleared_s: None,
    };
    rig.plan_cmd(PlanCommand::Edit(PlanEdit::Hold(1, how)));
    rig.plan_cmd(PlanCommand::ActivateLeg(1));
    rig.engage_ap_nav_alt();
    assert!(
        rig.fly_until(300.0, |r| r.is_holding()),
        "{label}: never entered hold"
    );
    let (mut saw_outbound, mut max_flown_nm) = (false, 0.0_f64);
    for _ in 0..180 {
        rig.fly(1.0);
        if let Some(out) = rig.suite.fms.hold_outbound(rig.sensed().gps.as_ref()) {
            match out {
                HoldOutbound::Time { is_outbound, .. } => saw_outbound |= is_outbound,
                HoldOutbound::Distance {
                    is_outbound,
                    flown_nm,
                    ..
                } => {
                    saw_outbound |= is_outbound;
                    max_flown_nm = max_flown_nm.max(flown_nm);
                }
            }
        }
    }
    tracing::info!(label, saw_outbound, max_flown_nm, "hold outbound");
    assert!(saw_outbound, "{label}: never saw outbound leg");
    if matches!(length, Length::Distance(_)) {
        assert!(max_flown_nm > 0.5, "{label}: distance hold={max_flown_nm}");
    }
    rig.plan_cmd(PlanCommand::Resume);
    assert!(
        rig.fly_until(400.0, |r| r.active_ident() == Some("KOAK")),
        "{label}: Resume did not exit hold to KOAK"
    );
}

#[test]
fn direct_to_hold_in_plan_and_off_route() {
    let Some(db) = db() else {
        tracing::info!("skipping: AIRAC 2613 navdata not present");
        return;
    };
    let sfo = db
        .nearest(PointKind::Vor, KSFO, 5)
        .into_iter()
        .find(|p| p.ident == "SFO")
        .unwrap();
    let osi = db
        .nearest(PointKind::Vor, KSFO, 10)
        .into_iter()
        .find(|p| p.ident == "OSI")
        .unwrap();
    let how = CrewHold {
        inbound_deg: wrap_360(180.0 - db.variation_deg(sfo.at)),
        turn: Side::Right,
        length: Length::Time(60.0),
        cleared_s: None,
    };

    let mut rig = Rig::new(db, sfo.at.moved(180.0, 4.0), 4_000.0, 0.0);
    rig.engage_ap_nav_alt();
    rig.plan_cmd(PlanCommand::DirectToHold(Box::new(sfo.clone()), None, how));
    assert!(rig.fly_until(300.0, |r| r.is_holding()));

    let mut rig = Rig::new(db, osi.at.moved(180.0, 4.0), 4_500.0, 0.0);
    rig.plan_cmd(PlanCommand::Edit(PlanEdit::Insert(
        0,
        Box::new(osi.clone()),
    )));
    rig.plan_cmd(PlanCommand::Edit(PlanEdit::Insert(1, Box::new(sfo))));
    rig.engage_ap_nav_alt();
    rig.plan_cmd(PlanCommand::DirectToHold(Box::new(osi), None, how));
    assert!(rig.fly_until(300.0, |r| r.is_holding()));
    rig.plan_cmd(PlanCommand::Resume);
    assert!(rig.fly_until(400.0, |r| r.active_ident() == Some("SFO")));
}
