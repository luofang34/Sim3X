//! The symbols of airports and stations, as the tables of the guide on pages 405 to 407 draw
//! them.

use sim_glass::{Point, Rgba8};

use super::super::album::set_map;
use super::super::crew::Crew;
use super::super::ink::{Fill, Ink, Line, Ring};
use super::super::painted::Shape;
use super::marks::{apart, country, look_at};
use sim3x_avionics::demo::{FIELD, point};
use sim3x_avionics::navdata::{NavDb, PointKind};
use sim3x_avionics::suite::settings::MapType;

/// The colours of the tables by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hue {
    Purple,
    Blue,
    Brown,
    Teal,
    Dark,
    White,
}

fn hue(colour: Rgba8) -> Option<Hue> {
    let [r, g, b] = [colour.r, colour.g, colour.b].map(i32::from);
    let [least, most] = [r.min(g).min(b), r.max(g).max(b)];
    Some(match () {
        () if most < 60 => Hue::Dark,
        () if least > 220 => Hue::White,
        () if b > g + 40 && g > r + 20 => Hue::Blue,
        () if r > g + 20 && b > g + 20 => Hue::Purple,
        () if g > r + 20 && b > r + 20 => Hue::Teal,
        () if r > g + 20 && g > b => Hue::Brown,
        () => return None,
    })
}

/// What is drawn of a symbol, from the lowest.
struct Symbol {
    at: Point,
    ink: Ink,
}

impl Symbol {
    /// The symbol of `ident` on the map.
    fn of(crew: &mut Crew, ident: &str) -> Self {
        let at = look_at(crew, ident);
        Self {
            at,
            ink: Ink::of(crew.frame()),
        }
    }

    /// The fills round its middle, which for a lobed figure is not that of its corners.
    fn fills(&self) -> impl Iterator<Item = &Fill> {
        let fills = self.ink.fills.iter();
        fills.filter(|fill| apart(fill.at, self.at) < 4.0 && fill.over.w < 40.0)
    }

    fn rings(&self) -> impl Iterator<Item = &Ring> {
        let rings = self.ink.rings.iter();
        rings.filter(|ring| apart(ring.at, self.at) < 1.0 && ring.radius < 20.0)
    }

    /// The lines that lie on it.
    fn lines(&self, wanted: Hue) -> impl Iterator<Item = &Line> {
        let on_it = |line: &&Line| line.points.iter().all(|end| apart(*end, self.at) < 14.0);
        let lines = self.ink.lines.iter().filter(on_it);
        lines.filter(move |line| hue(line.colour) == Some(wanted))
    }
}

/// An airport as the table draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Airport {
    body: Hue,
    /// It is a ring round an open middle.
    open: bool,
    /// It has ticks up and down, left and right.
    ticks: bool,
    /// Its middle is dark.
    dark: bool,
    letter: &'static str,
    /// The white lines on it: one for a runway, four for an anchor.
    white: usize,
}

const PLAIN: Airport = Airport {
    body: Hue::Purple,
    open: false,
    ticks: false,
    dark: false,
    letter: "",
    white: 0,
};
const HARD: Airport = Airport { white: 1, ..PLAIN };
const SOFT: Airport = Airport {
    open: true,
    ..PLAIN
};

fn airport(symbol: &Symbol) -> Airport {
    let bodies = [Hue::Purple, Hue::Blue, Hue::Brown];
    let is_body = |colour: Rgba8| hue(colour).filter(|hue| bodies.contains(hue));
    let discs: Vec<&Fill> = symbol.fills().filter(|fill| fill.corners == 0).collect();
    let disc = discs
        .iter()
        .rposition(|disc| is_body(disc.colour).is_some());
    let ring = symbol.rings().find_map(|ring| is_body(ring.colour));
    let body = disc.and_then(|index| is_body(discs[index].colour)).or(ring);
    let body = body.unwrap_or_else(|| panic!("{:?} {:?}", discs, symbol.at));
    let through = symbol.lines(body).filter(|line| line.points.len() == 2);
    let upright = |line: &Line| (line.points[0].x - line.points[1].x).abs() < 0.5;
    let level = |line: &Line| (line.points[0].y - line.points[1].y).abs() < 0.5;
    let ticks: Vec<&Line> = through.collect();
    let mut letters = symbol.ink.words.iter();
    let letter = letters.find(|word| apart(word.at, symbol.at) < 1.0);
    Airport {
        body,
        open: disc.is_none(),
        ticks: ticks.iter().any(|line| upright(line)) && ticks.iter().any(|line| level(line)),
        dark: disc.is_some_and(|disc| {
            let mut over = discs[disc..].iter();
            over.any(|disc| hue(disc.colour) == Some(Hue::Dark))
        }),
        letter: match letter.map(|word| word.text.as_str()) {
            None => "",
            Some("R") => "R",
            Some("H") => "H",
            Some(other) => panic!("{other}"),
        },
        white: symbol.lines(Hue::White).count(),
    }
}

/// The country with an airport for every row of the table.
fn every_airport() -> Crew {
    let mut crew = country();
    for (like, ident, course_deg) in [("KELM", "KDRT", 200.0), ("KDUN", "KDRS", 215.0)] {
        let mut dry = crew.flier.world.airport(like).unwrap();
        ident.clone_into(&mut dry.point.ident);
        dry.point.at = FIELD.moved(course_deg, 45.0);
        dry.fuel = Some(false);
        crew.flier.world.fields.push(dry);
    }
    crew
}

