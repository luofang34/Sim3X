//! The ground of the airports on the map (sec. 8.7; fig. 8-49 and 8-50).

use avionics_base::earth::FEET_PER_NM;
use avionics_base::navdata::{Runway, RunwayEnd, RunwayLights, RunwaySurface, SurfaceKind};
use sim_glass::{Rgba8, pt};
use sim3x_chart::surface::Part;
use sim3x_navigator::{PanTouch, Screen, Spot};

use super::*;

/// What pilots are told of the hot spot.
pub(super) const NOTE: &str = "Aircraft have crossed the hold line of runway 31 here.";
/// The letters of the taxiways and the name of a building, with their places in feet to the east
/// and to the north of the bench.
const LETTERS: [(&str, [f64; 2]); 2] = [("A", [500.0, 500.0]), ("B", [-600.0, 300.0])];
const BUILDING: (&str, [f64; 2]) = ("TOWER", [900.0, -300.0]);
/// The hot spot from its south-western corner to the north-eastern one.
const HOT: [[f64; 2]; 2] = [[-300.0, -900.0], [300.0, -500.0]];
const RUNWAY_FT: f64 = 3_000.0;

const HOT_LINE: Rgba8 = Rgba8::rgb(226, 58, 214);
const CHOSEN: Rgba8 = Rgba8::rgb(255, 190, 255);
const PLATE: Rgba8 = Rgba8::rgb(36, 45, 94);

/// A piece of the ground: what it is, its name and its outlines.
pub(super) type Piece = (SurfaceKind, &'static str, [Vec<LatLon>; 1]);

fn at([east_ft, north_ft]: [f64; 2]) -> LatLon {
    let north = HERE.moved(0.0, north_ft / FEET_PER_NM);
    north.moved(90.0, east_ft / FEET_PER_NM)
}

fn corners([[west, south], [east, north]]: [[f64; 2]; 2]) -> Vec<LatLon> {
    let corners = [[west, south], [west, north], [east, north], [east, south]];
    corners.map(at).to_vec()
}

pub(super) fn pieces() -> Vec<Piece> {
    let (tower, [east, north]) = BUILDING;
    let tower_at = [[east - 100.0, north - 50.0], [east + 100.0, north + 50.0]];
    let mut pieces = vec![
        (SurfaceKind::HotSpot, "HS 2", [corners(HOT)]),
        (SurfaceKind::Building, tower, [corners(tower_at)]),
    ];
    let letters = LETTERS.map(|(name, place)| (SurfaceKind::TaxiwayName, name, [vec![at(place)]]));
    pieces.extend(letters);
    pieces
}

pub(super) fn parts(pieces: &[Piece]) -> impl Iterator<Item = Part<'_, Vec<LatLon>>> {
    pieces.iter().map(|(kind, name, outlines)| Part {
        kind: *kind,
        name,
        outlines,
    })
}

pub(super) fn hot_spot(pieces: &[Piece]) -> &[Vec<LatLon>] {
    let mut pieces = pieces.iter();
    let hot = pieces.find(|(kind, ..)| *kind == SurfaceKind::HotSpot);
    &hot.unwrap().2
}

/// A runway from the south-east to the north-west, to the north of the bench.
pub(super) fn runway() -> Runway<'static> {
    let half_nm = RUNWAY_FT / 2.0 / FEET_PER_NM;
    let ends = [("13", 135.0), ("31", 315.0)].map(|(ident, course_deg)| RunwayEnd {
        ident,
        threshold: at([0.0, 1_500.0]).moved(course_deg + 180.0, half_nm),
        course_deg,
        elevation_ft: 214.0,
        displaced_ft: 0.0,
        traffic: None,
    });
    Runway {
        length_ft: RUNWAY_FT,
        width_ft: 150.0,
        surface: RunwaySurface::Hard,
        lights: RunwayLights::None,
        ends,
    }
}

/// Whether the `screen` has a map that shows the ground of the airports.
pub(in super::super) fn are_shown(screen: &Screen) -> bool {
    pan::shown(screen).is_some_and(|page| page.shows.grounds())
}

/// How often the map is made to look closer until all of the airport can be told apart: its scale is
/// 1,000 feet long then.
const CLOSER: usize = 9;

/// The map of an aircraft at the airport.
pub(super) fn taxiing() -> Bench {
    let mut bench = zoomed(near::surrounded(|_| {}), Zoom::In, CLOSER);
    bench.wait(0.25);
    bench
}

/// The same with the pointer at the hot spot.
pub(super) fn at_hot_spot() -> Bench {
    let mut bench = taxiing();
    bench.things_there = 3;
    let [[west, south], [east, north]] = HOT;
    let middle = pan::place(at([west.midpoint(east), south.midpoint(north)]));
    let to = Spot {
        latitude: middle.latitude,
        longitude: middle.longitude,
    };
    for touch in [PanTouch::Point(to), PanTouch::Next, PanTouch::Next] {
        bench.act(Action::Touch(Touch::Map(MapTouch::Pan(touch))));
        bench.wait(0.25);
    }
    bench
}

