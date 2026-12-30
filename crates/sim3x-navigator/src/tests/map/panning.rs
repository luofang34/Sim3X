//! The map that the crew has moved, with a pointer on it (190-01004-03 Rev. P, sec. 5.5, 8.2 and
//! 8.3).

use super::*;
use crate::tests::plan::place;

fn spot(latitude: f64, longitude: f64) -> Spot {
    Spot {
        latitude: Latitude::new(latitude).unwrap(),
        longitude: Longitude::new(longitude).unwrap(),
    }
}

fn pan(bench: &mut Bench, touch: PanTouch) -> Result<(), Refused> {
    bench.touch(Touch::Map(MapTouch::Pan(touch)))
}

/// A unit whose crew has touched the map at `at`.
fn pointing(at: Spot) -> Bench {
    let mut bench = mapping();
    pan(&mut bench, PanTouch::Point(at)).unwrap();
    bench
}

fn moved(bench: &Bench) -> PanView {
    shown(bench).pan.unwrap()
}

/// Somebody tells the unit that `count` things lie at its pointer, and what the one is for which
/// it asks: 12 miles away on a true bearing of 80 degrees.
fn tell(bench: &mut Bench, count: usize, thing: Option<MapThing>) {
    let asked = bench.unit.asks_pointed().unwrap();
    bench.inputs.page = Some(PageAnswer::Pointed(Pointed {
        asked,
        count,
        thing,
        distance: Miles::new(12.0).ok(),
        bearing: Direction::new(80.0).ok(),
    }));
    bench.wait(STEP_S);
}

fn airspace(name: &str) -> AirspaceSector {
    AirspaceSector {
        name: Text::new(name).unwrap(),
        sign: Text::new("MOA").unwrap(),
        switch: Some(Airspace::Military),
        limits_ft: [8_000.0, 18_000.0],
    }
}

/// The waypoint on the page for a direct course.
fn direct_to(bench: &mut Bench) -> Waypoint {
    bench.press(Key::DirectTo).unwrap();
    match bench.page() {
        PageView::Planning(PlanPageView::Direct(DirectView::Waypoint { chosen, .. })) => {
            chosen.unwrap()
        }
        page => panic!("{page:?}"),
    }
}

// Sec. 8.2, steps 1, 4 and 5
#[test]
fn a_touch_moves_the_pointer_and_a_finger_that_goes_on_the_map() {
    let mut bench = mapping();
    let here = report();
    let here = spot(here.latitude.get(), here.longitude.get());
    assert_eq!(shown(&bench).pan, None);
    let there = spot(40.02, -75.01);
    pan(&mut bench, PanTouch::Point(there)).unwrap();
    assert_eq!(moved(&bench).pointer, there);
    assert_eq!(shown(&bench).looks.unwrap().centre, here);
    let far = spot(41.0, -76.0);
    pan(&mut bench, PanTouch::Move(far)).unwrap();
    assert_eq!(moved(&bench).pointer, far);
    let looks = shown(&bench).looks.unwrap();
    assert_eq!(looks.centre, far);
    assert_eq!(looks.at, (here.latitude, here.longitude), "the aircraft");
    pan(&mut bench, PanTouch::Point(there)).unwrap();
    assert_eq!(shown(&bench).looks.unwrap().centre, far);
    bench.touch(Touch::Back).unwrap();
    assert_eq!(shown(&bench).pan, None);
    assert_eq!(shown(&bench).looks.unwrap().centre, here);
    // One movement of the finger is enough to begin.
    pan(&mut bench, PanTouch::Move(far)).unwrap();
    assert_eq!(shown(&bench).looks.unwrap().centre, far);
}

