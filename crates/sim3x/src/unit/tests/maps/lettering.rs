//! Whether what is lettered and drawn on a map can be read there.

use sim_glass::{Point, Rgba8, Theme, pt};

use super::super::album::set_map;
use super::super::crew::Crew;
use super::super::drawn::projection;
use super::super::ink::{Fill, Ink, Line, Word};
use crate::unit::act::MapAct;
use crate::unit::state::RANGES_NM;
use sim3x_avionics::demo::FIELD;
use sim3x_avionics::navdata::{AirportSize, Usage};
use sim3x_avionics::suite::settings::{Airways, DetailLevel, MapOrientation, MapType, Shown};

/// The least contrast at which small letters are read with ease.
const READ: f32 = 4.5;

/// How much one colour stands out from another: 1 not at all, 21 black from white.
fn contrast(one: Rgba8, other: Rgba8) -> f32 {
    let part = |part: u8| {
        let part = f32::from(part) / 255.0;
        if part <= 0.04 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    };
    let bright = |Rgba8 { r, g, b, .. }: Rgba8| {
        0.2126 * part(r) + 0.7152 * part(g) + 0.0722 * part(b) + 0.05
    };
    let (one, other) = (bright(one), bright(other));
    one.max(other) / one.min(other)
}

/// What is seen of `colour` on white ground.
fn over_white(Rgba8 { r, g, b, a }: Rgba8) -> Rgba8 {
    let part = |part: u8| 255 - (u32::from(255 - part) * u32::from(a) / 255) as u8;
    Rgba8::rgb(part(r), part(g), part(b))
}

/// Looks at the map at each range from close by to far out.
fn at_each_range(crew: &mut Crew, mut look: impl FnMut(&Crew, &Ink)) {
    for range in 0..RANGES_NM.len() {
        crew.unit.state.map.range = range;
        crew.pass(0.5);
        look(crew, &Ink::of(crew.frame()));
    }
}

fn near(a: Point, b: Point, [x, y]: [f32; 2]) -> bool {
    (a.x - b.x).abs() < x && (a.y - b.y).abs() < y
}

#[test]
fn everything_lettered_on_a_white_map_stands_out_from_it() {
    let mut crew = Crew::aboard();
    set_map(&mut crew, |map| {
        map.map_type = MapType::Ifr;
        map.navaids.airways = Airways::Both;
        map.plan_info = true;
    });
    for orientation in [MapOrientation::NorthUp, MapOrientation::TrackUp] {
        set_map(&mut crew, |map| map.orientation = orientation);
        at_each_range(&mut crew, |crew, ink| {
            let map = projection(crew);
            let range = crew.unit.state.map.scale_nm();
            for word in ink.words_in(map.rect) {
                let Word {
                    text,
                    at,
                    colour,
                    edge,
                    ..
                } = word;
                // A plate or a symbol, not the ground of a whole window.
                let beneath = |fill: &Fill| fill.over.w < 250.0 && fill.over.contains(*at);
                let mut fills = ink.fills.iter().filter(|fill| beneath(fill));
                // Letters stand out from their edge, and with it from the ground.
                let edge = edge.unwrap_or(Theme::WHITE);
                let shows = [*colour, edge].map(|ink| contrast(ink, Theme::WHITE) > READ);
                let read = contrast(*colour, edge) > READ && shows.contains(&true)
                    || fills.any(|fill| contrast(*colour, over_white(fill.colour)) > READ);
                assert!(read, "{text} in {colour:?} at {range} NM");
            }
        });
    }
}

#[test]
fn other_aircraft_are_white_with_a_dark_edge_on_every_map() {
    let mut crew = Crew::aboard();
    let mut heights = |map_type| {
        set_map(&mut crew, |map| map.map_type = map_type);
        crew.pass(0.5);
        let ink = Ink::of(crew.frame());
        let words = ink.words_in(projection(&crew).rect);
        let heights = words.filter(|word| word.text.starts_with(['+', '-']));
        let looks = heights.map(|word| (word.text.clone(), word.colour, word.edge));
        looks.collect::<Vec<_>>()
    };
    let coloured = heights(MapType::Vfr);
    let plain = |look: &&(_, Rgba8, _)| look.1 == Theme::WHITE;
    assert!(coloured.iter().filter(plain).count() > 2, "{coloured:?}");
    for (height, _, edge) in &coloured {
        assert_eq!(*edge, Some(Theme::BLACK), "{height}");
    }
    assert_eq!(heights(MapType::Ifr), coloured);
}

