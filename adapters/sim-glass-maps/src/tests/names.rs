//! The signs of the roads, the dots of the towns, and what each switch of a map takes with
//! it.

use serde_json::Value;
use sim_glass::MapDetail;

use super::{
    Picture,
    from_above::{RECT, colour, come_closer, marks, nothing_but, projection},
    gpu, maps,
    world::{Feature, Said, World},
};
use crate::{MapSources, palette, style};

/// The picture of a map that shows roads and towns and has `features` at the marks, and
/// the places of the marks on it.
fn drawn(
    name: &'static str,
    features: impl Fn(usize) -> Option<Feature>,
) -> (Picture, Vec<[f64; 2]>) {
    let gpu = gpu();
    let map = projection([39.68, -75.61, 11.08, 0.0]);
    let places = marks(&map);
    let of = |(index, at): (usize, &[f64; 2])| {
        Some(Feature {
            at: *at,
            ..features(index)?
        })
    };
    let world = World {
        name,
        zoom: map.zoom,
        features: places.iter().enumerate().filter_map(of).collect(),
        ..World::default()
    };
    let mut maps = maps(&gpu, world.loader(), world.sources());
    let detail = MapDetail {
        roads: true,
        places: true,
        ..nothing_but(false, false)
    };
    come_closer(&gpu, &mut maps, map, detail);
    let on_map = |[lat, lon]: &[f64; 2]| {
        let at = map.project(*lat, *lon);
        [f64::from(at.x - RECT.x), f64::from(at.y - RECT.y)]
    };
    (
        Picture::of(&maps, "above", RECT),
        places.iter().map(on_map).collect(),
    )
}

fn numbered(network: &'static str, number: &'static str) -> Feature {
    Feature {
        part: "transportation_name",
        at: [0.0; 2],
        is_line: true,
        says: vec![
            ("class", Said::Word("trunk")),
            ("network", Said::Word(network)),
            ("ref", Said::Word(number)),
            ("ref_length", Said::Number(number.len() as u64)),
        ],
    }
}

fn town(class: &'static str, rank: u64) -> Feature {
    Feature {
        part: "place",
        at: [0.0; 2],
        is_line: false,
        says: vec![
            ("class", Said::Word(class)),
            ("rank", Said::Number(rank)),
            ("name", Said::Word("Town")),
        ],
    }
}

/// How many pixels within `reach` across and down of `at` are close to `wanted`.
fn count(
    picture: &Picture,
    at: [f64; 2],
    [w, h]: [f64; 2],
    wanted: impl Fn([f64; 3]) -> bool,
) -> usize {
    let near = |x: usize, y: usize| {
        (x as f64 + 0.5 - at[0]).abs() < w && (y as f64 + 0.5 - at[1]).abs() < h
    };
    (0..picture.height)
        .flat_map(|y| (0..picture.width).map(move |x| (x, y)))
        .filter(|(x, y)| near(*x, *y) && wanted(picture.at(*x, *y)))
        .count()
}

fn is_white([r, g, b]: [f64; 3]) -> bool {
    r > 235.0 && g > 235.0 && b > 235.0
}

fn is_blue([r, g, b]: [f64; 3]) -> bool {
    r < 60.0 && g < 110.0 && b > 140.0
}

/// An interstate has a blue shield, a highway of the country a white one, that of a state
/// an oval, and any other a box.
#[test]
fn a_numbered_road_has_the_shield_of_its_network() {
    const ROADS: [(&str, &str); 6] = [
        ("us-interstate", "95"),
        ("us-highway", "13"),
        ("us-state", "7"),
        ("road", "12"),
        ("us-highway", "301"),
        ("us-interstate", "495"),
    ];
    let (picture, places) = drawn("signs", |index| {
        let (network, number) = ROADS[index];
        Some(numbered(network, number))
    });
    // The whole shield, its rows near the top and the foot, and what lies above a low one.
    let seen: Vec<[usize; 4]> = places
        .iter()
        .map(|[x, y]| {
            // Where the ends of an oval have drawn in and those of a box have not.
            let row = |dy: f64| count(&picture, [*x, y + dy], [14.0, 0.6], is_white);
            let corners = row(-5.0) + row(5.0);
            [
                count(&picture, [*x, *y], [18.0, 12.0], is_white),
                count(&picture, [*x, *y], [18.0, 12.0], is_blue),
                corners,
                count(&picture, [*x, y - 8.0], [8.0, 1.1], is_white),
            ]
        })
        .collect();
    let [interstate, us, state, national, wide, wide_interstate] =
        [0, 1, 2, 3, 4, 5].map(|n| seen[n]);
    assert!(
        interstate[1] > 150 && wide_interstate[1] > interstate[1] + 30,
        "{seen:?}"
    );
    for white in [us, state, national, wide] {
        assert!(white[0] > 180 && white[1] == 0, "{seen:?}");
    }
    assert!(wide[0] > us[0] + 40, "{seen:?}");
    // Only the shields are higher than a box.
    assert!(
        us[3] > 0 && wide[3] > 0 && state[3] == 0 && national[3] == 0,
        "{seen:?}"
    );
    assert!(national[2] >= state[2] + 6, "{seen:?}");
}

