//! Sinking too fast for the height left, on an approach and elsewhere.

use alloc::vec::Vec;

use super::super::{HazardAlert, HazardKind};
use super::all_heard;
use super::approach::{before, coming_down, flat, pitch};
use super::terrain::{alert, set_up};
use crate::demo::{FIELD_FT, Flier, STEP_S, steps_in};
use crate::earth::LatLon;
use crate::sensed::Sensed;
use crate::suite::alerts::{AlertLevel, Sound};
use crate::suite::settings::{LookAhead, Sensitivity, TerrainSetup};

/// How steeply the aircraft sinks, as a part of the slope from it to where it touches down.
fn part_of_the_slope(flier: &Flier) -> f64 {
    let slope = (flier.altitude_ft - FIELD_FT) / (before(flier.at) + 0.165);
    -flier.vs_fpm * 60.0 / flier.tas_kt / slope
}

/// On a slope of `slope_deg` to a runway, or over flat land without one, sinks 1.3 times as fast
/// from `out_nm` on. Gives second by second what is said of the sink, and how steep it is.
fn pushed_down(
    is_runway: bool,
    [out_nm, slope_deg, kt]: [f64; 3],
) -> Vec<(Option<HazardAlert>, f64)> {
    let mut flier = coming_down(out_nm, [slope_deg, kt], LookAhead::Seconds60, flat);
    if !is_runway {
        flier.at = flier.at.moved(270.0, 25.0);
    }
    let setup = TerrainSetup {
        ground: Sensitivity::Off,
        obstacles: Sensitivity::Off,
        ..TerrainSetup::default()
    };
    set_up(&mut flier, setup);
    let mut told = Vec::new();
    while flier.altitude_ft > FIELD_FT + 150.0 {
        flier.hands = Some([0.0, pitch(slope_deg * 1.3, kt)]);
        flier.tas_kt = kt;
        flier.fly(1.0);
        told.push((alert(&flier), part_of_the_slope(&flier)));
    }
    told
}

/// That a moment's steeper sink on the way down is not taken for the way ahead is nothing to the
/// alert of a sink too great for the height left.
#[test]
fn a_sink_too_great_is_told_of_on_an_approach_at_the_same_moment_as_anywhere() {
    for way in [[2.0, 4.5, 180.0], [1.5, 5.0, 150.0], [2.2, 4.0, 200.0]] {
        let on_approach = pushed_down(true, way);
        let elsewhere = pushed_down(false, way);
        let given = |told: &[(Option<HazardAlert>, f64)]| -> Vec<Option<HazardAlert>> {
            told.iter().map(|(alert, _)| *alert).collect()
        };
        assert_eq!(given(&on_approach), given(&elsewhere), "{way:?}");
        let first = on_approach.iter().position(|(alert, _)| alert.is_some());
        // Still sinking as one who comes down to the runway.
        let part = first.map(|second| on_approach[second].1);
        assert!(first.is_some_and(|second| second > 1), "{way:?} {first:?}");
        assert!(
            part.is_some_and(|part| (0.7..1.48).contains(&part)),
            "{way:?} {part:?}"
        );
    }
}

/// The alert given to one who sinks `fpm` at `up_ft` above flat land, far from any airport, who
/// is told of the ground ahead and of the sink as `ground` and `descent_rate` say.
fn given([fpm, up_ft]: [f64; 2], [ground, descent_rate]: [Sensitivity; 2]) -> Option<HazardAlert> {
    let mut flier = Flier::at(270.0, 25.0, 270.0);
    flier.world.relief = Some(flat);
    let setup = TerrainSetup {
        ground,
        descent_rate,
        obstacles: Sensitivity::Off,
        ..TerrainSetup::default()
    };
    set_up(&mut flier, setup);
    // Held there for as long as it is until the next look.
    for _ in 0..steps_in(1.1) {
        flier.altitude_ft = FIELD_FT + up_ft;
        flier.vs_fpm = -fpm;
        flier.fly(STEP_S);
    }
    alert(&flier)
}

/// What is said of the sink alone.
fn told_at(fpm: f64, up_ft: f64) -> Option<(AlertLevel, bool)> {
    let found = given([fpm, up_ft], [Sensitivity::Off, Sensitivity::High]);
    found.map(|found| (found.level, found.pressing))
}

/// Read off the figure of the guide for four sinks: the heights below which there is a caution
/// and a warning. A figure can be read to fifty feet, and the test stays that far off.
#[test]
fn the_two_heights_are_those_of_the_figure() {
    let read = [
        [1_700.0, 655.0, 475.0],
        [2_400.0, 1_525.0, 1_130.0],
        [4_950.0, 3_075.0, 2_420.0],
        [8_000.0, 4_150.0, 3_295.0],
    ];
    for [fpm, caution_ft, warning_ft] in read {
        let level = |up_ft: f64| told_at(fpm, up_ft).map(|(level, _)| level);
        assert_eq!(level(caution_ft + 50.0), None, "{fpm}");
        assert_eq!(level(caution_ft - 50.0), Some(AlertLevel::Caution), "{fpm}");
        assert_eq!(level(warning_ft + 50.0), Some(AlertLevel::Caution), "{fpm}");
        assert_eq!(level(warning_ft - 50.0), Some(AlertLevel::Warning), "{fpm}");
    }
}

