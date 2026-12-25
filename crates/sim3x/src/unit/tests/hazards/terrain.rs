//! The terrain page.

use sim_glass::{Rect, Rgba8, Theme, pt};

use sim3x_avionics::command::{Command, Setting};
use sim3x_avionics::demo::{FIELD, World};
use sim3x_avionics::earth::METRES_PER_NM;
use sim3x_avionics::navdata::Obstacle;
use sim3x_avionics::suite::alerts::AlertLevel;
use sim3x_avionics::suite::settings::{CautionElevation, LookAhead, Sensitivity};

use super::super::crew::Crew;
use super::super::drawn::projection;
use super::super::ink::{Fill, Ink, Line, Word};
use crate::unit::Key;
use crate::unit::act::{Act, Page, Popup};
use crate::unit::page::Bands;
use crate::unit::page::layers::{NOT_COVERED, UNSEEN};

/// Yellow of ground near the aircraft's altitude.
const NEAR: Rgba8 = Rgba8::rgb(232, 204, 0);

fn on_page() -> Crew {
    let mut crew = Crew::aboard();
    crew.unit.state.show(Page::Terrain);
    crew.look();
    crew
}

/// Takes `value` for the row `name` of the open menu.
fn choose(crew: &mut Crew, name: &str, value: &str) {
    crew.tap_on(|act| matches!(act, Act::Open(Popup::Choices(c)) if c.title == name));
    let Some(Popup::Choices(choices)) = crew.top().cloned() else {
        panic!("no choices");
    };
    let act = choices.options.iter().find(|(word, _)| word == value);
    crew.tap(&act.unwrap().1);
}

#[test]
fn the_menu_sets_what_the_avionics_warn_by() {
    let mut crew = on_page();
    crew.key(Key::Menu);
    choose(&mut crew, "Caution Elevation", "500ft Below");
    choose(&mut crew, "Look Ahead Time", "120 Seconds");
    crew.tap_on(|act| matches!(act, Act::Open(Popup::Hazard(_))));
    choose(&mut crew, "Obstacles", "Low");
    choose(&mut crew, "Descent Rate", "Off");
    crew.key(Key::Back);
    crew.tap_on(
        |act| matches!(act, Act::Send(Command::Set(Setting::Hazards(s))) if !s.terrain.alerts),
    );
    let setup = crew.flier.suite.settings.hazards.terrain;
    assert_eq!(setup.caution, CautionElevation::Below500);
    assert_eq!(setup.look_ahead, LookAhead::Seconds120);
    let expected = [Sensitivity::High, Sensitivity::Low, Sensitivity::Off];
    assert_eq!(
        [setup.ground, setup.obstacles, setup.descent_rate],
        expected
    );
    assert!(!setup.alerts);
    crew.key(Key::Back);
    assert_eq!(crew.lettered("ALERTS INHIBITED"), 1);
}

#[test]
fn the_side_view_is_put_away_and_the_map_takes_its_place() {
    let mut crew = on_page();
    let small = crew.unit.projection.unwrap().rect.h;
    crew.key(Key::Menu);
    crew.tap_on(
        |act| matches!(act, Act::Send(Command::Set(Setting::Hazards(s))) if !s.terrain.profile),
    );
    assert!(crew.unit.projection.unwrap().rect.h > small * 1.5);
}

