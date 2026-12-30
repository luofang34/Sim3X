//! The satellites on the navigator (190-01004-03 Rev. P, "GPS Status Page").

use alloc::vec::Vec;

use sim3x_avionics::sensed::{Reception, Satellite};
use sim3x_navigator::{Action, HomeKey, PageView, Screen, Setup, SystemKey, Touch, Tracking, View};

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

/// The number of each satellite on the page, how far the unit is with it, the height of its bar and
/// whether it has a D.
fn shown(bench: &Bench) -> Vec<(u8, Tracking, f64, bool)> {
    let page = match bench.stack.navigator().unwrap().screen() {
        Some(Screen::Page(View {
            page: PageView::GpsStatus(page),
            ..
        })) => page,
        other => panic!("{other:?}"),
    };
    let satellites = page.satellites.into_iter().flatten();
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
            (19, Tracking::Ready, full, false),
            (24, Tracking::Used, full, true),
            (46, Tracking::Used, full, true),
        ]
    );
    bench.readings.navigator.fix.as_mut().unwrap().augmented = false;
    bench.step();
    let [.., corrected, sender] = shown(&bench)[..] else {
        panic!("too few");
    };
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