/// A town has a dot, larger for a larger one.
#[test]
fn a_town_has_a_dot_by_its_size() {
    let towns = [
        ("village", 11),
        ("town", 11),
        ("city", 12),
        ("city", 8),
        ("city", 2),
        ("hamlet", 12),
    ];
    let (picture, places) = drawn("towns", |index| Some(town(towns[index].0, towns[index].1)));
    let grey = |[r, g, b]: [f64; 3]| {
        (r - 84.0).abs() < 8.0 && (g - 84.0).abs() < 8.0 && (b - 86.0).abs() < 8.0
    };
    let seen: Vec<usize> = places
        .iter()
        .map(|at| count(&picture, *at, [10.0, 10.0], grey))
        .collect();
    let [village, town, small_city, city, capital, hamlet] = [0, 1, 2, 3, 4, 5].map(|n| seen[n]);
    assert!(village > 15 && village == hamlet, "{seen:?}");
    assert!(
        town > village * 3 / 2 && town.abs_diff(small_city) < 6,
        "{seen:?}"
    );
    assert!(
        city > town * 3 / 2 && city.abs_diff(capital) < 6,
        "{seen:?}"
    );
}

/// The layers of a map that are drawn.
fn shown(detail: MapDetail) -> Vec<String> {
    let sources = MapSources::real_world();
    let document = style::document_from_above(detail, &sources);
    let layers = document["layers"].as_array().expect("layers");
    let visible = |layer: &&Value| layer["layout"]["visibility"] != "none";
    let id = |layer: &Value| layer["id"].as_str().expect("a name").to_owned();
    layers.iter().filter(visible).map(id).collect()
}

/// Each switch takes the layers it stands for and no other.
#[test]
fn each_switch_takes_what_it_names_off_the_map() {
    let all = MapDetail::default();
    let without = |switch: fn(&mut MapDetail) -> &mut bool| {
        let mut detail = all;
        *switch(&mut detail) = false;
        detail
    };
    let table: [(&str, MapDetail, &[&str]); 6] = [
        (
            "topography",
            without(|detail| &mut detail.topography),
            &["heights", "slopes", "built-up", "states", "countries"],
        ),
        (
            "small water",
            without(|detail| &mut detail.small_water),
            &[
                "small-rivers",
                "river-names",
                "long-lake-names",
                "water-names",
            ],
        ),
        (
            "water",
            without(|detail| &mut detail.water),
            &["water", "rivers"],
        ),
        (
            "roads",
            without(|detail| &mut detail.roads),
            &[
                "railways",
                "railway-ties",
                "streets",
                "secondary-roads",
                "main-roads",
                "motorway-edges",
                "motorways",
                "national-highway",
                "state-highway",
                "us-highway",
                "interstate",
            ],
        ),
        (
            "places",
            without(|detail| &mut detail.places),
            &[
                "built-up",
                "small-towns",
                "medium-towns",
                "large-towns",
                "states",
                "countries",
            ],
        ),
        (
            "borders",
            without(|detail| &mut detail.borders),
            &["state-borders", "national-borders"],
        ),
    ];
    let whole = shown(all);
    for (name, detail, gone) in table {
        let left = shown(detail);
        let taken: Vec<&str> = whole
            .iter()
            .filter(|id| !left.contains(id))
            .map(String::as_str)
            .collect();
        assert_eq!(taken, gone, "{name}");
    }
}

/// Every symbol has a dark edge. The ground is light enough for it to show at any height,
/// and so are the towns; the water is dark, where white and cyan show by themselves.
#[test]
fn the_dark_edge_of_a_symbol_shows_on_any_land() {
    let luminance = |hex: &str| {
        let [r, g, b] = colour(hex).map(|v| (v / 255.0).powf(2.2));
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let paint = palette::from_above(&MapDetail::default());
    let land = palette::FROM_ABOVE.iter().map(|(_, hex)| *hex);
    for hex in land.chain([paint.towns]) {
        let to_black = (luminance(hex) + 0.05) / 0.05;
        assert!(to_black >= 4.0, "{hex}: {to_black:.2}");
    }
    let to_white = 1.05 / (luminance(paint.water) + 0.05);
    assert!(to_white >= 7.0, "{to_white:.2}");
}
