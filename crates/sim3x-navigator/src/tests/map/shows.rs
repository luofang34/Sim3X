//! What the map shows at its range (tables 8-7 to 8-10 and 8-18).

use super::*;

/// What a map shows with `change` made to what a new unit has.
fn shows(range: MapRange, change: impl FnOnce(&mut MapSetup)) -> MapShows {
    let mut setup = MapSetup::default();
    change(&mut setup);
    MapShows::new(setup, range)
}

fn usual(range: MapRange) -> MapShows {
    shows(range, |_| {})
}

/// The longest range at which `is_shown` holds.
fn up_to(is_shown: impl Fn(&MapShows) -> bool, change: impl Fn(&mut MapSetup)) -> &'static str {
    let mut ranges = MapRange::all().rev();
    let found = ranges.find(|range| is_shown(&shows(*range, &change)));
    let found = found.map_or("never", MapRange::as_str);
    let all_below = ranges.all(|range| is_shown(&shows(range, &change)));
    assert!(all_below, "not at every range below {found}");
    found
}

// Table 8-8
#[test]
fn a_large_airport_is_shown_twice_and_four_times_as_far_as_others() {
    let of = |feet: f64, has_tower: bool| up_to(|it| it.airport(feet, has_tower), |_| {});
    assert_eq!(of(8_100.0, false), "25 NM");
    assert_eq!(of(8_099.0, false), "10 NM");
    assert_eq!(of(5_000.0, false), "10 NM");
    assert_eq!(of(4_999.0, true), "10 NM");
    assert_eq!(of(4_999.0, false), "5 NM");
    assert_eq!(up_to(MapShows::airports, |_| {}), "25 NM");
    assert_eq!(up_to(MapShows::heliports, |_| {}), "5 NM");
    assert_eq!(
        up_to(MapShows::heliports, |it| it.aviation.heliports = false),
        "never"
    );
}

// Table 8-7
#[test]
fn waypoints_are_shown_up_to_the_ranges_of_the_crew() {
    use WaypointKind::*;
    let of = |kind| up_to(|it| it.waypoints(kind), |_| {});
    let expected = ["25 NM", "4 NM", "10 NM", "5 NM", "4 NM", "5 NM"];
    assert_eq!(
        [Airport, Intersection, Vor, Ndb, Visual, User].map(of),
        expected
    );
    let wider = up_to(
        |it| it.waypoints(Vor),
        |it| it.aviation.vors = Some(MapRange::Nm100),
    );
    assert_eq!(wider, "100 NM");
    let off = up_to(|it| it.waypoints(Vor), |it| it.aviation.vors = None);
    assert_eq!(off, "never");
    assert_eq!(up_to(MapShows::extensions, |_| {}), "5 NM");
}

// Table 8-7
#[test]
fn the_ground_of_the_airports_is_shown_only_close_by() {
    assert_eq!(up_to(MapShows::grounds, |_| {}), "1 NM");
    let wider = |it: &mut MapSetup| it.aviation.taxiways = Some(MapRange::Nm5);
    assert_eq!(up_to(MapShows::grounds, wider), "5 NM");
    let off = |it: &mut MapSetup| it.aviation.taxiways = None;
    assert_eq!(up_to(MapShows::grounds, off), "never");
    let grounds = |left_out| shows(MapRange::Nm1, |it| it.declutter = left_out).grounds();
    assert_eq!([0, 1, 2, 3].map(grounds), [true, true, true, false]);
}

// Sec. 8.1.1.3
#[test]
fn airways_are_those_that_the_crew_wants() {
    for (airways, expected) in [
        (MapAirways::Off, [false, false]),
        (MapAirways::Low, [true, false]),
        (MapAirways::High, [false, true]),
        (MapAirways::All, [true, true]),
    ] {
        assert_eq!(
            shows(MapRange::Nm25, |it| it.airways = airways).airways(),
            expected
        );
        assert_eq!(
            shows(MapRange::Nm40, |it| it.airways = airways).airways(),
            [false; 2]
        );
    }
}