// Fig. 8-38
#[test]
fn the_corners_give_way_to_the_keys_and_the_others_stay() {
    let mut bench = mapping();
    assert!(shown(&bench).corners.iter().any(Option::is_some));
    let frame = bench.view();
    pan(&mut bench, PanTouch::Point(spot(40.0, -75.0))).unwrap();
    assert_eq!(shown(&bench).corners, [None; 4]);
    assert_eq!(bench.view().left, frame.left);
    assert_eq!(bench.view().right, frame.right);
    zoom(&mut bench, Zoom::Out).unwrap();
    assert_eq!(moved(&bench).pointer, spot(40.0, -75.0));
    touch(&mut bench, MapTouch::Menu).unwrap();
    assert!(matches!(bench.page(), PageView::Map(MapView::Menu(_))));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(moved(&bench).pointer, spot(40.0, -75.0));
}

// Fig. 8-38 and 8-40
#[test]
fn it_tells_how_far_away_the_pointer_is_and_what_lies_there() {
    let mut bench = pointing(spot(40.0, -75.2));
    let asked = bench.unit.asks_pointed().unwrap();
    assert_eq!((asked.at, asked.nth), (spot(40.0, -75.2), 0));
    assert!((asked.within_nm - 2.0).abs() < 1e-9, "at a scale of 5");
    let view = moved(&bench);
    let known = (view.bearing, view.distance, view.key, view.has_next);
    assert_eq!(known, (None, None, None, false), "nobody has told it yet");
    let airport = MapThing::Waypoint(place("KBTV", "").waypoint);
    tell(&mut bench, 1, Some(airport));
    let view = moved(&bench);
    assert_eq!(view.bearing.unwrap().direction.get(), 90.0, "of a compass");
    assert_eq!(view.distance, Miles::new(12.0).ok());
    assert_eq!(view.key, Some(PanKey::Info(airport)));
    assert_eq!(view.key.unwrap().as_str(), "Waypoint Info");
    tell(&mut bench, 0, None);
    assert_eq!(moved(&bench).key, Some(PanKey::Create));
    // What was told of one place does not hold at another.
    pan(&mut bench, PanTouch::Point(spot(40.0, -75.3))).unwrap();
    assert_eq!(moved(&bench).key, None);
}

// Sec. 8.2, step 2
#[test]
fn next_leads_through_all_that_lies_there_and_begins_again() {
    let mut bench = pointing(spot(40.0, -75.2));
    let lucin = MapThing::Airspace(airspace("LUCIN A"));
    tell(&mut bench, 1, Some(lucin));
    assert!(!moved(&bench).has_next);
    assert_eq!(pan(&mut bench, PanTouch::Next), REFUSED);
    for nth in [1, 2, 0, 1] {
        tell(&mut bench, 3, Some(lucin));
        assert!(moved(&bench).has_next);
        pan(&mut bench, PanTouch::Next).unwrap();
        assert_eq!(bench.unit.asks_pointed().unwrap().nth, nth);
    }
    pan(&mut bench, PanTouch::Point(spot(40.0, -75.3))).unwrap();
    assert_eq!(bench.unit.asks_pointed().unwrap().nth, 0);
}

// Sec. 8.2, step 3, and sec. 8.3.2
#[test]
fn the_first_key_opens_the_page_of_what_lies_there() {
    let at = spot(40.0, -75.2);
    let mut bench = pointing(at);
    assert_eq!(pan(&mut bench, PanTouch::Thing), REFUSED);
    let airport = place("KBTV", "").waypoint;
    tell(&mut bench, 2, Some(MapThing::Waypoint(airport)));
    pan(&mut bench, PanTouch::Thing).unwrap();
    assert_eq!(bench.unit.asks_about(), Some(airport));
    assert_eq!(bench.unit.asks_pointed(), None);
    assert_eq!(pan(&mut bench, PanTouch::Next), REFUSED);
    bench.touch(Touch::Back).unwrap();
    assert_eq!(moved(&bench).pointer, at);
    let lucin = airspace("LUCIN A");
    tell(&mut bench, 1, Some(MapThing::Airspace(lucin)));
    assert_eq!(moved(&bench).key.unwrap().as_str(), "Airspace Info");
    pan(&mut bench, PanTouch::Thing).unwrap();
    assert_eq!(bench.unit.asks_airspace(), Some(lucin));
    bench.touch(Touch::Back).unwrap();
    tell(&mut bench, 0, None);
    pan(&mut bench, PanTouch::Thing).unwrap();
    let Some(UserSearch::Draft(None, draft)) = bench.unit.asks_user() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!((draft.before, draft.entered), (Some(at), None));
}

