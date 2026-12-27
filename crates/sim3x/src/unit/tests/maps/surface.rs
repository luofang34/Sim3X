//! The ground of an airport on the map: its hold lines, hot spots and taxiways.

use sim_glass::{Rect, Rgba8, Theme};

use super::super::crew::Crew;
use super::super::drawn::{on_screen, projection};
use super::super::ink::{Ink, Line};
use super::pointing::{feature, look_near, more, touch};
use super::setting_up::{beneath, range, turn_to};
use crate::unit::Key;
use crate::unit::act::Page;
use sim3x_avionics::demo::FIELD;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{NavDb, SurfaceKind, SurfacePart};

const HOT_SPOT: Rgba8 = Rgba8::rgb(226, 58, 214);
const HOLD_LINE: Rgba8 = Rgba8::rgb(250, 214, 30);
/// A range that shows taxiways, 500 feet.
const CLOSE_NM: f64 = 0.0823;
/// The place of the tab with the airports' settings.
const AIRPORT: usize = 3;

/// The parts of the airport's ground of `kind`.
fn parts(crew: &Crew, kind: SurfaceKind) -> Vec<SurfacePart> {
    let corners = [225.0, 45.0].map(|course| FIELD.moved(course, 1.0));
    let mut parts = crew.flier.world.airport_surface(corners);
    parts.retain(|part| part.kind == kind);
    parts
}

/// The mean of the corners of an area, or the middle of a line.
fn middle(part: &SurfacePart) -> LatLon {
    let corners = &part.outlines[0];
    let count = corners.len() as f64;
    let sum = |get: fn(&LatLon) -> f64| corners.iter().map(get).sum::<f64>();
    LatLon::new(sum(|at| at.lat_deg) / count, sum(|at| at.lon_deg) / count)
}

fn on_map(crew: &Crew, colour: Rgba8) -> Vec<Line> {
    let ink = Ink::of(crew.frame());
    let rect = projection(crew).rect;
    let lines = ink.lines_of(colour);
    let lines = lines.filter(|line| line.points.iter().any(|at| rect.contains(*at)));
    lines.cloned().collect()
}

/// The letters of taxiways on the map.
fn letters(crew: &Crew) -> Vec<String> {
    let ink = Ink::of(crew.frame());
    let names = parts(crew, SurfaceKind::TaxiwayName);
    let words = ink.words_in(projection(crew).rect);
    let known = words.filter(|word| names.iter().any(|part| part.name == word.text));
    known.map(|word| word.text.clone()).collect()
}

/// A map close enough to `at` to show taxiways.
fn close_to(crew: &mut Crew, at: LatLon) {
    look_near(crew, at);
    range(crew, CLOSE_NM);
    crew.pass(0.5);
}

#[test]
fn a_close_map_marks_hold_lines_hot_spots_and_taxiway_letters() {
    let mut crew = Crew::aboard();
    look_near(&mut crew, FIELD);
    let nothing =
        |crew: &Crew| on_map(crew, HOT_SPOT).is_empty() && on_map(crew, HOLD_LINE).is_empty();
    assert!(nothing(&crew) && letters(&crew).is_empty());
    close_to(&mut crew, FIELD);
    let map = projection(&crew);
    let is_at = |line: &Line, places: &[LatLon]| {
        places.iter().all(|at| {
            let at = on_screen(&map, *at);
            let apart = line.points.iter().map(|p| (p.x - at.x).hypot(p.y - at.y));
            apart.fold(f32::INFINITY, f32::min) < 0.5
        })
    };
    let held = on_map(&crew, HOLD_LINE);
    let hold = &parts(&crew, SurfaceKind::HoldLine)[1];
    assert!(
        held.iter().any(|line| is_at(line, &hold.outlines[0])),
        "{held:?}"
    );
    let [outline] = &on_map(&crew, HOT_SPOT)[..] else {
        panic!("one hot spot");
    };
    let spot = &parts(&crew, SurfaceKind::HotSpot)[0];
    assert!(is_at(outline, &spot.outlines[0]));
    assert_eq!(
        outline.points.first(),
        outline.points.last(),
        "it is closed"
    );
    // White letters with a dark edge, once each and not again by the host.
    let ink = Ink::of(crew.frame());
    let word = ink.words.iter().find(|word| word.text == "A2").unwrap();
    assert_eq!((word.colour, word.edge), (Theme::WHITE, Some(Theme::BLACK)));
    assert!(!beneath(&crew).taxiway_names && beneath(&crew).airport_surface);
}

#[test]
fn the_airport_switch_takes_the_ground_of_airports_away() {
    let mut crew = Crew::aboard();
    close_to(&mut crew, FIELD);
    assert!(!letters(&crew).is_empty());
    turn_to(&mut crew, AIRPORT);
    crew.set("Airport Diagrams", "Off");
    crew.key(Key::Back);
    crew.pass(0.5);
    assert!(letters(&crew).is_empty() && on_map(&crew, HOT_SPOT).is_empty());
    assert!(!beneath(&crew).airport_surface && !beneath(&crew).taxiway_names);
    // What is not drawn is not found either.
    let hold = middle(&parts(&crew, SurfaceKind::HoldLine)[1]);
    touch(&mut crew, hold);
    assert_ne!(feature(&crew)[0], "Hold Line");
}

