//! The range that the map chooses itself ("Auto Zoom"), and which way is up.

use super::super::plan::guidance::leg;
use super::super::plan::text;
use super::*;

/// The aircraft flies to a waypoint so many `miles` away.
fn leads(bench: &mut Bench, miles: f64) {
    let mut leg = leg();
    leg.guidance.as_mut().unwrap().distance = Miles::new(miles).ok();
    bench.inputs.leg = Some(leg);
    bench.wait(STEP_S);
}

/// The range, and whether the map has chosen it.
fn range(bench: &Bench) -> (&'static str, bool) {
    let page = shown(bench);
    (page.range.as_str(), page.is_auto)
}

fn flying() -> Bench {
    let mut bench = mapping();
    flies(&mut bench, 120.0, 100.0);
    bench
}

#[test]
fn the_range_goes_down_with_the_distance_to_the_next_waypoint() {
    let mut bench = flying();
    assert_eq!(range(&bench), ("5 NM", false));
    // The ring round the aircraft is two scales away, and the ends are 25 and 1.5 miles.
    for (miles, expected) in [
        (180.0, "25 NM"),
        (50.0, "25 NM"),
        (30.0, "15 NM"),
        (29.0, "15 NM"),
        (8.0, "4 NM"),
        (3.1, "2.5 NM"),
        (3.0, "1.5 NM"),
        (0.2, "1.5 NM"),
    ] {
        leads(&mut bench, miles);
        assert_eq!(range(&bench), (expected, true), "{miles}");
    }
}

#[test]
fn it_goes_no_further_than_the_crew_lets_it() {
    let mut bench = flying();
    let mut kept = bench.unit.memory();
    kept.settings.map.own.zooms_within = [MapRange::Nm5, MapRange::Nm10];
    let inputs = bench.inputs;
    bench = Bench::of(kept, setup());
    bench.inputs = inputs;
    bench.touch(Touch::Home(HomeKey::Map)).unwrap();
    for (miles, expected) in [(90.0, "10 NM"), (1.0, "5 NM")] {
        leads(&mut bench, miles);
        assert_eq!(range(&bench), (expected, true));
    }
}

#[test]
fn a_range_of_the_crew_stays_until_the_next_leg() {
    let mut bench = flying();
    leads(&mut bench, 30.0);
    zoom(&mut bench, Zoom::Out).unwrap();
    zoom(&mut bench, Zoom::Out).unwrap();
    bench.wait(STEP_S);
    assert_eq!(range(&bench), ("40 NM", false));
    leads(&mut bench, 8.0);
    assert_eq!(range(&bench), ("40 NM", false));
    bench.inputs.leg.as_mut().unwrap().to.ident = text("KBOI");
    bench.wait(STEP_S);
    assert_eq!(range(&bench), ("4 NM", true));
}

#[test]
fn it_takes_over_again_where_both_have_the_same_range() {
    let mut bench = flying();
    leads(&mut bench, 30.0);
    zoom(&mut bench, Zoom::In).unwrap();
    bench.wait(STEP_S);
    assert_eq!(range(&bench), ("10 NM", false));
    leads(&mut bench, 20.0);
    assert_eq!(range(&bench), ("10 NM", true));
    leads(&mut bench, 8.0);
    assert_eq!(range(&bench), ("4 NM", true));
}

#[test]
fn it_takes_over_again_in_the_air() {
    let mut bench = mapping();
    flies(&mut bench, 120.0, 10.0);
    leads(&mut bench, 30.0);
    zoom(&mut bench, Zoom::In).unwrap();
    bench.wait(STEP_S);
    assert_eq!(range(&bench), ("0.75 NM", false));
    flies(&mut bench, 120.0, 60.0);
    assert_eq!(range(&bench), ("15 NM", true));
}

