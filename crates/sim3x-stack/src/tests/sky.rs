//! The satellites on the navigator (190-01004-03 Rev. P, "GPS Status Page").

use alloc::vec::Vec;

use sim3x_avionics::sensed::failures::{NavigatorFailure, SatelliteFailure};
use sim3x_avionics::sensed::{Reception, Satellite};
use sim3x_navigator::{
    Action, GpsStatusView, HomeKey, PageView, Screen, Setup, SystemKey, Touch, Tracking, View,
};

use super::*;
use crate::ToNavigator;

fn seen(prn: u8, reception: Reception) -> Satellite {
    Satellite {
        prn,
        elevation_deg: 40.0,
        azimuth_deg: f32::from(prn),
        signal_db_hz: (reception > Reception::Sought).then_some(40.0),
        reception,
        is_corrected: reception == Reception::Used && prn <= 32,
    }
}

/// The navigator with its page of the satellites open.
fn on_the_page() -> Bench {
    let mut bench = Bench::fitted(&Fitting {
        navigator: Some(Setup::default()),
        ..n642sp()
    });
    for touch in [
        Touch::Home(HomeKey::System),
        Touch::System(SystemKey::GpsStatus),
    ] {
        let unit = bench.stack.navigator_mut().unwrap();
        unit.act(Action::Touch(touch)).unwrap();
        bench.step();
    }
    bench
}

fn page(bench: &Bench) -> GpsStatusView {
    match bench.stack.navigator().unwrap().screen() {
        Some(Screen::Page(View {
            page: PageView::GpsStatus(page),
            ..
        })) => page,
        other => panic!("{other:?}"),
    }
}

/// The number of each satellite on the page, how far the unit is with it, the height of its bar and
/// whether it has a D.
fn shown(bench: &Bench) -> Vec<(u8, Tracking, f64, bool)> {
    let satellites = page(bench).satellites.into_iter().flatten();
    satellites
        .map(|it| (it.number, it.tracking, it.strength, it.is_corrected))
        .collect()
}

#[test]
fn the_page_tells_how_far_the_receiver_is_with_each_satellite() {
    let mut bench = on_the_page();
    bench.told.navigator = ToNavigator::default().seeing(&[
        seen(3, Reception::Sought),
        seen(7, Reception::Collecting),
        seen(12, Reception::Excluded),
        seen(19, Reception::Ready),
        seen(24, Reception::Used),
        seen(33, Reception::Ready),
        seen(46, Reception::Used),
    ]);
    bench.step();
    let full = f64::from(40.0_f32 / 50.0);
    assert_eq!(
        shown(&bench),
        [
            (3, Tracking::Searching, 0.0, false),
            (7, Tracking::Collecting, full, false),
            (12, Tracking::Excluded, full, false),
            (19, Tracking::Ready, full, true),
            (24, Tracking::Used, full, true),
            (33, Tracking::Ready, full, false),
            (46, Tracking::Used, full, true),
        ]
    );
    bench.readings.navigator.fix.as_mut().unwrap().augmented = false;
    bench.step();
    let [.., ready, corrected, _, sender] = shown(&bench)[..] else {
        panic!("too few");
    };
    assert_eq!(ready, (19, Tracking::Ready, full, false));
    assert_eq!(corrected, (24, Tracking::Used, full, false));
    assert_eq!(sender, (46, Tracking::Ready, full, false));
    bench.readings.navigator.fix = None;
    bench.step();
    let without_a_place = shown(&bench);
    let mut stages = without_a_place.iter().map(|(_, tracking, ..)| *tracking);
    assert!(!stages.any(|tracking| tracking == Tracking::Used));
}