// Table 8-10
#[test]
fn airspaces_have_ranges_of_their_own() {
    let of = |kind: Airspace| up_to(|it| it.airspaces(kind), |_| {});
    let found: Vec<_> = Airspace::ALL.iter().map(|kind| of(*kind)).collect();
    assert_eq!(
        found,
        ["75 NM", "15 NM", "10 NM", "100 NM", "15 NM", "100 NM"]
    );
    assert_eq!(up_to(MapShows::airspace_limits, |_| {}), "25 NM");
}

#[test]
fn airspaces_that_begin_too_high_are_left_out() {
    assert!(usual(MapRange::Nm5).is_low_enough(60_000.0));
    let low = shows(MapRange::Nm5, |it| {
        it.airspace.below = AirspacesBelow::Ft9000
    });
    assert_eq!(
        [8_999.0, 9_000.0].map(|feet| low.is_low_enough(feet)),
        [true, false]
    );
}

// Sec. 8.1.2.4
#[test]
fn a_smart_map_has_those_far_above_and_below_in_gray() {
    let smart = shows(MapRange::Nm5, |it| it.airspace.is_smart = true);
    let far = |own_ft: f64| smart.is_far_away([3_000.0, 9_000.0], own_ft);
    // 1,000 ft at sea level, 1,180 ft at 1,800 ft, and 2,000 ft from 10,000 ft on.
    assert_eq!(
        [0.0, 1_700.0, 1_900.0, 5_000.0].map(far),
        [true, true, false, false]
    );
    assert_eq!(
        [10_900.0, 11_000.0, 11_100.0].map(far),
        [false, false, true]
    );
    assert!(!usual(MapRange::Nm5).is_far_away([3_000.0, 9_000.0], 40_000.0));
}

// Table 8-18
#[test]
fn the_slider_takes_things_away_step_by_step() {
    let least = |is_shown: &dyn Fn(&MapShows) -> bool| {
        let levels = 0..=MapSetup::LEAST;
        let with = levels.filter(|level| {
            let shows = shows(MapRange::Ft2500, |it| {
                it.declutter = *level;
                it.airways = MapAirways::All;
            });
            is_shown(&shows)
        });
        with.count()
    };
    let only_first: [&dyn Fn(&MapShows) -> bool; 3] =
        [&MapShows::roads, &MapShows::cities, &MapShows::borders];
    assert_eq!(only_first.map(least), [1; 3]);
    assert_eq!(least(&|it| it.waypoints(WaypointKind::Vor)), 2);
    assert_eq!(least(&|it| it.airspaces(Airspace::ClassD)), 2);
    assert_eq!(least(&|it| it.airspaces(Airspace::Other)), 2);
    assert_eq!(least(&|it| it.airspaces(Airspace::Restricted)), 3);
    assert_eq!(least(&|it| it.airspaces(Airspace::Military)), 3);
    assert_eq!(least(&|it| it.airport(1_000.0, false)), 3);
    assert_eq!(least(&|it| it.airways() == [true; 2]), 4);
    assert_eq!(least(&MapShows::water), 4);
}

/// Assumed: what the words 'Least' to 'Most' do.
#[test]
fn land_with_more_detail_is_shown_further() {
    let of = |amount: MapAmount| up_to(MapShows::roads, |it| it.land.roads = amount);
    let found: Vec<_> = MapAmount::ALL.iter().map(|amount| of(*amount)).collect();
    assert_eq!(found, ["never", "1 NM", "2.5 NM", "5 NM", "10 NM", "15 NM"]);
}

// Fig. 8-3
#[test]
fn the_slider_has_four_places() {
    let mut bench = mapping();
    touch(&mut bench, MapTouch::Menu).unwrap();
    for level in [3, 0, 2] {
        touch(&mut bench, MapTouch::LeaveOut(level)).unwrap();
        assert_eq!(bench.page(), PageView::Map(MapView::Menu(level)));
    }
    assert_eq!(touch(&mut bench, MapTouch::LeaveOut(4)), REFUSED);
    bench.touch(Touch::Back).unwrap();
    assert!(!shown(&bench).shows.waypoints(WaypointKind::Vor));
}