// Sec. 8.7.2: what is told of it stands on the map.
#[test]
fn the_key_for_a_hot_spot_has_no_page_behind_it() {
    let mut bench = pointing(spot(40.0, -75.2));
    let hot = MapThing::HotSpot(HotSpotName::new("HS 1").unwrap());
    tell(&mut bench, 1, Some(hot));
    let key = moved(&bench).key.unwrap();
    assert_eq!((key, key.as_str()), (PanKey::Info(hot), "Hot Spot Info"));
    assert_eq!(pan(&mut bench, PanTouch::Thing), REFUSED);
    assert_eq!(moved(&bench).key, Some(key));
}

// Sec. 5.5
#[test]
fn the_key_for_a_direct_course_takes_the_place_at_the_pointer() {
    let at = spot(40.0, -75.2);
    let mut bench = pointing(at);
    let airport = place("KBTV", "").waypoint;
    tell(&mut bench, 2, Some(MapThing::Waypoint(airport)));
    assert_eq!(direct_to(&mut bench), airport);
    // Neither an airspace nor a hot spot is a place to fly to.
    let hot = MapThing::HotSpot(HotSpotName::new("HS 1").unwrap());
    let space = MapThing::Airspace(airspace("LUCIN A"));
    for thing in [None, Some(space), Some(hot)] {
        let mut bench = pointing(at);
        tell(&mut bench, usize::from(thing.is_some()), thing);
        let there = direct_to(&mut bench);
        assert_eq!(there.ident.as_str(), "MAPWPT");
        assert_eq!(there.kind, WaypointKind::User);
        assert_eq!(
            (there.latitude, there.longitude),
            (at.latitude, at.longitude)
        );
    }
}

#[test]
fn the_plan_cannot_be_changed_on_the_map_yet() {
    let mut bench = pointing(spot(40.0, -75.2));
    assert_eq!(pan(&mut bench, PanTouch::EditPlan), REFUSED);
    assert_eq!(bench.view().notice, Some(Notice::NotAvailable));
}

#[test]
fn without_a_position_there_is_no_map_to_move() {
    let mut bench = mapping();
    bench.inputs.satellites.report = None;
    bench.wait(STEP_S);
    let there = PanTouch::Point(spot(40.0, -75.2));
    assert_eq!(pan(&mut bench, there), REFUSED);
    assert_eq!(bench.unit.map_sight(), None);
}

#[test]
fn whoever_has_the_databases_learns_where_the_map_looks_while_it_is_shown() {
    let mut bench = Bench::new();
    assert_eq!(bench.unit.map_sight(), None);
    bench.touch(Touch::Home(HomeKey::Map)).unwrap();
    let sight = bench.unit.map_sight().unwrap();
    let here = report();
    let here = spot(here.latitude.get(), here.longitude.get());
    assert_eq!((sight.centre, sight.reach_nm), (here, 22.5));
    zoom(&mut bench, Zoom::Out).unwrap();
    let far = spot(41.0, -76.0);
    pan(&mut bench, PanTouch::Move(far)).unwrap();
    let sight = bench.unit.map_sight().unwrap();
    assert_eq!((sight.centre, sight.reach_nm), (far, 33.75));
    touch(&mut bench, MapTouch::Menu).unwrap();
    assert_eq!(bench.unit.map_sight(), None);
}