#[test]
fn airway_names_and_altitudes_leave_the_symbols_free() {
    let mut crew = Crew::aboard();
    set_map(&mut crew, |map| {
        map.navaids.airways = Airways::Both;
        map.airspaces.labels = Shown::On;
        map.detail = DetailLevel::Most;
    });
    let lettering = |word: &&Word| {
        let airway = word.text.strip_prefix(['V', 'J']);
        let airway = airway.is_some_and(|number| number.parse::<u32>().is_ok());
        airway || word.text == "SFC"
    };
    let mut met = 0;
    at_each_range(&mut crew, |crew, ink| {
        let map = projection(crew);
        let room = &crew.unit.cache.around;
        let symbols = room.points_shown().map(|point| {
            let at = map.project(point.at.lat_deg, point.at.lon_deg);
            (point.ident.clone(), at)
        });
        let symbols: Vec<_> = symbols.filter(|(_, at)| map.rect.contains(*at)).collect();
        for word in ink.words_in(map.rect).filter(lettering) {
            met += 1;
            let under = symbols
                .iter()
                .find(|(_, at)| near(*at, word.at, [16.0, 10.0]));
            assert!(under.is_none(), "{} stands on {under:?}", word.text);
        }
    });
    assert!(met > 20, "{met}");
}

/// The numbers of runways, letters of taxiways, names of airways and heights of obstacles
/// on the map.
fn small_lettering<'a>(crew: &Crew, ink: &'a Ink) -> Vec<&'a Word> {
    let around = &crew.unit.cache.around;
    let runways = around.airports.iter().flat_map(|a| &a.runways);
    let ends = runways.flat_map(|runway| &runway.ends);
    let mut known: Vec<String> = ends.map(|end| end.ident.clone()).collect();
    known.extend(around.surface.iter().map(|part| part.name.clone()));
    known.extend(around.airways.iter().map(|leg| leg.route.clone()));
    let heights = around.obstacles.iter();
    known.extend(heights.map(|o| format!("{:.0}({:.0})", o.top_msl_ft, o.height_ft)));
    let words = ink.words_in(projection(crew).rect);
    words.filter(|word| known.contains(&word.text)).collect()
}

#[test]
fn small_lettering_of_a_map_does_not_lie_on_other_small_lettering() {
    let mut crew = Crew::aboard();
    let mut met = 0;
    for map_type in [MapType::Vfr, MapType::Ifr] {
        set_map(&mut crew, |map| {
            map.map_type = map_type;
            map.navaids.airways = Airways::Both;
            map.detail = DetailLevel::Most;
        });
        for at in [FIELD, FIELD.moved(115.0, 9.0)] {
            crew.unit.state.map.act(MapAct::Go(at));
            at_each_range(&mut crew, |crew, ink| {
                let range = crew.unit.state.map.scale_nm();
                let words = small_lettering(crew, ink);
                met += words.len();
                for (index, one) in words.iter().enumerate() {
                    // Half of what each covers, by the narrowest of its letters.
                    let half = |word: &Word| word.text.len() as f32 * word.size * 0.21;
                    let other = words.iter().skip(index + 1).find(|other| {
                        let apart = [half(one) + half(other), (one.size + other.size) * 0.45];
                        near(one.at, other.at, apart)
                    });
                    assert!(other.is_none(), "{one:?} on {other:?} at {range} NM");
                }
            });
        }
    }
    assert!(met > 60, "{met}");
}

