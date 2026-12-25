//! The map beside what a page or a window tells of a place.

use sim_glass::{MapContent, MapProjection, Point, Rect, Rgba8, Theme};

use sim3x_avionics::earth::{LatLon, wrap_180};
use sim3x_avionics::navdata::{NavPoint, PointKind, Traffic, UserSymbol};

use super::album::show_page;
use super::crew::Crew;
use super::ink::Ink;
use super::waypoints::look_up;
use crate::unit::Key;
use crate::unit::act::waypoint_tab::RUNWAYS;
use crate::unit::act::{Act, Nearest, Page, Popup, Tabs};
use crate::unit::popup::area;

/// The arrow heads of a traffic pattern.
const ARROW: Rgba8 = Rgba8::rgb(0, 224, 255);

/// Where the ground is drawn beneath the page or the window, and how it lies.
fn ground(crew: &Crew) -> MapProjection {
    let mut maps = crew.frame().maps().filter(|map| map.id == "page");
    let map = maps.next().expect("a map");
    assert!(maps.next().is_none());
    let MapContent::TopDown(view) = &map.content else {
        panic!("not from above")
    };
    view.projection
}

/// Where a place is on it, if it is in sight.
fn seen(map: &MapProjection, at: LatLon) -> Option<Point> {
    let at = map.project(at.lat_deg, at.lon_deg);
    map.rect.contains(at).then_some(at)
}

fn look_at_runways(crew: &mut Crew, ident: &str) {
    look_up(crew, ident);
    crew.tap(&Act::Tab(Tabs::Waypoint, RUNWAYS));
}

#[test]
fn every_page_of_what_is_nearest_has_a_map_that_shows_the_nearest() {
    let mut crew = Crew::aboard();
    let here = |crew: &Crew| crew.flier.suite.sensed.gps.unwrap().at;
    let mut stored = NavPoint::new(
        "MINE".to_owned(),
        PointKind::User,
        here(&crew).moved(200.0, 31.0),
    );
    stored.symbol = UserSymbol::Waypoint;
    crew.flier.suite.fms.user_points.push(stored.clone());
    let pages = [
        Nearest::Airport,
        Nearest::Weather,
        Nearest::Vor,
        Nearest::Ndb,
        Nearest::Fix,
        Nearest::VisualPoint,
        Nearest::User,
        Nearest::City,
        Nearest::Centre,
        Nearest::FlightService,
        Nearest::Airspace,
    ];
    for page in pages {
        show_page(&mut crew, Page::Nearest(page));
        let map = ground(&crew);
        assert!(seen(&map, here(&crew)).is_some(), "{page:?}: the aircraft");
        let nearest = match page {
            Nearest::Airport => crew.unit.cache.airports.first().map(|a| a.point.at),
            Nearest::User => Some(stored.at),
            Nearest::Weather | Nearest::Airspace => None,
            _ => crew.unit.cache.nearest.first().map(|point| point.at),
        };
        if let Some(at) = nearest {
            assert!(seen(&map, at).is_some(), "{page:?}: the nearest");
        }
        assert!(crew.offers(|act| *act == Act::ZoomBeside(1)), "{page:?}");
    }
}

#[test]
fn a_map_beside_a_list_has_a_range_of_its_own() {
    let mut crew = Crew::aboard();
    let page = crew.unit.state.map.scale_nm();
    show_page(&mut crew, Page::Nearest(Nearest::Vor));
    let zoom = |crew: &Crew| ground(crew).zoom;
    let fits = zoom(&crew);
    crew.tap(&Act::ZoomBeside(1));
    let closer = zoom(&crew);
    assert!(closer > fits + 0.3);
    crew.tap(&Act::ZoomBeside(-1));
    assert!((zoom(&crew) - fits).abs() < 0.05);
    // Past the closest there is nothing to take back.
    for _ in 0..40 {
        crew.tap(&Act::ZoomBeside(1));
    }
    let closest = zoom(&crew);
    crew.tap(&Act::ZoomBeside(-1));
    assert!(zoom(&crew) < closest - 0.3);
    // Another page begins with what fits, and the map page is as it was.
    show_page(&mut crew, Page::Nearest(Nearest::Ndb));
    show_page(&mut crew, Page::Nearest(Nearest::Vor));
    assert!((zoom(&crew) - fits).abs() < 0.05);
    assert!((crew.unit.state.map.scale_nm() - page).abs() < f64::EPSILON);
}

