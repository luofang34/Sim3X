//! What it measures, and what it makes of that.

use avionics_base::readings::AltimeterSetting;

use super::*;
use crate::{BearingKind, BearingPointer, Ground, Horizon, Nav, NavKind, ToFrom, Wind};

fn hundredths(bench: &Bench) -> u16 {
    match bench.unit.memory().setting {
        AltimeterSetting::InchesOfMercury { hundredths } => hundredths,
        other => panic!("{other:?}"),
    }
}

/// Sec. 1.3 and 1.4.1.1: no attitude, then one that can be used, and all within a minute.
#[test]
fn it_finds_its_level_within_a_minute() {
    let mut bench = Bench::coming_on();
    bench.wait(1.0);
    assert_eq!(bench.view().horizon, Horizon::Levelling);
    assert!(bench.view().air.is_some() && bench.view().heading.is_some());
    bench.wait(limits().levels_in_s);
    assert!(matches!(bench.view().horizon, Horizon::Settling(_)));
    bench.wait(limits().settles_in_s);
    assert!(matches!(bench.view().horizon, Horizon::Steady(_)));
    assert!(limits().levels_in_s + limits().settles_in_s < 60.0);
}

#[test]
fn it_waits_for_level_wings() {
    let mut bench = Bench::coming_on();
    bench.inputs.attitude = Some(Attitude {
        roll_deg: 25.0,
        ..Attitude::default()
    });
    bench.wait(120.0);
    assert_eq!(bench.view().horizon, Horizon::Levelling);
}

/// Sec. 1.4.1.1: that is another picture than that of a unit which aligns.
#[test]
fn sensors_that_fail_take_the_attitude_and_the_heading_and_not_the_air_data() {
    let mut bench = Bench::on(true);
    bench.wait(1.0);
    let measured = bench.inputs.attitude.take();
    bench.wait(STEP_S);
    assert_eq!(bench.view().horizon, Horizon::Failed);
    assert_eq!(bench.view().heading, None);
    assert!(bench.view().air.is_some());

    bench.inputs.attitude = measured;
    bench.wait(STEP_S);
    assert!(matches!(bench.view().horizon, Horizon::Settling(_)));
    bench.wait(limits().settles_in_s);
    assert!(matches!(bench.view().horizon, Horizon::Steady(_)));
}

/// Sec. 2.1.3.1: a click is a hundredth of an inch, which is some nine feet.
#[test]
fn its_knob_sets_its_own_altimeter() {
    let mut bench = Bench::on(true);
    bench.wait(1.0);
    assert_eq!(hundredths(&bench), 2_992);
    assert!((bench.view().air.unwrap().altitude_ft - 3_000.0).abs() < 0.5);
    bench.unit.turn(10);
    assert_eq!(hundredths(&bench), 3_002);
    assert!((bench.unit.setting_inhg() - 30.02).abs() < 1e-9);
    bench.wait(STEP_S);
    let higher = bench.view().air.unwrap().altitude_ft - 3_000.0;
    assert!((90.0..95.0).contains(&higher), "{higher}");
}

#[test]
fn a_dark_unit_is_set_by_nobody() {
    let mut bench = Bench::on(false);
    bench.wait(1.0);
    bench.unit.turn(10);
    bench.unit.hear_setting(30.5);
    assert_eq!(hundredths(&bench), 2_992);
}

#[test]
fn the_display_sets_it_to_what_its_knob_could_reach() {
    let mut bench = Bench::on(true);
    bench.wait(1.0);
    for (inhg, comes_to) in [(30.12, 3_012), (99.0, 3_200), (0.0, 2_600)] {
        bench.unit.hear_setting(inhg);
        assert_eq!(hundredths(&bench), comes_to);
    }
    bench.unit.hear_setting(f64::NAN);
    assert_eq!(hundredths(&bench), 2_600);
}

/// Sec. 2.1.1: the speed in six seconds if it goes on so.
#[test]
fn the_trend_looks_six_seconds_ahead() {
    let mut bench = Bench::on(true);
    bench.wait(1.0);
    assert!(bench.view().air.unwrap().trend_kt.abs() < 1e-9);
    for _ in 0..100 {
        bench.inputs.air.as_mut().unwrap().ias_kt += 2.0 * STEP_S;
        bench.wait(STEP_S);
    }
    let trend_kt = bench.view().air.unwrap().trend_kt;
    assert!((trend_kt - 12.0).abs() < 0.1, "{trend_kt}");

    let air = bench.inputs.air.take();
    bench.wait(STEP_S);
    assert_eq!(bench.view().air, None);
    bench.inputs.air = air;
    bench.wait(STEP_S);
    assert!(bench.view().air.unwrap().trend_kt.abs() < 1e-9);
}

/// Which lines it has is up to the installer.
#[test]
fn only_a_unit_with_a_line_from_the_navigator_knows_the_speed_over_the_ground() {
    let ground = Some(Ground {
        speed_kt: 98.0,
        track_deg: 80.0,
    });
    for hears_navigator in [false, true] {
        let mut bench = Bench::on(true);
        let setup = Setup {
            hears_navigator,
            ..Setup::default()
        };
        bench.unit = StandbyDisplay::new(setup, Memory::default());
        bench.inputs.ground = ground;
        bench.wait(STEP_S);
        assert_eq!(bench.view().ground, ground.filter(|_| hears_navigator));
    }
}

#[test]
fn a_step_that_is_no_time_moves_no_clock() {
    let mut bench = Bench::coming_on();
    bench.wait(1.0);
    let before = bench.unit;
    for step_s in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        bench.unit.step(&bench.inputs, step_s);
        assert_eq!(bench.unit, before, "{step_s}");
    }
}

/// Sec. 2.2 and 2.3: external navigation and wind require a line from the navigator.
#[test]
fn nav_and_wind_are_passed_through_only_when_hears_navigator() {
    let nav = Some(Nav {
        kind: NavKind::Gps,
        course_deg: Some(123.0),
        deviation: Some(-0.4),
        to_from: Some(ToFrom::To),
        distance_nm: Some(12.3),
        scale: Some("ENR"),
        bearings: [
            Some(BearingPointer {
                kind: BearingKind::Vor,
                bearing_deg: Some(90.0),
                distance_nm: Some(8.5),
            }),
            None,
        ],
    });
    let wind = Some(Wind {
        speed_kt: 15.0,
        from_deg: 230.0,
    });
    for hears_navigator in [false, true] {
        let mut bench = Bench::on(true);
        let setup = Setup {
            hears_navigator,
            ..Setup::default()
        };
        bench.unit = StandbyDisplay::new(setup, Memory::default());
        bench.inputs.nav = nav;
        bench.inputs.wind = wind;
        bench.wait(STEP_S);
        assert_eq!(bench.view().nav, nav.filter(|_| hears_navigator));
        assert_eq!(bench.view().wind, wind.filter(|_| hears_navigator));
    }
}