#[test]
fn the_scale_is_white_on_dark_ground_and_black_on_white() {
    let mut crew = Crew::aboard();
    for (map_type, ink) in [(MapType::Vfr, Theme::WHITE), (MapType::Ifr, Theme::BLACK)] {
        set_map(&mut crew, |map| map.map_type = map_type);
        crew.pass(0.5);
        let map = projection(&crew);
        let drawn = Ink::of(crew.frame());
        let units: Vec<_> = drawn
            .words_in(map.rect)
            .filter(|w| w.text == "n" || w.text == "m")
            .collect();
        assert_eq!(units.len(), 2);
        assert!(units.iter().all(|unit| unit.colour == ink));
        // The bar that is as long as it says: up, along and down again.
        let bar = |line: &&Line| {
            let there = |at: &Point| at.y > units[1].at.y && map.rect.contains(*at);
            line.points.len() == 4 && line.points.iter().all(there)
        };
        assert_eq!(drawn.lines_of(ink).filter(bar).count(), 1, "{map_type:?}");
    }
}

/// How much the rays round the tops of the lighted obstacles on the map stand out from
/// `ground`, by their colour or by the edge drawn round it.
fn rays(crew: &Crew, ground: Rgba8) -> Vec<f32> {
    let map = projection(crew);
    let ink = Ink::of(crew.frame());
    let around = crew.unit.cache.around.obstacles.iter();
    let lit = around.filter(|obstacle| obstacle.lighted).map(|obstacle| {
        let high = if obstacle.height_ft > 1_000.0 {
            29.8
        } else {
            19.7
        };
        let foot = map.project(obstacle.at.lat_deg, obstacle.at.lon_deg);
        pt(foot.x, foot.y - high)
    });
    lit.filter(|top| map.rect.inset(20.0).contains(*top))
        .map(|top| {
            // The ray that points up, with its edge.
            let middle = pt(top.x, top.y - 3.175);
            let is_ray = |fill: &&Fill| {
                let across = fill.over;
                near(fill.at, middle, [0.5, 1.0]) && across.w < across.h && across.w < 7.0
            };
            let seen = ink.fills.iter().filter(is_ray);
            seen.map(|ray| contrast(ray.colour, ground))
                .fold(0.0, f32::max)
        })
        .collect()
}

#[test]
fn the_light_of_an_obstacle_is_seen_on_either_ground() {
    let mut crew = Crew::aboard();
    let close_by = RANGES_NM.iter().position(|range| *range == 1.2);
    crew.unit.state.map.range = close_by.unwrap();
    for (map_type, ground) in [(MapType::Vfr, Theme::BLACK), (MapType::Ifr, Theme::WHITE)] {
        set_map(&mut crew, |map| map.map_type = map_type);
        crew.pass(0.5);
        let rays = rays(&crew, ground);
        assert!(!rays.is_empty(), "{map_type:?}");
        assert!(
            rays.iter().all(|seen| *seen > 3.0),
            "{map_type:?}: {rays:?}"
        );
    }
}

/// The height of `text` on the map, and the colour of the edge round its letters.
fn lettered(crew: &Crew, text: &str) -> (f32, Option<Rgba8>) {
    let ink = Ink::of(crew.frame());
    let map = projection(crew).rect;
    let mut words = ink.words_in(map).filter(|word| word.text == text);
    let word = words.next().unwrap_or_else(|| panic!("no {text}"));
    (word.size, word.edge)
}

