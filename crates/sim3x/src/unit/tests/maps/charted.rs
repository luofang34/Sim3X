//! What the map takes from the charts, and what is drawn over it.

use sim_glass::{Point, Rect, Rgba8, Theme};

use super::super::album::{set_map, show_page};
use super::super::choosing::opens_list;
use super::super::crew::Crew;
use super::super::drawn::{on_screen, projection};
use super::super::ink::{Fill, Ink, Line, Ring, Word};
use crate::unit::Key;
use crate::unit::act::{Act, Entry, MapAct, NumberFor, Page, Popup, Tabs, Tool};
use crate::unit::state::RANGES_NM;
use sim3x_avionics::demo::{FIELD, VARIATION_DEG};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::settings::{Airways, Shown};

const HIGH_PLATE: Rgba8 = Rgba8::rgb(44, 122, 52);
const ROSE: Rgba8 = Rgba8::rgb(44, 146, 150);
const PROXIMITY: Rgba8 = Rgba8::rgb(255, 40, 40);
const BOLT: Rgba8 = Theme::YELLOW;

fn ink(crew: &Crew) -> Ink {
    Ink::of(crew.frame())
}

/// The plates `word` stands on, from the lowest.
fn plates<'a>(ink: &'a Ink, word: &Word) -> Vec<&'a Fill> {
    let fills = ink.fills.iter().filter(|fill| fill.corners == 4);
    fills
        .filter(|fill| fill.over.contains(word.at) && fill.over.h < 30.0)
        .collect()
}

#[test]
fn a_high_airway_has_its_name_on_green_and_a_low_one_on_black() {
    let mut crew = Crew::aboard();
    let mut seen = |airways, first: char| {
        set_map(&mut crew, |map| map.navaids.airways = airways);
        crew.pass(0.5);
        let ink = ink(&crew);
        let map = projection(&crew).rect;
        let is_route =
            |word: &&Word| word.text.starts_with(first) && word.text[1..].parse::<u16>().is_ok();
        let routes: Vec<&Word> = ink.words_in(map).filter(is_route).collect();
        assert!(!routes.is_empty(), "{first}");
        let plate = |word: &&Word| plates(&ink, word).last().unwrap().colour;
        assert!(routes.iter().all(|word| word.colour == Theme::WHITE));
        routes.iter().map(plate).collect::<Vec<_>>()
    };
    assert!(seen(Airways::High, 'J').iter().all(|c| *c == HIGH_PLATE));
    assert!(seen(Airways::Low, 'V').iter().all(|c| *c == Theme::BLACK));
}

#[test]
fn a_high_airway_is_drawn_in_green_and_a_low_one_in_gray() {
    let mut crew = Crew::aboard();
    let mut drawn = |airways, ends: [&str; 2]| {
        set_map(&mut crew, |map| map.navaids.airways = airways);
        let [from, to] = ends.map(|ident| crew.flier.world.named(ident, FIELD).remove(0).at);
        let place = |part: f64| from.moved(from.course_deg(to), from.distance_nm(to) * part);
        crew.unit.state.map.act(MapAct::Go(place(0.4)));
        crew.unit.state.map.cursor = None;
        crew.pass(0.5);
        let map = projection(&crew);
        let [start, middle, end] = [0.39, 0.4, 0.41].map(|part| on_screen(&map, place(part)));
        let way = (end.x - start.x).hypot(end.y - start.y);
        let off = |at: &Point| {
            ((at.x - middle.x) * (end.y - start.y) - (at.y - middle.y) * (end.x - start.x)) / way
        };
        let past = |at: &Point| {
            (at.x - middle.x) * (end.x - start.x) + (at.y - middle.y) * (end.y - start.y)
        };
        let ink = ink(&crew);
        let lines = ink.lines.iter().filter(|line| {
            let [one, .., other] = &line.points[..] else {
                return false;
            };
            line.points.iter().all(|at| off(at).abs() < 1.5) && past(one) * past(other) < 0.0
        });
        let colours: Vec<_> = lines.map(|line| line.colour).collect();
        let parts = |c: &Rgba8| [c.r, c.g, c.b].map(i32::from);
        let gray = |c: &Rgba8| parts(c).iter().all(|part| (part - parts(c)[1]).abs() < 20);
        let green = |c: &Rgba8| parts(c)[1] > 60 + parts(c)[0].max(parts(c)[2]);
        [colours.iter().any(gray), colours.iter().any(green)]
    };
    let [low, high] = [["TSV", "GAMMA"], ["TSV", "HOTLY"]];
    for (airways, on_low, on_high) in [
        (Airways::Low, [true, false], [false; 2]),
        (Airways::High, [false; 2], [false, true]),
        (Airways::Both, [true, false], [false, true]),
        (Airways::Off, [false; 2], [false; 2]),
    ] {
        assert_eq!(drawn(airways, low), on_low, "{airways:?}");
        assert_eq!(drawn(airways, high), on_high, "{airways:?}");
    }
}