fn project(map: &MapProjection, place: [f64; 2]) -> sim_glass::Point {
    let at = at(place);
    map.project(at.lat_deg, at.lon_deg)
}

/// Fig. 8-49: runways with their numbers, taxiways with their letters.
#[test]
fn the_ground_of_an_airport_is_lettered_where_it_lies() {
    let frame = picture(&taxiing());
    let map = ground(&frame).1;
    let page = Ink::of(&frame);
    for (name, place) in LETTERS.into_iter().chain([BUILDING]) {
        let word = page.word(name).over.centre();
        let there = project(&map, place);
        assert!(is_near(word.x.into(), there.x.into()), "{name}");
        let mut plates = page.fills.iter().filter(|fill| fill.colour == PLATE);
        assert!(plates.any(|plate| plate.over.contains(word)), "{name}");
    }
    let runway = runway().ends.map(|end| {
        let at = end.threshold;
        map.project(at.lat_deg, at.lon_deg)
    });
    let is_pavement = |line: &&Shape| {
        let middle = pt(
            f32::midpoint(runway[0].x, runway[1].x),
            f32::midpoint(runway[0].y, runway[1].y),
        );
        let at = line.over.centre();
        is_near(at.x.into(), middle.x.into()) && is_near(at.y.into(), middle.y.into())
    };
    assert!(page.strokes.iter().filter(is_pavement).count() >= 2);
    assert!(page.says("13") && page.says("31"));
}

/// Sec. 8.7, "SafeTaxi" of the settings: up to the range that the crew has set.
#[test]
fn farther_out_and_when_switched_off_the_ground_is_gone() {
    let detail = |bench: &Bench| {
        let frame = picture(bench);
        let page = Ink::of(&frame);
        let MapContent::TopDown(view) = &frame.maps().next().unwrap().content else {
            panic!("no ground");
        };
        let detail = view.detail;
        (detail.airport_surface, page.says("TOWER"))
    };
    let close = taxiing();
    assert_eq!(detail(&close), (true, true));
    assert_eq!(detail(&zoomed(close, Zoom::Out, CLOSER)), (false, false));
    let mut off = near::surrounded(|setup| setup.aviation.taxiways = None);
    off = zoomed(off, Zoom::In, CLOSER);
    off.wait(0.25);
    assert_eq!(detail(&off), (false, false));
}

/// Where no database has the letters of the taxiways, those of the ground beneath stand there.
#[test]
fn the_letters_of_the_taxiways_do_not_stand_twice() {
    let names_beneath = |has_near: bool| {
        let mut bench = taxiing();
        bench.has_near = has_near;
        let frame = picture(&bench);
        let MapContent::TopDown(view) = &frame.maps().next().unwrap().content else {
            panic!("no ground");
        };
        view.detail.taxiway_names
    };
    assert_eq!([true, false].map(names_beneath), [false, true]);
}

/// Sec. 8.7.2 and fig. 8-50.
#[test]
fn a_hot_spot_that_is_chosen_tells_what_happens_there() {
    let of = |colour: Rgba8, page: &Ink| {
        let lines = page.strokes.iter().filter(|line| line.colour == colour);
        lines.map(|line| line.over).collect::<Vec<_>>()
    };
    let still = ink(&taxiing());
    assert_eq!(of(HOT_LINE, &still).len(), 1);
    assert!(of(CHOSEN, &still).is_empty());
    let bench = at_hot_spot();
    let frame = picture(&bench);
    let (map, screen) = (ground(&frame).1, on_screen(MAP));
    let page = Ink::of(&frame);
    let [outline] = of(CHOSEN, &page)[..] else {
        panic!("not one line");
    };
    let [low, high] = HOT.map(|place| project(&map, place));
    assert!(is_near(
        outline.centre().x.into(),
        f64::from(low.x.midpoint(high.x))
    ));
    assert!(is_near(
        outline.centre().y.into(),
        f64::from(low.y.midpoint(high.y))
    ));
    assert!(page.word("Hot Spot Info").over.right() < pan::KEYS_END);
    assert!(page.word("HS 2").over.right() < pan::KEYS_END);
    let lines = page
        .words
        .iter()
        .filter(|word| NOTE.contains(word.text.as_str()));
    let lines: Vec<_> = lines.filter(|word| word.text.len() > 8).collect();
    let told = lines.iter().map(|word| word.text.as_str());
    assert_eq!(told.collect::<Vec<_>>().join(" "), NOTE);
    for line in lines {
        assert!(lies_in(line.over, screen), "{line:?}");
        assert!(line.over.x > pan::KEYS_END, "{line:?}");
    }
    // The note stands there and the key does nothing more.
    let thing = Touch::Map(MapTouch::Pan(PanTouch::Thing));
    assert!(touches(&bench).iter().all(|(touch, _)| *touch != thing));
}