#[test]
fn the_colours_and_their_scale_follow_the_caution_elevation_and_the_ground() {
    let mut crew = on_page();
    let altitude = crew.flier.altitude_ft;
    let coloured = |crew: &Crew, below: f64| -> Option<Rgba8> {
        Bands::of(&crew.flier.suite)
            .unwrap()
            .colour(altitude - below)
    };
    assert_eq!(coloured(&crew, 50.0), Some(Theme::RED));
    assert!(coloured(&crew, 900.0).is_some() && coloured(&crew, 1_100.0).is_none());
    let steps = |crew: &Crew| {
        let ink = Ink::of(crew.frame());
        ["-100", "-500", "-1000", "+400"].map(|step| ink.count(step))
    };
    assert_eq!(steps(&crew), [1, 0, 1, 0]);
    crew.flier.suite.settings.hazards.terrain.caution = CautionElevation::Below500;
    crew.look();
    assert!(coloured(&crew, 900.0).is_none());
    assert_eq!(steps(&crew), [1, 1, 0, 0]);
    crew.flier.suite.sensed.on_ground = true;
    crew.look();
    assert_eq!([coloured(&crew, 50.0), coloured(&crew, -300.0)], [None; 2]);
    assert_eq!(coloured(&crew, -450.0), Some(Theme::RED));
    assert_eq!(steps(&crew), [0, 0, 0, 1]);
}

/// The colours of the ground in the upper part of the map while it is all as high, with the
/// aircraft `above_ft` higher.
fn ground_seen_from(above_ft: f64, on_ground: bool) -> Vec<Rgba8> {
    let mut crew = on_page();
    crew.flier.world = World {
        ridge_ft: 4_000.0,
        ..World::default()
    };
    crew.flier.at = FIELD.moved(90.0, 60.0);
    crew.flier.altitude_ft = 4_000.0 + above_ft;
    if on_ground {
        crew.flier.fault = |sensed| sensed.on_ground = true;
    }
    crew.pass(0.1);
    let map = projection(&crew).rect;
    let (upper, _) = map.split_top(map.h * 0.6);
    let mut colours: Vec<Rgba8> = Vec::new();
    for fill in Ink::of(crew.frame()).fills {
        let known = [Theme::RED, NEAR].contains(&fill.colour);
        if known && upper.contains(fill.at) && !colours.contains(&fill.colour) {
            colours.push(fill.colour);
        }
    }
    colours
}

/// Red is ground above the aircraft or less than 100 feet below it, yellow that down to 1000
/// feet below. On the ground only what stands 400 feet above it is red.
#[test]
fn ground_has_the_colour_of_how_far_below_the_aircraft_it_is() {
    for (above_ft, colours) in [
        (-3_000.0, vec![Theme::RED]),
        (-10.0, vec![Theme::RED]),
        (95.0, vec![Theme::RED]),
        (105.0, vec![NEAR]),
        (995.0, vec![NEAR]),
        (1_005.0, vec![]),
    ] {
        assert_eq!(ground_seen_from(above_ft, false), colours, "{above_ft}");
    }
    assert_eq!(ground_seen_from(-395.0, true), []);
    assert_eq!(ground_seen_from(-405.0, true), [Theme::RED]);
}

#[test]
fn every_obstacle_is_lettered_with_its_heights_on_both_maps() {
    let mut crew = on_page();
    let at = crew.flier.at.moved(crew.flier.heading_true, 0.8);
    let obstacle = Obstacle {
        at,
        top_msl_ft: 1_234.0,
        height_ft: 321.0,
        lighted: true,
    };
    crew.unit.cache.around.obstacles = vec![obstacle];
    crew.look();
    assert_eq!(crew.lettered("1234(321)"), 1, "far below the aircraft too");
    let mut at_scale = |page, steps, nm| {
        crew.unit.state.show(page);
        crew.unit.state.map.zoom(steps);
        assert_eq!(crew.unit.state.map.scale_nm(), nm);
        // The display first asks its database what is about at this range.
        crew.look();
        crew.unit.cache.around.obstacles = vec![obstacle];
        crew.look();
        crew.lettered("1234(321)")
    };
    assert_eq!(at_scale(Page::Map, 0, 3.0), 1);
    assert_eq!(
        at_scale(Page::Map, -1, 5.0),
        0,
        "the map shows them up to 3"
    );
    assert_eq!(at_scale(Page::Terrain, -2, 12.0), 1);
    assert_eq!(at_scale(Page::Terrain, -1, 20.0), 0, "this page up to 12");
}