#[test]
fn the_names_of_the_plan_stand_on_plates_the_one_flown_to_in_magenta() {
    let mut crew = Crew::aboard();
    crew.unit.state.map.zoom(-3);
    crew.pass(0.5);
    let (ink, map) = (ink(&crew), projection(&crew).rect);
    let fms = &crew.flier.suite.fms;
    let active = fms.active_index().unwrap();
    let mut seen = 0;
    for (index, planned) in fms.plan.legs.iter().enumerate() {
        let named = |word: &&Word| word.text == planned.ident();
        let Some(word) = ink.words_in(map).find(named) else {
            continue;
        };
        let wanted = if index == active {
            (Theme::MAGENTA, Theme::BLACK)
        } else {
            (Theme::BLACK, Theme::WHITE)
        };
        let plate = plates(&ink, word).last().unwrap().colour;
        assert_eq!((word.colour, plate), wanted, "{}", word.text);
        seen += 1;
    }
    assert!(seen >= 2);
}

#[test]
fn a_station_has_a_compass_rose_of_its_true_size_by_its_magnetic_north() {
    let mut crew = Crew::aboard();
    let station = crew.flier.world.named("TSV", FIELD).remove(0).at;
    crew.unit.state.map.act(MapAct::Go(station));
    crew.unit.state.map.cursor = None;
    crew.pass(0.5);
    let map = projection(&crew);
    let ink = ink(&crew);
    let ticks: Vec<_> = ink
        .lines_of(ROSE)
        .filter(|line| line.points.len() == 2)
        .collect();
    let on_rim = |course: f64| {
        let rim = on_screen(&map, station.moved(course + VARIATION_DEG, 10.0));
        let near = |line: &&&Line| (line.points[0].x - rim.x).hypot(line.points[0].y - rim.y) < 1.5;
        let tick = ticks.iter().find(near)?;
        let [a, b] = [tick.points[0], tick.points[1]];
        Some((a.x - b.x).hypot(a.y - b.y))
    };
    let seen = |course: f64| {
        map.rect
            .inset(2.0)
            .contains(on_screen(&map, station.moved(course + VARIATION_DEG, 10.0)))
    };
    let mut told = 0;
    for step in (0..36).filter(|step| seen(f64::from(*step) * 10.0)) {
        let length = on_rim(f64::from(step) * 10.0);
        let length = length.unwrap_or_else(|| panic!("no tick at {}", step * 10));
        let north = on_rim(0.0).or_else(|| on_rim(90.0)).unwrap();
        if step % 3 == 0 {
            assert!((length - north).abs() < 0.1);
        } else {
            assert!(length < north * 0.7);
        }
        told += 1;
    }
    assert!(told >= 12, "{told}");
}

