//! Dead reckoning after a loss of GPS position on an active flight plan (190-01004-03 Rev. P,
//! sec. 1.10).

use sim3x_lines::{GroundSpeed, Miles};

use super::plan::text;
use super::*;

fn active_leg(phase: &str) -> Leg {
    let point = |name: &str| LegPoint {
        ident: text(name),
        fix: None,
        course: None,
    };
    Leg {
        begin: LegBegin::At(text("KSLE")),
        to: point("KPDX"),
        next: None,
        sequence: Sequence::Runs(Some(Stop::Course)),
        guidance: Some(Guidance {
            phase: text(phase),
            track: Direction::new(360.0).unwrap(),
            needle: Some(0.0),
            across_nm: Some(0.0),
            to_from: Some(ToFrom::To),
            bearing: Direction::new(360.0).ok(),
            distance: Miles::new(25.0).ok(),
            enroute: Seconds::new(900.0).ok(),
            destination: None,
        }),
        hold: None,
    }
}

fn flying_with_phase(phase: &str) -> Bench {
    let mut bench = Bench::new();
    bench.inputs.leg = Some(active_leg(phase));
    bench.inputs.course_source = Some(CourseSource::Gps);
    bench.inputs.satellites.report = Some(PositionReport {
        latitude: Latitude::new(45.0).unwrap(),
        longitude: Longitude::new(-123.0).unwrap(),
        ground_speed: GroundSpeed::new(120.0).ok(),
        track: Direction::new(360.0).ok(),
        utc: Seconds::new(1_000.0).ok(),
        ..report()
    });
    bench.wait(STEP_S);
    bench.touch(Touch::Home(HomeKey::Map)).unwrap();
    bench
}

fn map_view(bench: &Bench) -> MapPageView {
    match bench.page() {
        PageView::Map(MapView::Shown(page)) => page,
        other => panic!("{other:?}"),
    }
}

fn lose_satellites(bench: &mut Bench) {
    bench.inputs.satellites.report = None;
    bench.inputs.satellites.are_too_few = true;
    bench.inputs.leg = Some(Leg {
        guidance: None,
        ..active_leg("ENR")
    });
    bench.wait(6.0);
}

#[test]
fn enters_dr_on_gps_loss_in_enroute_and_oceanic_and_projects_position() {
    for phase in ["ENR", "OCN"] {
        let mut bench = flying_with_phase(phase);
        assert!(!bench.unit.is_dead_reckoning());
        assert_eq!(bench.view().bar.state.unwrap().as_str(), phase);

        lose_satellites(&mut bench);
        assert!(bench.unit.is_dead_reckoning(), "{phase}");
        assert_eq!(bench.unit.position(), None, "external GPS fix is gone");
        assert_eq!(bench.messages(), [Message::TooFewSatellites]);

        let bar = bench.view().bar.state.unwrap();
        assert_eq!((bar.as_str(), bar.ink()), ("DR", Ink::Amber));

        let page = map_view(&bench);
        assert!(page.is_dead_reckoning);
        let first_lat = page.looks.unwrap().at.0.get();

        // Advance 30 seconds at 120 kt due north (~1.0 NM = ~1/60 deg).
        bench.wait(30.0);
        let after_lat = map_view(&bench).looks.unwrap().at.0.get();
        let moved_nm = (after_lat - first_lat) * 60.0;
        assert!(
            (moved_nm - 1.0).abs() < 0.05,
            "{phase}: moved {moved_nm:.3} NM"
        );
    }
}

#[test]
fn does_not_enter_dr_in_terminal_approach_or_without_active_plan() {
    for phase in ["TERM", "LPV", "LNAV", "DPRT", "MAPR"] {
        let mut bench = flying_with_phase(phase);
        bench.inputs.satellites.report = None;
        bench.inputs.satellites.are_too_few = true;
        bench.inputs.leg = Some(Leg {
            guidance: None,
            ..active_leg(phase)
        });
        bench.wait(6.0);
        assert!(!bench.unit.is_dead_reckoning(), "{phase}");
        assert_eq!(bench.view().bar.state, None, "{phase}");
        let page = map_view(&bench);
        assert!(!page.is_dead_reckoning, "{phase}");
        assert!(page.looks.is_none(), "{phase}");
    }

    let mut no_plan = Bench::new();
    no_plan.inputs.satellites.report = Some(PositionReport {
        ground_speed: GroundSpeed::new(120.0).ok(),
        track: Direction::new(90.0).ok(),
        ..report()
    });
    no_plan.wait(STEP_S);
    no_plan.inputs.satellites.report = None;
    no_plan.inputs.satellites.are_too_few = true;
    no_plan.wait(6.0);
    assert!(!no_plan.unit.is_dead_reckoning());
}