/// The red lines that cross out something from corner to corner.
fn crosses(ink: &Ink) -> Vec<Rect> {
    let diagonal = |line: &&Line| {
        let [from, to] = line.points[..] else {
            return false;
        };
        (to.x - from.x).abs() > 20.0 && (to.y - from.y).abs() > 20.0
    };
    let lines = ink.lines_of(Theme::RED).filter(diagonal);
    lines
        .map(|line| {
            let [from, to] = [line.points[0], line.points[1]];
            let (left, top) = (from.x.min(to.x), from.y.min(to.y));
            Rect::new(left, top, (to.x - from.x).abs(), (to.y - from.y).abs())
        })
        .collect()
}

/// The patches of ground coloured in the upper part of the map, clear of its scale.
fn shaded(crew: &Crew) -> usize {
    let ink = Ink::of(crew.frame());
    let map = projection(crew).rect;
    let (upper, _) = map.split_top(map.h * 0.6);
    let coloured = |fill: &&Fill| [Theme::RED, NEAR].contains(&fill.colour);
    let fills = ink.fills.iter().filter(coloured);
    fills.filter(|fill| upper.contains(fill.at)).count()
}

/// Terrain that cannot be read right is not drawn as if it could.
#[test]
fn nothing_is_coloured_and_no_tower_shown_while_the_terrain_has_failed() {
    let mut crew = on_page();
    crew.flier.altitude_ft = 900.0;
    crew.pass(1.0);
    let towers = |crew: &Crew| {
        let words = Ink::of(crew.frame()).words;
        words.iter().filter(|word| word.text.contains('(')).count()
    };
    assert!(shaded(&crew) > 0 && towers(&crew) > 0);
    crew.flier.fault = |sensed| sensed.terrain_failed = true;
    crew.pass(1.0);
    assert_eq!((shaded(&crew), towers(&crew)), (0, 0));
    let ink = Ink::of(crew.frame());
    let map = projection(&crew).rect;
    let whole = |cross: &&Rect| cross.w > map.w * 0.9 && cross.h > map.h * 0.9;
    assert_eq!(crosses(&ink).iter().filter(whole).count(), 2);
    crew.flier.fault = |_| {};
    crew.pass(1.0);
    assert!(shaded(&crew) > 0 && towers(&crew) > 0);
}

/// The patches in the upper part of the map, clear of its scale, whose height is not known.
fn unknown(crew: &Crew) -> Vec<Fill> {
    let map = projection(crew).rect;
    let (upper, _) = map.split_top(map.h * 0.6);
    let mut fills = Ink::of(crew.frame()).fills;
    fills.retain(|fill| fill.colour == UNSEEN && upper.contains(fill.at));
    fills
}

/// Black is ground far below, and no colour on a map is ground that does not matter. What is
/// not known must look like neither.
#[test]
fn ground_that_is_not_known_has_a_colour_of_its_own_on_the_maps_and_in_the_key() {
    for page in [Page::Terrain, Page::Map] {
        let mut crew = Crew::aboard();
        let mut map = crew.flier.suite.settings.map;
        map.layers.terrain = true;
        crew.flier.send(Command::Set(Setting::Map(map)));
        crew.unit.state.show(page);
        crew.pass(0.1);
        assert!(unknown(&crew).is_empty(), "{page:?}");
        let ink = Ink::of(crew.frame());
        let entry = ink
            .words
            .iter()
            .find(|word| word.text == "No Data")
            .unwrap();
        let mut swatches = ink.fills.iter().filter(|fill| fill.colour == NOT_COVERED);
        let beside = |fill: &Fill| {
            (fill.at.y - entry.at.y).abs() < 1.0 && (0.0..30.0).contains(&(fill.at.x - entry.at.x))
        };
        assert!(swatches.any(beside), "{page:?}");

        let track = crew.flier.suite.sensed.gps.unwrap().track_deg;
        let reach_nm = crew.unit.state.map.range_nm();
        let middle = crew.flier.at.moved(track, reach_nm * 0.7);
        let across_nm = reach_nm * 0.2;
        crew.flier.world.uncharted = vec![(middle, across_nm)];
        crew.pass(21.0);
        let map = projection(&crew);
        let place = map.project(middle.lat_deg, middle.lon_deg);
        let across_px = (across_nm * METRES_PER_NM / map.metres_per_pixel()) as f32;
        let found = unknown(&crew);
        assert!(found.len() > 3, "{page:?}: {}", found.len());
        for fill in found {
            let off = (fill.at.x - place.x).hypot(fill.at.y - place.y);
            assert!(off < across_px * 1.2, "{page:?}: {off} of {across_px}");
        }
        // It is looked at again soon, as the host may just have learnt it.
        crew.flier.world.uncharted.clear();
        crew.pass(2.5);
        assert!(unknown(&crew).is_empty(), "{page:?}");
    }
}