#[test]
fn direct_to_shows_the_way_there_beside_a_page_and_over_the_instruments() {
    for split in [true, false] {
        let mut crew = Crew::aboard();
        if !split {
            crew.tap(&Act::ToggleSplit);
        }
        let to = crew.flier.suite.fms.leg.clone().unwrap().to;
        let to = to.point().unwrap();
        crew.key(Key::DirectTo);
        assert_eq!(crew.top(), Some(&Popup::Direct));
        let map = ground(&crew);
        let here = crew.flier.suite.sensed.gps.unwrap().at;
        for at in [here, to.at] {
            assert!(seen(&map, at).is_some(), "split: {split}");
        }
        let window = area(&crew.flier.suite);
        assert!(window.contains(map.rect.centre()));
        // The ground of the small map it covers would lie over its own.
        let over = |id: &str| {
            let mut maps = crew.frame().maps().filter(|map| map.id == id);
            maps.any(|map| window.contains(map.rect.centre()))
        };
        assert!(!over("inset-0") && !over("inset-1"), "split: {split}");
        let ink = Ink::of(crew.frame());
        assert!(ink.words_in(map.rect).any(|word| word.text == to.ident));
        // No instrument is seen through the window before the ground is there.
        let covers = |over: Rect| {
            let sides = [over.x <= map.rect.x, over.right() >= map.rect.right()];
            let ends = [over.y <= map.rect.y, over.bottom() >= map.rect.bottom()];
            sides == [true; 2] && ends == [true; 2]
        };
        let mut fills = ink.fills.iter();
        let covered = fills.any(|fill| fill.colour == Theme::BLACK && covers(fill.over));
        assert!(split || covered);
        crew.key(Key::Back);
        assert_eq!((crew.top(), crew.unit.state.split), (None, split));
    }
}

#[test]
fn direct_to_nothing_shows_where_the_aircraft_is() {
    let mut crew = Crew::aboard();
    let clear = sim3x_avionics::suite::fms::PlanCommand::Clear;
    crew.flier.send(sim3x_avionics::Command::Plan(clear));
    crew.pass(0.2);
    crew.key(Key::DirectTo);
    let here = crew.flier.suite.sensed.gps.unwrap().at;
    assert!(seen(&ground(&crew), here).is_some());
}

#[test]
fn the_runways_lie_on_a_map_that_shows_the_whole_of_them() {
    let mut crew = Crew::aboard();
    look_at_runways(&mut crew, "KCOL");
    let map = ground(&crew);
    let airport = crew.unit.cache.detail("KCOL").unwrap().airport.clone();
    assert_eq!(airport.runways.len(), 2);
    for end in airport.runways.iter().flat_map(|runway| &runway.ends) {
        assert!(seen(&map, end.threshold).is_some(), "{}", end.ident);
    }
    let ink = Ink::of(crew.frame());
    // Its own range is on the scale: 9,500 feet of runway are not to be read at the map
    // page's three miles.
    assert!(ink.words_in(map.rect).any(|word| word.text == "0.5"));
    assert!(ink.words_in(map.rect).any(|word| word.text == "KCOL"));
    crew.tap(&Act::ZoomBeside(-1));
    assert!(ground(&crew).zoom < map.zoom);
    look_at_runways(&mut crew, "KABL");
    look_at_runways(&mut crew, "KCOL");
    assert!((ground(&crew).zoom - map.zoom).abs() < 0.05);
}

#[test]
fn the_pattern_turns_to_the_side_that_is_published_for_each_end() {
    let mut crew = Crew::aboard();
    look_at_runways(&mut crew, "KTST");
    let runway = crew.unit.cache.detail("KTST").unwrap().airport.runways[0].clone();
    // One end turns left and the other right: both patterns are on one side of the runway.
    let turns = runway.ends.each_ref().map(|end| end.traffic);
    assert_eq!(turns, [Some(Traffic::Left), Some(Traffic::Right)]);
    let map = ground(&crew);
    let ink = Ink::of(crew.frame());
    let arrows = ink.fills.iter().filter(|fill| fill.colour == ARROW);
    let arrows: Vec<Point> = arrows.map(|fill| fill.at).collect();
    assert_eq!(arrows.len(), 2);
    let ends = runway.ends.each_ref();
    let [from, to] = ends.map(|end| seen(&map, end.threshold).unwrap());
    for arrow in arrows {
        // Left of the way from the first end to the second.
        let along = (to.x - from.x, to.y - from.y);
        let off = (arrow.x - from.x, arrow.y - from.y);
        assert!(along.0 * off.1 - along.1 * off.0 < 0.0, "{arrow:?}");
    }
}

/// The options of the flight display put a pointer on the compass to the airport that is best
/// to glide to, which need not be the nearest.
#[test]
fn a_bearing_pointer_leads_to_the_best_airport() {
    let mut crew = Crew::aboard();
    crew.hold(Key::Back);
    crew.key(Key::Menu);
    crew.set("Bearing Pointer 1", "Best Airport");
    crew.key(Key::Back);
    // How far the aircraft glides is surveyed every few seconds.
    crew.pass(6.0);
    let suite = &crew.flier.suite;
    let best = suite.glide.pointed.as_ref().expect("an airport in reach");
    let here = suite.sensed.gps.unwrap().at;
    let pointer = &suite.nav.bearings[0];
    assert_eq!(pointer.ident, best.ident);
    let magnetic = here.course_deg(best.at) - suite.flight.variation_deg;
    let off = wrap_180(pointer.bearing_deg.unwrap() - magnetic);
    assert!(off.abs() < 0.5, "{off}");
    assert!((pointer.distance_nm.unwrap() - here.distance_nm(best.at)).abs() < 0.05);
    let ink = Ink::of(crew.frame());
    let far = format!("{:.1}", pointer.distance_nm.unwrap());
    assert_eq!((ink.count(&far), ink.count("BEST")), (1, 0));
    assert!(ink.count(&best.ident) >= 1);
}
