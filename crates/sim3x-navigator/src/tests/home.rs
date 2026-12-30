use super::*;

fn names(bench: &Bench) -> [[&'static str; 4]; 2] {
    match bench.page() {
        PageView::Home(view) => view
            .rows
            .map(|row| row.map(|key| key.map_or("", HomeKey::as_str))),
        other => panic!("{other:?}"),
    }
}

const FIRST: [&str; 4] = ["Map", "Traffic", "Terrain", "Weather"];
const SECOND: [&str; 4] = ["Default NAV", "Flight Plan", "PROC", "Nearest"];
const THIRD: [&str; 4] = ["Waypoint Info", "Services", "Utilities", "System"];

// NHM-001 to NHM-004, NUN-021, NUN-022
#[test]
fn two_rows_of_four_keys_are_in_view_and_down_brings_the_third() {
    let mut bench = Bench::new();
    let refused = Err(Refused::KeyInhibited);
    let ways = |bench: &Bench| match bench.view().right {
        Right::Scroll(keys) => [keys.up(), keys.down()],
        other => panic!("{other:?}"),
    };
    assert_eq!(names(&bench), [FIRST, SECOND]);
    assert_eq!(ways(&bench), [false, true]);
    assert_eq!(bench.touch(Touch::Up), refused);
    bench.touch(Touch::Down).unwrap();
    assert_eq!(names(&bench), [SECOND, THIRD]);
    assert_eq!(ways(&bench), [true, false]);
    assert_eq!(bench.touch(Touch::Down), refused);
    bench.touch(Touch::Up).unwrap();
    assert_eq!(names(&bench), [FIRST, SECOND]);
}

// NUN-003, NUN-004
#[test]
fn a_page_stands_between_its_keys_at_the_left_and_what_belongs_to_it_at_the_right() {
    let mut bench = Bench::testing();
    bench.touch(Touch::FuelOnBoard).unwrap();
    let view = bench.view();
    let left = Left {
        key: Some(LeftKey::SetCapacities),
        messages: None,
        back: Some(BackKey::Back),
    };
    assert_eq!((view.left, view.right), (left, Right::Enter));
    assert_eq!(LeftKey::SetCapacities.as_str(), "Set Full/Tabs");
    let bench = Bench::new();
    let left = Left {
        key: None,
        messages: Some(MessageKey { blinks: false }),
        back: None,
    };
    assert_eq!(bench.view().left, left);
}

// NUN-021
#[test]
fn a_list_that_is_dragged_stops_at_its_ends() {
    let mut bench = Bench::new();
    for (by, rows) in [
        (i32::MAX, [SECOND, THIRD]),
        (0, [SECOND, THIRD]),
        (i32::MIN, [FIRST, SECOND]),
    ] {
        bench.touch(Touch::Drag(by)).unwrap();
        assert_eq!(names(&bench), rows);
    }
}

// NHM-006
#[test]
fn traffic_terrain_weather_and_services_open_their_pages() {
    let mut bench = Bench::new();
    type Case = (HomeKey, fn(PageView) -> bool);
    let cases: [Case; 4] = [
        (HomeKey::Traffic, |p| {
            matches!(p, PageView::Hazards(HazardsView::Traffic(_)))
        }),
        (HomeKey::Terrain, |p| {
            matches!(p, PageView::Hazards(HazardsView::Terrain(_)))
        }),
        (HomeKey::Weather, |p| {
            matches!(p, PageView::Hazards(HazardsView::Weather(_)))
        }),
        (HomeKey::Services, |p| {
            matches!(p, PageView::Hazards(HazardsView::Services(_)))
        }),
    ];
    for (key, matches_page) in cases {
        bench.press(Key::Home).unwrap();
        if key == HomeKey::Services {
            bench.touch(Touch::Down).unwrap();
        }
        bench.touch(Touch::Home(key)).unwrap();
        assert!(matches_page(bench.page()), "{key:?}: {:?}", bench.page());
        assert_eq!(bench.view().notice, None);
    }
}

// NUN-015, NUN-019
#[test]
fn home_leads_there_from_any_page_and_leaves_no_way_back() {
    let mut bench = Bench::new();
    assert_eq!(bench.touch(Touch::Back), Err(Refused::KeyInhibited));
    bench.touch(Touch::Messages).unwrap();
    assert_eq!(bench.view().left.back, Some(BackKey::Back));
    bench.press(Key::Home).unwrap();
    assert!(bench.is_home());
    assert_eq!(bench.view().left.back, None);
}

// NUN-019
#[test]
fn back_leads_to_the_page_before_as_it_was() {
    let mut bench = Bench::new();
    bench.touch(Touch::Down).unwrap();
    bench.touch(Touch::Messages).unwrap();
    bench.touch(Touch::Back).unwrap();
    assert_eq!(names(&bench), [SECOND, THIRD]);
}