/// The guide's maps on pages 142, 169 and 263 are printed at the size of the screen: the more
/// a point matters the higher its letters, all of them white with a dark edge.
#[test]
fn the_letters_of_a_point_are_as_high_as_it_matters() {
    let mut crew = Crew::aboard();
    let edge = Some(Theme::BLACK);
    // Page 142: a small public airport, a private one, a fix, the lines of a name.
    assert_eq!(lettered(&crew, "KABL"), (10.2, edge));
    assert_eq!(lettered(&crew, "KHAL"), (8.0, edge));
    assert_eq!(lettered(&crew, "BRAVO"), (8.0, edge));
    assert_eq!(lettered(&crew, "ABLETON"), (8.0, edge));
    // Page 138: a station.
    assert_eq!(lettered(&crew, "XMI"), (10.2, edge));
    // Page 142: an airport with a tower or a long runway.
    crew.unit.state.map.range = 13;
    crew.pass(0.5);
    let plan = &crew.flier.suite.fms.plan;
    let planned = |ident: &str| plan.points().any(|planned| planned.ident == ident);
    let map = projection(&crew);
    let ink = Ink::of(crew.frame());
    let mut marks = crew.unit.cache.around.marks.iter();
    let large = marks.find(|mark| {
        let matters = mark.size() != AirportSize::Small && mark.usage == Usage::Public;
        let ident = &mark.point.ident;
        matters && !planned(ident) && ink.says(map.rect, ident)
    });
    let large = large.unwrap().point.ident.clone();
    assert_eq!(lettered(&crew, &large), (12.2, edge));
}

/// Page 169: the plate is 20 pixels high and stands straight over the symbol.
#[test]
fn the_plate_of_a_point_of_the_plan_stands_over_its_symbol() {
    let mut crew = Crew::aboard();
    // The point is 15 miles away, and the map begins with 13.5 to each side.
    crew.unit.state.map.zoom(-1);
    crew.look();
    let map = projection(&crew);
    let ink = Ink::of(crew.frame());
    let leg = crew.flier.suite.fms.leg.as_ref().unwrap();
    let point = leg.to.point().unwrap();
    let symbol = map.project(point.at.lat_deg, point.at.lon_deg);
    let mut words = ink.words_in(map.rect);
    let word = words.find(|word| word.text == point.ident).unwrap();
    assert_eq!(word.size, 10.2);
    let plate = |fill: &&Fill| fill.corners == 4 && fill.over.contains(word.at);
    let plate = ink.fills.iter().rfind(plate).unwrap();
    assert!((plate.over.h - 20.0).abs() < 0.1, "{plate:?}");
    assert!((plate.at.x - symbol.x).abs() < 0.1, "{plate:?} {symbol:?}");
    let up = symbol.y - plate.at.y;
    assert!((20.0..29.0).contains(&up), "{up}");
}

/// Page 367: the numbers of the arc are 16 pixels high and stand 27.5 inside it, a small arc
/// has one each thirty degrees and marks of 10 pixels each ten; the course stands 27 pixels
/// over it.
#[test]
fn the_compass_arc_has_the_measures_of_the_guides() {
    let mut crew = Crew::aboard();
    set_map(&mut crew, |map| map.orientation = MapOrientation::TrackUp);
    crew.pass(0.5);
    let map = projection(&crew);
    let ink = Ink::of(crew.frame());
    let here = crew.flier.suite.sensed.gps.unwrap().at;
    let centre = map.project(here.lat_deg, here.lon_deg);
    let words = ink.words_in(map.rect).filter(|word| word.size == 16.0);
    let words: Vec<_> = words.collect();
    let mut numbers = 0;
    let mut radius = 0.0;
    for word in words.iter().filter(|word| word.text.len() < 3) {
        let known = [
            "N", "E", "S", "W", "3", "6", "12", "15", "21", "24", "30", "33",
        ];
        assert!(known.contains(&word.text.as_str()), "{}", word.text);
        radius = (word.at.x - centre.x).hypot(word.at.y - centre.y) + 27.5;
        numbers += 1;
    }
    assert!((3..=5).contains(&numbers), "{numbers}");
    let from = |at: &Point| (at.x - centre.x).hypot(at.y - centre.y);
    let marks = ink.lines_of(Theme::WHITE).filter(|line| {
        let ends = [line.points.first(), line.points.last()].map(|at| at.map_or(0.0, from));
        line.points.len() == 2
            && (ends[0] - radius).abs() < 0.1
            && (ends[1] - radius + 10.0).abs() < 0.1
    });
    assert!((11..=13).contains(&marks.count()));
    let course = words.iter().find(|word| word.text.len() == 3).unwrap();
    assert!((from(&course.at) - radius - 27.0).abs() < 1.5);
}