const AIRPORTS: [(&str, &str, Airport); 11] = [
    ("Unknown", "XU1", PLAIN),
    ("Non-towered, Non-serviced", "KBRK", HARD),
    (
        "Towered, Non-serviced",
        "KDRT",
        Airport {
            body: Hue::Blue,
            ..HARD
        },
    ),
    (
        "Non-towered, Serviced",
        "KABL",
        Airport {
            ticks: true,
            ..HARD
        },
    ),
    (
        "Towered, Serviced",
        "KELM",
        Airport {
            body: Hue::Blue,
            ticks: true,
            ..HARD
        },
    ),
    ("Soft Surface, Non-serviced", "KDRS", SOFT),
    (
        "Soft Surface, Serviced",
        "KDUN",
        Airport {
            ticks: true,
            ..SOFT
        },
    ),
    (
        "Soft Surface, Private",
        "KHAL",
        Airport {
            dark: true,
            letter: "R",
            ..PLAIN
        },
    ),
    (
        "Paved, Private",
        "KFOR",
        Airport {
            letter: "R",
            ..PLAIN
        },
    ),
    ("Seaplane Base", "XS1", Airport { white: 4, ..PLAIN }),
    (
        "Heliport",
        "XH1",
        Airport {
            dark: true,
            letter: "H",
            ..PLAIN
        },
    ),
];

#[test]
fn every_airport_has_the_symbol_of_its_row_on_either_map() {
    let mut crew = every_airport();
    for (map_type, others) in [(MapType::Vfr, Hue::Purple), (MapType::Ifr, Hue::Brown)] {
        set_map(&mut crew, |map| map.map_type = map_type);
        for (row, ident, drawn) in AIRPORTS {
            // Those with an approach are the ones with a tower here.
            let body = if drawn.body == Hue::Blue {
                Hue::Blue
            } else {
                others
            };
            let seen = airport(&Symbol::of(&mut crew, ident));
            assert_eq!(seen, Airport { body, ..drawn }, "{row} on {map_type:?}");
        }
    }
}

/// A station as the table of the coloured map draws it: the corners of its teal body, whether
/// that is wider than high, and the corners of the dark figure inside.
type Station = (usize, bool, usize);

fn station(symbol: &Symbol) -> Station {
    let teal: Vec<&Fill> = symbol
        .fills()
        .filter(|fill| hue(fill.colour) == Some(Hue::Teal))
        .collect();
    let wide = |fill: &&&Fill| fill.over.w;
    let body = teal
        .iter()
        .max_by(|a, b| wide(a).total_cmp(&wide(b)))
        .unwrap();
    let dark = symbol
        .fills()
        .filter(|fill| hue(fill.colour) == Some(Hue::Dark));
    let inside = dark.filter(|fill| fill.over.w < body.over.w).last();
    let wider = body.over.w > 1.2 * body.over.h;
    (body.corners, wider, inside.map_or(0, |fill| fill.corners))
}

#[test]
fn every_station_has_the_symbol_of_its_row() {
    let mut crew = country();
    crew.unit.state.map.zoom(2);
    for (row, ident, drawn) in [
        ("VOR", "ELM", (6, false, 6)),
        ("VOR/DME", "COL", (4, true, 6)),
        ("VORTAC", "TSV", (8, false, 6)),
        ("TACAN", "XMI", (8, false, 8)),
    ] {
        let symbol = Symbol::of(&mut crew, ident);
        assert_eq!(station(&symbol), drawn, "{row}");
    }
    // A square frame with a point in its middle.
    let dme = Symbol::of(&mut crew, "GRA");
    let frames = crew.painted().into_iter().filter(|mark| {
        let there = mark.at.len() == 4 && apart(mark.middle(), dme.at) < 1.0;
        mark.shape == Shape::Outline && there && hue(mark.colour) == Some(Hue::Teal)
    });
    assert_eq!(frames.count(), 1);
    let (corners, wider, _) = station(&dme);
    assert_eq!((corners, wider), (4, false));
}

/// A beacon is a round cloud of purple dots, and one at the outer marker of an approach a flat
/// one.
#[test]
fn a_beacon_is_a_disc_of_dots_and_a_locator_a_lens_of_them() {
    let mut crew = country();
    let locator = point("TS", PointKind::Ndb, 270.0, 4.5);
    crew.flier.world.more.push(locator);
    crew.unit.state.map.zoom(2);
    let mut dots = |ident: &str| {
        let symbol = Symbol::of(&mut crew, ident);
        let fills = symbol.ink.fills.iter();
        let dots = fills.filter(|fill| {
            let near = apart(fill.at, symbol.at) < 16.0;
            near && fill.corners == 0 && fill.over.w < 4.0 && hue(fill.colour) == Some(Hue::Purple)
        });
        let away = dots.map(|dot| [dot.at.x - symbol.at.x, dot.at.y - symbol.at.y]);
        let away: Vec<[f32; 2]> = away.collect();
        let reach = |part: usize| {
            away.iter()
                .fold(0.0_f32, |most, dot| most.max(dot[part].abs()))
        };
        (away.len(), reach(0) / reach(1))
    };
    let (many, round) = dots("FD");
    assert!(many >= 30 && (round - 1.0).abs() < 0.1, "{many} {round}");
    let (some, flat) = dots("TS");
    assert!((10..30).contains(&some) && flat > 1.5, "{some} {flat}");
}
