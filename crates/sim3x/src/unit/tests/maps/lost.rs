//! The map while the satellites give no position.

use sim_glass::{Rect, Theme, pt};

use super::super::album::{set_map, show_page};
use super::super::crew::Crew;
use super::super::drawn::{on_screen, projection};
use super::super::failing::{cross, crossed, ends, keys_lie_over};
use super::super::ink::{Ink, Line};
use crate::unit::act::{Act, MapAct, Page};
use sim3x_avionics::navdata::Obstacle;
use sim3x_avionics::suite::settings::MapOrientation;

/// A crew that loses the satellites on `page`.
fn losing(page: Page) -> Crew {
    let mut crew = Crew::aboard();
    set_map(&mut crew, |map| map.orientation = MapOrientation::TrackUp);
    show_page(&mut crew, page);
    crew.pass(2.0);
    crew.flier.gps = false;
    crew
}

#[test]
fn a_map_stays_where_the_aircraft_was_last_known_to_be_and_crosses_it_out() {
    for page in [Page::Map, Page::Charts, Page::Terrain, Page::Weather] {
        let mut crew = losing(page);
        let last = crew.flier.suite.sensed.gps.unwrap().at;
        let before = projection(&crew);
        assert!(!Ink::of(crew.frame()).says(before.rect, "GPS"), "{page:?}");
        crew.pass(20.0);
        let map = projection(&crew);
        // The terrain page gives the place of its side view to the map.
        assert_eq!(map.up_true_deg, before.up_true_deg, "{page:?}");
        assert!((map.zoom - before.zoom).abs() < 0.01, "{page:?}");
        assert!(map == before || page == Page::Terrain, "{page:?}");
        let ink = Ink::of(crew.frame());
        let at = on_screen(&map, last);
        let word = ink
            .words_in(map.rect)
            .find(|word| word.text == "GPS" && word.colour == Theme::YELLOW)
            .unwrap();
        assert!((word.at.x - at.x).hypot(word.at.y - at.y) < 1.0, "{page:?}");
        // Two red lines meet over the aircraft.
        let over = ink.lines_of(Theme::RED).filter(|line| {
            let [a, b] = [line.points[0], line.points[1]];
            let middle = pt((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            (middle.x - at.x).hypot(middle.y - at.y) < 1.0
        });
        assert_eq!(over.count(), 2, "{page:?}");
    }
}

#[test]
fn a_map_without_satellites_can_still_be_moved_and_follows_again_with_them() {
    let mut crew = losing(Page::Map);
    crew.pass(5.0);
    let range = crew.unit.state.map.range_nm();
    crew.tap(&Act::Map(MapAct::Zoom(1)));
    assert!(crew.unit.state.map.range_nm() < range);
    crew.flier.gps = true;
    crew.pass(5.0);
    let here = crew.flier.suite.sensed.gps.unwrap().at;
    let map = projection(&crew);
    let at = on_screen(&map, here);
    assert!((at.x - map.rect.centre().x).abs() < 1.0, "{at:?}");
    assert!(!Ink::of(crew.frame()).says(map.rect, "GPS"));
}

/// Every obstacle has its heights beside it, so they tell whether it is there.
#[test]
fn no_obstacle_stays_on_a_map_without_a_position() {
    for page in [Page::Map, Page::Terrain] {
        let mut crew = losing(page);
        crew.unit.state.map.zoom(4);
        crew.flier.gps = true;
        crew.pass(1.0);
        let obstacle = Obstacle {
            at: crew.flier.at.moved(crew.flier.heading_true, 0.3),
            top_msl_ft: 1_234.0,
            height_ft: 321.0,
            lighted: true,
        };
        crew.flier.world.obstacles = vec![obstacle];
        let mut seen = |gps: bool| {
            crew.flier.gps = gps;
            crew.pass(5.0);
            let at = on_screen(&projection(&crew), obstacle.at);
            crew.finger(&[at]);
            let touched = crew.lettered("Obstacle") > 0;
            crew.finger(&[]);
            [crew.lettered("1234(321)") > 0, touched]
        };
        assert_eq!(seen(true), [true; 2], "{page:?}");
        assert_eq!(seen(false), [false; 2], "{page:?}");
        assert_eq!(seen(true), [true; 2], "{page:?}: they are back");
    }
}

#[test]
fn the_side_view_gives_its_place_to_the_map_while_there_is_no_height() {
    for page in [Page::Map, Page::Terrain] {
        let mut crew = losing(page);
        set_map(&mut crew, |map| map.profile_view = true);
        let mut place = |[gps, readable]: [bool; 2]| {
            crew.flier.gps = gps;
            crew.flier.fault = if readable {
                |_| {}
            } else {
                |s| s.terrain_failed = true
            };
            crew.pass(5.0);
            projection(&crew).rect
        };
        let [parted, whole] = [[true, true], [false, true]].map(&mut place);
        let [again, unread] = [[true, true], [true, false]].map(&mut place);
        assert!(whole.h > 1.9 * parted.h, "{page:?}: {whole:?}, {parted:?}");
        assert_eq!(unread, whole, "{page:?}: the terrain aboard cannot be read");
        let beside = |rect: Rect| [rect.x, rect.y, rect.w];
        assert_eq!(beside(whole), beside(parted), "{page:?}");
        assert_eq!(again, parted, "{page:?}: it is back with the height");
    }
}

/// The page takes the side view away for as long as there is no height, and not the crew's wish.
#[test]
fn a_side_view_that_was_put_away_stays_away_when_the_height_comes_back() {
    let wishes = |crew: &Crew| {
        let settings = &crew.flier.suite.settings;
        [settings.map.profile_view, settings.hazards.terrain.profile]
    };
    for shown in [true, false] {
        for page in [Page::Map, Page::Terrain] {
            let mut crew = losing(page);
            crew.flier.gps = true;
            crew.flier.suite.settings.hazards.terrain.profile = shown;
            set_map(&mut crew, |map| map.profile_view = shown);
            crew.pass(2.0);
            let before = projection(&crew).rect;
            crew.flier.gps = false;
            crew.pass(5.0);
            assert_eq!(wishes(&crew), [shown; 2], "{page:?}");
            let without = projection(&crew).rect;
            assert_eq!(without == before, !shown, "{page:?}");
            crew.flier.gps = true;
            crew.pass(5.0);
            assert_eq!(wishes(&crew), [shown; 2], "{page:?}");
            assert_eq!(projection(&crew).rect, before, "{page:?}");
        }
    }
}

#[test]
fn the_terrain_page_is_crossed_out_without_a_height() {
    let mut crew = losing(Page::Terrain);
    assert!(!crossed(crew.frame(), ends(projection(&crew).rect)));
    crew.pass(5.0);
    let map = projection(&crew).rect;
    assert!(crossed(crew.frame(), ends(map)));
    // The keys lie over the cross, as in the guide, and still work.
    let ink = Ink::of(crew.frame());
    let cross = cross(&ink, ends(map)).unwrap();
    assert_eq!(cross.map(|line| ink.lines[line].width), [11.0; 2]);
    assert!(keys_lie_over(&crew, cross));
    // It goes over the small scale too, which has a cross of its own on the other map only.
    let title = ink.words.iter().find(|word| word.text == "Scale").unwrap();
    let scale = Rect::centred(title.at, 100.0, 200.0);
    let on_scale = |line: &&Line| line.points.iter().all(|at| scale.contains(*at));
    assert_eq!(ink.lines_of(Theme::RED).filter(on_scale).count(), 0);
    let range = crew.unit.state.map.range_nm();
    crew.tap(&Act::Map(MapAct::Zoom(1)));
    assert!(crew.unit.state.map.range_nm() < range);
}