#[test]
fn the_pointer_tells_what_part_of_the_airport_it_is_on() {
    let mut crew = Crew::aboard();
    let cases = [
        (SurfaceKind::HoldLine, 0, ["Hold Line", "RWY 9-27"]),
        (SurfaceKind::HotSpot, 0, ["Hot Spot", "HS1"]),
        (SurfaceKind::TaxiwayName, 1, ["Taxiway", "A"]),
        (SurfaceKind::Ramp, 0, ["Ramp", "Ramp"]),
    ];
    for (kind, index, expected) in cases {
        let at = middle(&parts(&crew, kind)[index]);
        close_to(&mut crew, at);
        touch(&mut crew, at);
        assert_eq!(feature(&crew), expected);
    }
    // Pavement away from its letters is not given a name that the data does not have.
    let [name, ..] = &parts(&crew, SurfaceKind::TaxiwayName)[..] else {
        panic!("letters");
    };
    let beside = middle(name).moved(90.0, 0.1);
    close_to(&mut crew, beside);
    touch(&mut crew, beside);
    assert_eq!(feature(&crew), ["Taxiway", "Taxiway"]);
}

#[test]
fn a_building_has_its_name_on_a_close_map_and_at_the_pointer() {
    let mut crew = Crew::aboard();
    let at = FIELD.moved(180.0, 0.3);
    let corners = [45.0, 135.0, 225.0, 315.0].map(|course| at.moved(course, 0.02));
    crew.flier.world.ground.push(SurfacePart {
        kind: SurfaceKind::Building,
        name: "TERMINAL".to_owned(),
        note: String::new(),
        outlines: vec![corners.to_vec()],
    });
    let shown = |crew: &Crew| {
        let ink = Ink::of(crew.frame());
        let rect = projection(crew).rect;
        let mut words = ink.words_in(rect);
        words
            .find(|word| word.text == "TERMINAL")
            .map(|word| word.at)
    };
    look_near(&mut crew, at);
    assert!(shown(&crew).is_none(), "the map is too wide for it");
    close_to(&mut crew, at);
    let place = on_screen(&projection(&crew), at);
    let word = shown(&crew).unwrap();
    assert!((word.x - place.x).hypot(word.y - place.y) < 2.0, "{word:?}");
    touch(&mut crew, at);
    assert_eq!(feature(&crew), ["Building", "TERMINAL"]);
}

#[test]
fn a_hot_spot_says_what_to_look_out_for() {
    let mut crew = Crew::aboard();
    let spot = parts(&crew, SurfaceKind::HotSpot).remove(0);
    let at = middle(&spot);
    close_to(&mut crew, at);
    touch(&mut crew, at);
    let place = on_screen(&projection(&crew), at);
    let near = Rect::centred(place, 340.0, 240.0);
    let ink = Ink::of(crew.frame());
    assert!(ink.says(near, "Hot Spot HS1"));
    let words: Vec<&str> = ink.words_in(near).map(|word| word.text.as_str()).collect();
    assert!(
        words.join(" ").contains("crossed the hold line"),
        "{words:?}"
    );
    let told = more(&mut crew);
    assert_eq!((told.kind, told.text), ("Hot Spot", spot.note));
}

#[test]
fn the_waypoint_page_shows_the_ground_of_its_airport() {
    let mut crew = Crew::aboard();
    crew.unit.state.show(Page::Waypoint);
    crew.unit.state.looked_up = Some(crew.flier.world.named("KTST", FIELD).remove(0));
    crew.pass(0.5);
    range(&mut crew, CLOSE_NM);
    crew.pass(0.5);
    assert!(letters(&crew).contains(&"A2".to_owned()));
    assert_eq!(on_map(&crew, HOT_SPOT).len(), 1);
    let hold = middle(&parts(&crew, SurfaceKind::HoldLine)[1]);
    touch(&mut crew, hold);
    assert_eq!(feature(&crew), ["Hold Line", "RWY 9-27"]);
}

#[test]
fn the_ground_of_a_crowded_airport_fits_in_its_scene() {
    let mut crew = Crew::aboard();
    // Twice as much as the largest airports have, all of it in view.
    let part = |kind, index: i32, outline: Vec<LatLon>| SurfacePart {
        kind,
        name: format!("T{index}"),
        note: String::new(),
        outlines: vec![outline],
    };
    let place = |index: i32| {
        let [row, column] = [index / 20, index % 20].map(|n| f64::from(n) * 0.018 - 0.18);
        FIELD.moved(0.0, row).moved(90.0, column)
    };
    let circle = |index: i32| {
        let around = (0..200).map(|step| place(index).moved(f64::from(step) * 1.8, 0.1));
        around.collect()
    };
    let ground = &mut crew.flier.world.ground;
    for index in 0..400 {
        let line = vec![place(index), place(index).moved(45.0, 0.01)];
        ground.push(part(SurfaceKind::HoldLine, index, line));
        ground.push(part(SurfaceKind::TaxiwayName, index, vec![place(index)]));
    }
    ground.extend((0..12).map(|index| part(SurfaceKind::HotSpot, index * 30, circle(index * 30))));
    close_to(&mut crew, FIELD);
    assert!(on_map(&crew, HOLD_LINE).len() > 200);
    assert_eq!(on_map(&crew, HOT_SPOT).len(), 13);
    // The letters keep clear of one another.
    let ink = Ink::of(crew.frame());
    let rect = projection(&crew).rect;
    let lettered = ink.words_in(rect).filter(|word| word.text.starts_with('T'));
    let places: Vec<_> = lettered.map(|word| word.at).collect();
    assert!(places.len() > 20);
    for (index, at) in places.iter().enumerate() {
        let mut others = places.iter().skip(index + 1);
        assert!(
            others.all(|other| { (other.x - at.x).abs() > 10.0 || (other.y - at.y).abs() > 14.0 })
        );
    }
}