#[test]
fn dr_discontinues_on_terminal_phase_or_lost_plan_and_exits_when_gps_returns() {
    let mut bench = flying_with_phase("ENR");
    lose_satellites(&mut bench);
    assert!(bench.unit.is_dead_reckoning());

    // Live guidance transitioning into Terminal ends DR.
    bench.inputs.leg = Some(active_leg("TERM"));
    bench.wait(STEP_S);
    assert!(!bench.unit.is_dead_reckoning());
    assert!(map_view(&bench).looks.is_none());

    // Re-enter DR, then drop the active flight plan.
    let mut bench = flying_with_phase("ENR");
    lose_satellites(&mut bench);
    assert!(bench.unit.is_dead_reckoning());
    bench.inputs.leg = None;
    bench.wait(STEP_S);
    assert!(!bench.unit.is_dead_reckoning());
    assert!(map_view(&bench).looks.is_none());

    // Re-enter DR, then restore GPS.
    let mut bench = flying_with_phase("ENR");
    lose_satellites(&mut bench);
    assert!(bench.unit.is_dead_reckoning());
    bench.inputs.satellites.are_too_few = false;
    bench.inputs.satellites.report = Some(PositionReport {
        latitude: Latitude::new(45.1).unwrap(),
        longitude: Longitude::new(-123.0).unwrap(),
        ground_speed: GroundSpeed::new(120.0).ok(),
        track: Direction::new(360.0).ok(),
        ..report()
    });
    bench.inputs.leg = Some(active_leg("ENR"));
    bench.wait(STEP_S);
    assert!(!bench.unit.is_dead_reckoning());
    assert_eq!(bench.view().bar.state.unwrap().as_str(), "ENR");
    assert_eq!(bench.messages(), []);
}

#[test]
fn obs_is_unavailable_during_dr_and_erroneous_or_silent_receiver_enters_dr() {
    let mut bench = flying_with_phase("ENR");
    bench.inputs.satellites.is_erroneous = true;
    bench.inputs.leg = Some(Leg {
        guidance: None,
        ..active_leg("ENR")
    });
    bench.wait(STEP_S);
    assert!(bench.unit.is_dead_reckoning());
    assert_eq!(
        bench.unit.screen().map(|s| match s {
            Screen::Page(view) => view.bar.state.unwrap().as_str().to_owned(),
            _ => String::new(),
        }),
        Some("DR".to_owned())
    );

    bench.down(Key::Home);
    bench.up(Key::Home).unwrap();
    bench
        .touch(Touch::Home(HomeKey::DefaultNavigation))
        .unwrap();
    let PageView::Guidance(GuidanceView::Shown(shown)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(shown.hold_key, ("OBS", false));
    assert!(shown.needle.is_none());

    // Silent receiver also enters DR in ENR.
    let mut silent = flying_with_phase("ENR");
    silent.inputs.faults.satellites.is_silent = true;
    silent.inputs.leg = Some(Leg {
        guidance: None,
        ..active_leg("ENR")
    });
    silent.wait(STEP_S);
    assert!(silent.unit.is_dead_reckoning());
}

#[test]
fn dr_projects_longitude_east_and_west_across_dateline() {
    for (start_lon, track_deg, want_sign) in [(179.9, 90.0, -1.0), (-179.9, 270.0, 1.0)] {
        let mut bench = flying_with_phase("OCN");
        bench.inputs.satellites.report = Some(PositionReport {
            latitude: Latitude::new(0.0).unwrap(),
            longitude: Longitude::new(start_lon).unwrap(),
            ground_speed: GroundSpeed::new(120.0).ok(),
            track: Direction::new(track_deg).ok(),
            utc: Seconds::new(2_000.0).ok(),
            ..report()
        });
        bench.wait(STEP_S);
        bench.inputs.satellites.report = None;
        bench.inputs.satellites.are_too_few = true;
        bench.inputs.leg = Some(Leg {
            guidance: None,
            ..active_leg("OCN")
        });
        bench.wait(6.0);
        // 240 s at 120 kt = 8 NM (~0.133 deg at the equator), crossing ±180°.
        bench.wait(240.0);
        let lon = map_view(&bench).looks.unwrap().at.1.get();
        assert!(
            lon.signum() == want_sign && lon.abs() > 179.0 && lon.abs() < 180.0,
            "start {start_lon} track {track_deg}: expected dateline wrap, got {lon}"
        );
    }
}