#[test]
fn the_numbers_of_the_runways_never_cover_each_other() {
    let mut crew = Crew::aboard();
    set_map(&mut crew, |map| {
        map.airports.runway_numbers = Shown::UpTo(200);
        map.airports.runway_extensions = Shown::UpTo(200);
    });
    let mut seen = 0;
    for (range, nm) in RANGES_NM.into_iter().enumerate() {
        crew.unit.state.map.range = range;
        for at in [FIELD, FIELD.moved(60.0, 9.0)] {
            crew.unit.state.map.act(MapAct::Go(at));
            crew.unit.state.map.cursor = None;
            crew.pass(0.1);
            let ink = ink(&crew);
            let map = projection(&crew).rect;
            let number = |word: &&Word| {
                let digits = word.text.trim_end_matches(['L', 'C', 'R']);
                word.colour == Theme::BLACK && digits.len() == 2 && digits.parse::<u8>().is_ok()
            };
            let of = |word: &Word| plates(&ink, word).last().unwrap().over;
            let plates: Vec<Rect> = ink.words_in(map).filter(number).map(of).collect();
            for (index, a) in plates.iter().enumerate() {
                for b in plates.iter().skip(index + 1) {
                    let apart = a.x >= b.right()
                        || b.x >= a.right()
                        || a.y >= b.bottom()
                        || b.y >= a.bottom();
                    assert!(apart, "{a:?} {b:?} at {nm} NM");
                }
            }
            seen += plates.len();
        }
    }
    assert!(seen > 10, "{seen}");
}

#[test]
fn lightning_and_the_circles_of_proximity_go_with_the_last_step_of_map_detail() {
    let mut crew = Crew::aboard();
    crew.key(Key::Menu);
    crew.key(Key::Menu);
    crew.tap(&Act::Instead(Popup::Tool(Tool::UserPoints)));
    crew.tap(&Act::Tab(Tabs::UserPoints, 1));
    let creates = |act: &Act| opens_list(act, "New Proximity Waypoint");
    crew.menu(creates);
    crew.choose("Use Identifier");
    crew.enter("KTST");
    let reach_nm = 2.5;
    crew.tap(&Act::Enter(Entry::Number(NumberFor::ProximityRadius(0))));
    crew.enter("2.5");
    show_page(&mut crew, Page::Map);
    set_map(&mut crew, |map| map.weather.lightning = Shown::UpTo(500));
    let strike = crew.flier.weather.as_ref().unwrap().lightning.of[0];
    crew.unit.state.map.act(MapAct::Go(strike));
    crew.unit.state.map.cursor = None;
    let mut shown = |step| {
        crew.key(Key::Menu);
        crew.tap(&Act::Map(MapAct::Declutter(step)));
        crew.key(Key::Back);
        let mut at = |place| {
            crew.unit.state.map.act(MapAct::Go(place));
            crew.unit.state.map.cursor = None;
            crew.pass(0.5);
            (ink(&crew), on_screen(&projection(&crew), place))
        };
        let near = |a: Point, b: Point| (a.x - b.x).hypot(a.y - b.y) < 10.0;
        let (ink, place) = at(strike);
        let bolt = ink
            .fills
            .iter()
            .any(|f| f.colour == BOLT && near(f.at, place));
        let (ink, place) = at(FIELD);
        let circle = |ring: &&Ring| ring.colour == PROXIMITY && near(ring.at, place);
        let circle = ink.rings.iter().find(circle);
        // As far on the map as the alarm reaches.
        let edge = on_screen(&projection(&crew), FIELD.moved(90.0, reach_nm));
        let circle = circle.is_some_and(|ring| {
            assert!((ring.radius - (edge.x - place.x)).abs() < 1.0, "{ring:?}");
            ring.radius >= 3.0
        });
        [bolt, circle]
    };
    assert_eq!(shown(2), [true, true]);
    assert_eq!(shown(3), [false, false]);
    assert_eq!(shown(0), [true, true]);
}