/// There are fifteen places for bars. A satellite of which the receiver knows but the place gives
/// way to one that it hears, wherever that stands in the list.
#[test]
fn the_places_for_bars_go_to_the_satellites_that_are_heard() {
    let mut sky: Vec<_> = (1..=9).map(|prn| seen(prn, Reception::Sought)).collect();
    sky.extend((10..=19).map(|prn| seen(prn, Reception::Used)));
    sky.push(seen(20, Reception::Ready));
    sky.push(seen(46, Reception::Used));
    let mut bench = on_the_page();
    bench.told.navigator = ToNavigator::default().seeing(&sky);
    bench.step();
    let numbers: Vec<_> = shown(&bench)
        .into_iter()
        .map(|(number, ..)| number)
        .collect();
    let expected: Vec<_> = (1..=3).chain(10..=20).chain([46]).collect();
    assert_eq!(numbers, expected);
}

/// What fails outside the display, or in the unit itself, takes its satellites away as well. How far
/// three of them put the place off by where they stand is not told.
#[test]
fn the_navigator_loses_the_satellites_that_a_failure_takes_away() {
    let sky = [2, 5, 7, 9, 13].map(|prn| Satellite {
        elevation_deg: 5.0 * f32::from(prn),
        azimuth_deg: 25.0 * f32::from(prn),
        ..seen(prn, Reception::Used)
    });
    let sky: Vec<_> = sky.into_iter().chain([seen(46, Reception::Used)]).collect();
    let left = |failure| {
        let mut bench = on_the_page();
        bench.told.navigator = ToNavigator::default().seeing(&sky);
        bench.failures.fail(failure);
        bench.step();
        let shown = shown(&bench).into_iter();
        let used: Vec<_> = shown
            .filter(|(_, tracking, ..)| *tracking == Tracking::Used)
            .map(|(number, ..)| number)
            .collect();
        let quality = page(&bench).quality;
        (used, quality.map(|it| it.dilution.is_some()))
    };
    let satellites = |failure| left(Failure::Satellites(failure));
    let all = Vec::from([2, 5, 7, 9, 13]);
    let three = Vec::from([2, 5, 7, 46]);
    let none = (Vec::new(), None);
    assert_eq!(
        satellites(SatelliteFailure::ThreeLeft),
        (three, Some(false))
    );
    assert_eq!(
        satellites(SatelliteFailure::Corrections),
        (all.clone(), Some(true))
    );
    assert_eq!(satellites(SatelliteFailure::Lost), none);
    assert_eq!(left(Failure::Navigator(NavigatorFailure::Position)), none);
    let (used, _) = satellites(SatelliteFailure::Receiver);
    assert_eq!(used, [all, [46].into()].concat(), "that of the display");
}

/// It looks for all of them again, so none has a bar, whatever the display hears.
#[test]
fn a_unit_whose_own_receiver_has_failed_hears_no_satellite() {
    let mut bench = on_the_page();
    bench.told.navigator =
        ToNavigator::default().seeing(&[seen(5, Reception::Ready), seen(24, Reception::Used)]);
    bench
        .failures
        .fail(Failure::Navigator(NavigatorFailure::Position));
    bench.step();
    let sought = |number| (number, Tracking::Searching, 0.0, false);
    assert_eq!(shown(&bench), [5, 24].map(sought));
}

#[test]
fn vertical_uncertainty_uses_reported_height_accuracy_and_falls_back_when_absent() {
    let mut bench = on_the_page();
    let fix = bench.readings.navigator.fix.unwrap();
    bench.readings.navigator.fix = Some(sim3x_avionics::sensed::GpsFix {
        accuracy_ft: 10.0,
        height_accuracy_ft: Some(27.5),
        ..fix
    });
    bench.step();
    let quality = page(&bench).quality.unwrap();
    assert!((quality.horizontal_ft - 10.0).abs() < 1e-9);
    assert!((quality.vertical_ft - 27.5).abs() < 1e-9);

    bench.readings.navigator.fix = Some(sim3x_avionics::sensed::GpsFix {
        accuracy_ft: 10.0,
        height_accuracy_ft: None,
        ..fix
    });
    bench.step();
    let quality = page(&bench).quality.unwrap();
    assert!((quality.vertical_ft - 15.0).abs() < 1e-9);
}