/// The heights named at the left of the side view, and what is filled there as not known.
fn side_view(crew: &Crew) -> (Vec<f64>, Vec<Fill>) {
    let ink = Ink::of(crew.frame());
    let map = projection(crew).rect;
    let under = Rect::new(map.x, map.bottom(), map.w, 400.0);
    let heights = ink.words_in(under).filter(|word| word.at.x < map.x + 60.0);
    let heights = heights.filter_map(|word| word.text.parse().ok()).collect();
    let fills = ink.fills.iter();
    let gaps = fills.filter(|fill| fill.colour == NOT_COVERED && under.contains(fill.at));
    (heights, gaps.cloned().collect())
}

#[test]
fn ground_that_is_not_known_is_a_gap_in_the_side_view_and_no_height_on_its_scale() {
    let mut crew = on_page();
    crew.unit.state.map.zoom(-2);
    crew.flier.world = World {
        ridge_ft: 6_000.0,
        ..World::default()
    };
    // Over the high ground, with nothing but it ahead.
    crew.flier.at = FIELD.moved(90.0, 30.0);
    crew.flier.heading_true = 90.0;
    crew.flier.altitude_ft = 8_000.0;
    crew.pass(0.5);
    let (heights, gaps) = side_view(&crew);
    assert!(gaps.is_empty());
    // As far beneath the aircraft as above it, whatever the ground is.
    let named: Vec<f64> = (5_u8..=11).map(|step| f64::from(step) * 1_000.0).collect();
    assert_eq!(heights, named);

    let track = crew.flier.suite.sensed.gps.unwrap().track_deg;
    crew.flier.world.uncharted = vec![(crew.flier.at.moved(track, 20.0), 5.0)];
    crew.pass(0.1);
    let (with_a_gap, gaps) = side_view(&crew);
    assert_eq!(with_a_gap, heights);
    let [gap] = &gaps[..] else {
        panic!("{gaps:?}");
    };
    let ink = Ink::of(crew.frame());
    let map = projection(&crew).rect;
    // The longer marks beneath the plot stand at each ten miles.
    let marks = ink.lines.iter().filter(|line| {
        let [a, b] = [line.points[0], line.points[1]];
        a.x == b.x && (b.y - a.y - 5.0).abs() < 0.1 && a.y > map.bottom() + 100.0
    });
    let marks: Vec<f32> = marks.map(|line| line.points[0].x).collect();
    assert_eq!(marks.len(), 5, "{marks:?}");
    let mile_px = (marks[4] - marks[0]) / 40.0;
    // Half a mile is a little more than one step of what is looked at.
    let within = |x: f32, nm: f32| (x - (marks[0] + nm * mile_px)).abs() < 0.5 * mile_px;
    assert!(within(gap.over.x, 15.0), "{gap:?}");
    assert!(within(gap.over.right(), 25.0), "{gap:?}");
    assert!(gap.over.y <= map.bottom() + 1.0, "up to the top: {gap:?}");

    // With nothing known at all there is no ground to draw, and still a scale.
    crew.flier.world.uncharted = vec![(FIELD, 10_000.0)];
    crew.pass(0.1);
    let (heights, gaps) = side_view(&crew);
    assert_eq!(gaps.len(), 1);
    assert!(heights.contains(&8_000.0), "{heights:?}");
}