#[test]
fn on_the_ground_it_shows_the_taxiways() {
    let mut bench = mapping();
    flies(&mut bench, 120.0, 5.0);
    assert_eq!(range(&bench), ("1 NM", true), "without a plan too");
    leads(&mut bench, 30.0);
    assert_eq!(range(&bench), ("1 NM", true));
    assert!(shown(&bench).shows.grounds());
    flies(&mut bench, 120.0, 60.0);
    assert_eq!(range(&bench), ("15 NM", true));
    assert!(!shown(&bench).shows.grounds());
    let mut kept = bench.unit.memory();
    kept.settings.map.aviation.taxiways = None;
    let inputs = bench.inputs;
    bench = Bench::of(kept, setup());
    bench.inputs = inputs;
    bench.touch(Touch::Home(HomeKey::Map)).unwrap();
    flies(&mut bench, 120.0, 5.0);
    assert_eq!(range(&bench), ("15 NM", true), "it shows none");
}

#[test]
fn switched_off_and_on_again_it_takes_over() {
    let mut bench = flying();
    leads(&mut bench, 30.0);
    zoom(&mut bench, Zoom::In).unwrap();
    let item = MapTouch::Item(MapItem::Own(OwnItem::ZoomsItself));
    for step in [MapTouch::Menu, MapTouch::Setup, item] {
        touch(&mut bench, step).unwrap();
    }
    bench.wait(STEP_S);
    let back = |bench: &mut Bench| {
        for _ in 0..2 {
            bench.touch(Touch::Back).unwrap();
        }
    };
    back(&mut bench);
    leads(&mut bench, 8.0);
    assert_eq!(range(&bench), ("10 NM", false));
    for step in [MapTouch::Menu, MapTouch::Setup, item] {
        touch(&mut bench, step).unwrap();
    }
    bench.wait(STEP_S);
    back(&mut bench);
    assert_eq!(range(&bench), ("4 NM", true));
}

// Sec. 8.1.2.1
#[test]
fn north_track_or_nose_is_up_as_the_crew_wants_it() {
    let mut kept = memory();
    for (orientation, words, up) in [
        (Orientation::North, "NORTH UP", None),
        (Orientation::Track, "TRK UP", Some(120.0)),
        (Orientation::Heading, "HDG UP", Some(125.0)),
    ] {
        kept.settings.map.own.orientation = orientation;
        kept.settings.map.own.north_up_from = None;
        let mut bench = Bench::of(kept, setup());
        bench.inputs.heading = Direction::new(135.0).ok();
        bench.inputs.variation.deg = Some(-10.0);
        bench.touch(Touch::Home(HomeKey::Map)).unwrap();
        flies(&mut bench, 120.0, 100.0);
        assert_eq!(shown(&bench).up.as_str(), words);
        assert_eq!(directions(&bench), [up, Some(125.0)]);
        // 'North Up Above' is off.
        while zoom(&mut bench, Zoom::Out).is_ok() {}
        assert_eq!(shown(&bench).up.as_str(), words);
    }
}

// Fig. 8-17
#[test]
fn the_track_reaches_as_far_as_the_aircraft_goes_in_that_time() {
    let mut kept = memory();
    for (vector, miles) in [
        (TrackVector::Off, None),
        (TrackVector::Seconds30, Some(1.0)),
        (TrackVector::Minutes20, Some(40.0)),
    ] {
        kept.settings.map.own.vector = vector;
        let mut bench = Bench::of(kept, setup());
        bench.touch(Touch::Home(HomeKey::Map)).unwrap();
        flies(&mut bench, 80.0, 120.0);
        let ahead = shown(&bench).looks.unwrap().ahead;
        assert_eq!(
            ahead,
            miles.map(|miles| (Direction::new(80.0).unwrap(), miles))
        );
        flies(&mut bench, 80.0, 0.0);
        assert_eq!(shown(&bench).looks.unwrap().ahead, None);
    }
}

// Fig. 8-1 and 8-45: the ring has a word of its own for how far away it is.
#[test]
fn the_ring_is_two_scales_away_at_every_range() {
    let mut bench = mapping();
    while zoom(&mut bench, Zoom::In).is_ok() {}
    loop {
        let range = shown(&bench).range;
        let (figure, unit) = range.of_ring().split_once(' ').unwrap();
        let far: f64 = figure.parse().unwrap();
        let miles = if unit == "NM" {
            far
        } else {
            far * 0.3048 / 1_852.0
        };
        let expected = range.nautical_miles() * MapRange::SCALES_IN_RING;
        assert!((miles - expected).abs() < 1e-3, "{range:?}");
        if zoom(&mut bench, Zoom::Out).is_err() {
            break;
        }
    }
}
