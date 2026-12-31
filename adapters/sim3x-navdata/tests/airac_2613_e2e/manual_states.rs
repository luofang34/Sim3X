//! Item 5: Manual-state checks — OBS hold/slew/release, CDI source switching, Reversionary mode,
//! AFCS mode transitions, and airspace/terrain/obstacle queries against real AIRAC 2613 data.

use sim3x_avionics::command::Command;
use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::navdata::{NavDb, PointKind};
use sim3x_avionics::suite::Reversion;
use sim3x_avionics::suite::afcs::{AfcsKey, Lateral, Vertical};
use sim3x_avionics::suite::fms::{PlanCommand, PlanEdit};
use sim3x_avionics::suite::nav::NavSource;

use crate::{BeaconKind, RadioBeacon, Rig, db};

const KSFO: LatLon = LatLon::new(37.619, -122.375);

#[test]
fn obs_hold_slew_and_release() {
    let Some(db) = db() else {
        tracing::info!("skipping: AIRAC 2613 navdata not present");
        return;
    };
    let sfo = db
        .nearest(PointKind::Vor, KSFO, 5)
        .into_iter()
        .find(|p| p.ident == "SFO")
        .unwrap();
    let koak = db.airport("KOAK").unwrap().point;
    let mut rig = Rig::new(db, sfo.at.moved(270.0, 5.0), 3_500.0, 90.0);
    rig.plan_cmd(PlanCommand::Edit(PlanEdit::Insert(
        0,
        Box::new(sfo.clone()),
    )));
    rig.plan_cmd(PlanCommand::Edit(PlanEdit::Insert(
        1,
        Box::new(koak.clone()),
    )));
    rig.fly(1.0);

    // Engage OBS and slew course.
    rig.plan_cmd(PlanCommand::Obs(Some(120.0)));
    rig.fly(1.0);
    assert_eq!(rig.suite.fms.obs_deg(), Some(120.0));
    rig.plan_cmd(PlanCommand::Obs(Some(145.0)));
    rig.fly(1.0);
    assert_eq!(rig.suite.fms.obs_deg(), Some(145.0));
    assert!(
        rig.suite
            .fms
            .guidance
            .is_some_and(|g| g.shown_deg.is_finite())
    );

    // Release OBS.
    rig.plan_cmd(PlanCommand::Obs(None));
    rig.fly(1.0);
    assert_eq!(rig.suite.fms.obs_deg(), None);
}

#[test]
fn cdi_source_switching_and_reversionary_mode() {
    let Some(db) = db() else {
        tracing::info!("skipping: AIRAC 2613 navdata not present");
        return;
    };
    let sfo = db
        .nearest(PointKind::Vor, KSFO, 5)
        .into_iter()
        .find(|p| p.ident == "SFO")
        .unwrap();
    let khz = sfo.khz.unwrap_or(115_800);
    let mut rig = Rig::new(db, sfo.at.moved(270.0, 8.0), 4_000.0, 90.0);
    rig.beacons.push(RadioBeacon {
        khz,
        ident: "SFO".to_owned(),
        kind: BeaconKind::Vor {
            at: sfo.at,
            variation_deg: db.variation_deg(sfo.at),
        },
    });
    rig.tune_nav1(khz);
    rig.set_source(NavSource::Gps);
    rig.fly(0.5);
    assert_eq!(rig.suite.nav.source, NavSource::Gps);
    rig.set_source(NavSource::Vloc(0));
    rig.fly(0.5);
    assert_eq!(rig.suite.nav.source, NavSource::Vloc(0));
    rig.set_source(NavSource::Vloc(1));
    rig.fly(0.5);
    assert_eq!(rig.suite.nav.source, NavSource::Vloc(1));

    // Reversionary mode on primary AHRS failure: falls back to Standby, then Failed when both lost.
    rig.ahrs_failed = true;
    rig.standby_ok = true;
    rig.fly(1.0);
    assert_eq!(rig.suite.status.attitude, Reversion::Standby);
    rig.standby_ok = false;
    rig.fly(1.0);
    assert_eq!(rig.suite.status.attitude, Reversion::Failed);
}

#[test]
fn afcs_mode_transitions_and_hazard_queries() {
    let Some(db) = db() else {
        tracing::info!("skipping: AIRAC 2613 navdata not present");
        return;
    };
    let sfo = db
        .nearest(PointKind::Vor, KSFO, 5)
        .into_iter()
        .find(|p| p.ident == "SFO")
        .unwrap();
    let mut rig = Rig::new(db, sfo.at.moved(270.0, 8.0), 5_000.0, wrap_360(90.0));
    rig.send(Command::Afcs(AfcsKey::Autopilot));
    rig.fly(0.5);
    assert_eq!(
        rig.suite.afcs.director().map(|d| d.lateral),
        Some(Lateral::Roll)
    );
    assert_eq!(
        rig.suite.afcs.director().map(|d| d.vertical),
        Some(Vertical::Pitch)
    );

    rig.send(Command::Afcs(AfcsKey::Heading));
    rig.fly(0.5);
    assert_eq!(
        rig.suite.afcs.director().map(|d| d.lateral),
        Some(Lateral::Heading)
    );

    rig.send(Command::Afcs(AfcsKey::Altitude));
    rig.fly(0.5);
    assert_eq!(
        rig.suite.afcs.director().map(|d| d.vertical),
        Some(Vertical::Altitude)
    );

    rig.send(Command::Afcs(AfcsKey::VerticalSpeed));
    rig.fly(0.5);
    assert_eq!(
        rig.suite.afcs.director().map(|d| d.vertical),
        Some(Vertical::VerticalSpeed)
    );

    rig.send(Command::Afcs(AfcsKey::Airspeed));
    rig.fly(0.5);
    assert_eq!(
        rig.suite.afcs.director().map(|d| d.vertical),
        Some(Vertical::Airspeed)
    );

    rig.send(Command::Afcs(AfcsKey::Level));
    rig.fly(0.5);
    assert_eq!(
        rig.suite.afcs.director().map(|d| d.lateral),
        Some(Lateral::Level)
    );
    assert_eq!(
        rig.suite.afcs.director().map(|d| d.vertical),
        Some(Vertical::Level)
    );

    rig.send(Command::Afcs(AfcsKey::TakeoffGoAround));
    rig.fly(0.5);
    assert_eq!(
        rig.suite.afcs.director().map(|d| d.vertical),
        Some(Vertical::GoAround)
    );

    // Confirm real airspace & obstacle queries return populated results around KSFO.
    assert!(!db.airspaces(KSFO, 20.0).is_empty());
    assert!(!db.obstacles(KSFO, 20.0).is_empty());
}