#[test]
fn a_map_that_shows_the_terrain_has_its_scale_crossed_out_without_an_altitude() {
    let mut crew = Crew::aboard();
    crew.unit.state.show(Page::Map);
    crew.look();
    assert!(Ink::of(crew.frame()).count("Scale") == 0);
    let mut map = crew.flier.suite.settings.map;
    map.layers.terrain = true;
    crew.flier.send(Command::Set(Setting::Map(map)));
    crew.pass(0.1);
    let ink = Ink::of(crew.frame());
    let title = ink.words.iter().find(|word| word.text == "Scale").unwrap();
    // The heights stand left of the colours.
    let height = ink.words.iter().find(|word| word.text == "-100").unwrap();
    let red = |fill: &&Fill| fill.colour == Theme::RED && fill.corners == 4;
    let swatches: Vec<_> = ink
        .fills
        .iter()
        .filter(red)
        .filter(|fill| (fill.at.x - title.at.x).abs() < 40.0 && fill.over.w < 20.0)
        .collect();
    assert!(swatches.iter().any(|fill| fill.at.x > height.at.x));
    assert!(crosses(&ink).is_empty());
    crew.flier.fault = |sensed| sensed.gps = None;
    crew.pass(6.0);
    let ink = Ink::of(crew.frame());
    let title = ink.words.iter().find(|word| word.text == "Scale").unwrap();
    let over = crosses(&ink);
    let over = over.iter().filter(|cross| cross.contains(title.at));
    assert_eq!(over.count(), 2);
}

#[test]
fn the_side_view_is_measured_in_whole_steps_with_the_unit_at_both_ends() {
    let mut crew = on_page();
    crew.unit.state.map.zoom(-2);
    crew.look();
    // Half of the 560 pixels of the page, 62 of them to 8 miles.
    let range_nm = crew.unit.state.map.range_nm();
    assert!((range_nm - 36.129).abs() < 1e-3, "{range_nm}");
    let ink = Ink::of(crew.frame());
    let map = crew.unit.projection.unwrap().rect;
    let under = Rect::new(map.x, map.bottom(), map.w, 400.0);
    let axis = |word: &&Word| word.text == "0" && word.at.x > map.x + 60.0;
    let zero = ink.words_in(under).find(axis).unwrap().at;
    let on_row = ink
        .words_in(under)
        .filter(|word| (word.at.y - zero.y).abs() < 5.0);
    let mut on_row: Vec<_> = on_row.collect();
    on_row.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
    let told: Vec<&str> = on_row.iter().map(|word| word.text.as_str()).collect();
    assert_eq!(told, ["0", "n", "m", "10", "20", "30", "40", "n", "m"]);
}

#[test]
fn the_place_of_an_alert_has_a_cross_of_the_colour_of_its_urgency() {
    let (yellow, red) = (Theme::YELLOW, Theme::RED);
    for (altitude_ft, level, colour, not) in [
        (700.0, AlertLevel::Warning, red, yellow),
        (1_250.0, AlertLevel::Caution, yellow, red),
    ] {
        let mut crew = on_page();
        crew.flier.at = FIELD.moved(270.0, 28.5);
        crew.flier.altitude_ft = altitude_ft;
        crew.pass(3.0);
        let alert = crew.flier.suite.hazards.terrain.unwrap();
        assert_eq!(alert.level, level);
        let at = alert.at.unwrap();
        let place = crew
            .unit
            .projection
            .unwrap()
            .project(at.lat_deg, at.lon_deg);
        let ink = Ink::of(crew.frame());
        let arms = |colour| {
            let over = |line: &&Line| {
                let [a, b] = [line.points[0], line.points[1]];
                let mid = pt((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                line.points.len() == 2 && (mid.x - place.x).hypot(mid.y - place.y) < 0.5
            };
            ink.lines_of(colour).filter(over).count()
        };
        assert_eq!([arms(colour), arms(not)], [2, 0], "{level:?}");
    }
}