/// The figure begins at some 1,200 feet a minute: slower sinks are never too great.
#[test]
fn an_ordinary_sink_is_none_too_great_however_low() {
    for up_ft in [500.0, 100.0, 20.0] {
        assert_eq!(told_at(1_150.0, up_ft), None, "{up_ft}");
    }
    assert!(told_at(1_400.0, 100.0).is_some());
}

/// The heights of the ground can be a little too high, or the altitude a little too low, so that
/// an aircraft about to land is under the ground of the database.
#[test]
fn only_a_sink_too_great_is_told_of_under_the_ground_of_the_database() {
    for up_ft in [-10.0, -40.0] {
        for fpm in [-500.0, 0.0, 300.0, 1_150.0] {
            assert_eq!(told_at(fpm, up_ft), None, "{fpm} at {up_ft}");
        }
    }
    assert_eq!(told_at(1_500.0, -10.0), Some((AlertLevel::Warning, true)));
}

/// Ground that lies thirty feet above the runway, there and all around.
fn above_the_runway(_: LatLon) -> f64 {
    FIELD_FT + 30.0
}

/// The wheels carry the aircraft where it is no higher than the runway.
fn wheels(sensed: &mut Sensed) {
    sensed.on_ground = sensed
        .gps
        .and_then(|fix| fix.altitude_ft)
        .is_some_and(|ft| ft < FIELD_FT + 1.0);
}

/// Flies half seconds `on` until `done`, without a word of the ground, and gives how many of
/// them the aircraft was in the air under the ground of the database.
fn unwarned(flier: &mut Flier, on: impl Fn(&mut Flier), done: impl Fn(&Flier) -> bool) -> usize {
    let mut under = 0;
    while !done(flier) {
        on(flier);
        flier.fly(0.5);
        let height_ft = flier.altitude_ft - FIELD_FT;
        assert_eq!(
            alert(flier),
            None,
            "{height_ft} ft, {} ft/min",
            flier.vs_fpm
        );
        under += usize::from((1.0..30.0).contains(&height_ft));
    }
    let mut heard = all_heard(flier);
    heard.retain(|sound| *sound != Sound::FiveHundred);
    assert!(heard.is_empty(), "{heard:?}");
    under
}

#[test]
fn a_landing_and_a_take_off_over_ground_that_is_too_high_are_not_warned_of() {
    let kt = 75.0;
    let mut flier = coming_down(3.0, [3.0, kt], LookAhead::Seconds60, above_the_runway);
    flier.fault = wheels;
    let lands = |flier: &mut Flier| {
        let slope_deg = if flier.altitude_ft > FIELD_FT + 40.0 {
            3.0
        } else {
            1.0
        };
        flier.hands = Some([0.0, pitch(slope_deg, kt)]);
        flier.tas_kt = kt;
    };
    let under = unwarned(&mut flier, lands, |flier| flier.suite.sensed.on_ground);
    assert!(under >= 10, "{under}");

    let mut flier = coming_down(0.0, [0.0, kt], LookAhead::Seconds60, above_the_runway);
    flier.fault = wheels;
    flier.altitude_ft = FIELD_FT;
    flier.fly(3.0);
    assert!(flier.suite.sensed.on_ground);
    let climbs = |flier: &mut Flier| {
        flier.hands = Some([0.0, pitch(-3.0, kt)]);
        flier.tas_kt = kt;
    };
    let under = unwarned(&mut flier, climbs, |flier| {
        flier.altitude_ft > FIELD_FT + 400.0
    });
    assert!(under >= 6, "{under}");
}

/// The nearer half of the way from the caution to the warning is the more pressing, and in the
/// last ten seconds the warning is.
#[test]
fn a_sink_too_great_grows_more_pressing() {
    let told = [1_450.0, 1_200.0, 1_000.0, 350.0].map(|up_ft| told_at(2_400.0, up_ft));
    let [caution, warning] = [AlertLevel::Caution, AlertLevel::Warning];
    let wanted = [
        (caution, false),
        (caution, true),
        (warning, false),
        (warning, true),
    ];
    assert_eq!(told, wanted.map(Some));
}

/// Who sinks too fast is at the same time told of the ground the sink leads to. The more pressing
/// of the two is here the one that has to wait.
#[test]
fn the_warning_of_a_sink_is_first_and_its_caution_last() {
    let [on, off] = [Sensitivity::High, Sensitivity::Off];
    for (up_ft, level, first) in [
        (600.0, AlertLevel::Warning, HazardKind::DescentRate),
        (1_630.0, AlertLevel::Caution, HazardKind::Terrain),
    ] {
        let at = [3_000.0, up_ft];
        let [sink, ground] = [[off, on], [on, off]].map(|wanted| given(at, wanted).unwrap());
        assert_eq!([sink.level, ground.level], [level; 2], "{up_ft}");
        assert_ne!(sink.pressing, ground.pressing, "{up_ft}");
        let both = given(at, [on, on]).unwrap();
        assert_eq!((both.kind, both.pressing), (first, false), "{up_ft}");
    }
}
