//! The names of the ground, and the numbers of its roads.

use serde_json::{Value, json};
use sim_glass::MapDetail;

use super::signs::{DOTS, Road};
use super::{Layer, by_zoom, class_in};
use crate::palette::Paint;

/// The name of a feature in letters every pilot reads.
fn name() -> Value {
    json!(["coalesce", ["get", "name_en"], ["get", "name"]])
}

fn lettered([letters, edge]: [&str; 2]) -> Value {
    json!({
        "text-color": letters,
        "text-halo-color": edge,
        "text-halo-width": 1.6
    })
}

/// The names of lakes and seas, and of rivers along their course.
pub(super) fn of_waters(paint: &Paint, shown: bool) -> [Value; 3] {
    let layout = |sizes: &[(f64, f64)]| {
        json!({
            "text-field": name(),
            "text-font": ["Noto Sans Italic"],
            "text-size": by_zoom(sizes),
            "text-transform": "uppercase",
            "text-max-width": 8,
            "text-padding": 6
        })
    };
    let along = |sizes: &[(f64, f64)]| {
        let mut layout = layout(sizes);
        if let Some(layout) = layout.as_object_mut() {
            layout.insert("symbol-placement".to_owned(), json!("line"));
            layout.insert("symbol-spacing".to_owned(), json!(420));
        }
        layout
    };
    let paint = || lettered(paint.waters);
    let is = |kind: &str| json!(["==", ["geometry-type"], kind]);
    [
        Layer::symbols(
            "river-names",
            "waterway",
            along(&[(9.0, 10.0), (14.0, 12.0)]),
            paint(),
        )
        .only(class_in(&["river", "canal"]))
        .past_zoom(9.5)
        .shown(shown),
        Layer::symbols(
            "long-lake-names",
            "water_name",
            along(&[(8.0, 10.0), (14.0, 13.0)]),
            paint(),
        )
        .only(is("LineString"))
        .past_zoom(8.0)
        .shown(shown),
        Layer::symbols(
            "water-names",
            "water_name",
            layout(&[(3.0, 11.0), (14.0, 14.0)]),
            paint(),
        )
        .only(is("Point"))
        .past_zoom(3.0)
        .shown(shown),
    ]
}

/// The shields of the numbered roads.
pub(super) fn of_roads(shown: bool) -> [Value; 4] {
    // Exits of a motorway have numbers too, but belong to no network.
    let networks = ["us-interstate", "us-highway", "us-state"];
    let of = |road: Road, network: Value| {
        let size = json!(["case", [">", ["get", "ref_length"], 2], "wide", "narrow"]);
        let letters = if road == Road::Interstate {
            "#ffffff"
        } else {
            "#101012"
        };
        Layer::symbols(
            road.name(),
            "transportation_name",
            json!({
                "symbol-placement": "line",
                "symbol-spacing": 340,
                "icon-image": ["concat", road.name(), "-", size],
                "icon-rotation-alignment": "viewport",
                "text-rotation-alignment": "viewport",
                "text-field": ["to-string", ["get", "ref"]],
                "text-font": ["Noto Sans Bold"],
                "text-size": 11,
                "text-offset": if road == Road::Interstate { [0.0, 0.18] } else { [0.0, 0.0] },
                "text-padding": 16
            }),
            json!({ "text-color": letters }),
        )
        .only(json!([
            "all",
            ["==", ["geometry-type"], "LineString"],
            ["<=", ["get", "ref_length"], 5],
            network
        ]))
        .past_zoom(6.5)
        .shown(shown)
    };
    let is = |network: &str| json!(["==", ["get", "network"], network]);
    let [interstate, us, state] = networks;
    [
        of(
            Road::National,
            json!([
                "all",
                ["has", "network"],
                ["!", ["in", ["get", "network"], ["literal", networks]]]
            ]),
        ),
        of(Road::State, is(state)),
        of(Road::Us, is(us)),
        of(Road::Interstate, is(interstate)),
    ]
}

/// The highest rank of a large town among the cities.
const LARGE: u8 = 8;

/// A town's `dot` with its name above it. Where the name finds no room the dot stands alone.
fn town(id: &str, dot: &str, from: f64, sizes: &[(f64, f64)], paint: &Paint) -> Layer {
    let layout = json!({
        "icon-image": dot,
        "icon-allow-overlap": true,
        "text-field": name(),
        "text-font": ["Noto Sans Bold"],
        "text-size": by_zoom(sizes),
        "text-transform": "uppercase",
        "text-anchor": "bottom",
        "text-offset": [0.0, -0.5],
        "text-optional": true,
        "text-padding": 6,
        "text-max-width": 9,
        "symbol-sort-key": ["coalesce", ["get", "rank"], 99]
    });
    Layer::symbols(id, "place", layout, lettered(paint.names)).past_zoom(from)
}

/// The names of states or countries, from one zoom to another.
fn region(
    (id, class): (&str, &str),
    [from, to]: [f64; 2],
    sizes: &[(f64, f64)],
    paint: &Paint,
) -> Layer {
    let layout = json!({
        "text-field": name(),
        "text-font": ["Noto Sans Bold"],
        "text-size": by_zoom(sizes),
        "text-transform": "uppercase",
        "text-letter-spacing": 0.12,
        "text-max-width": 8,
        "symbol-sort-key": ["coalesce", ["get", "rank"], 99]
    });
    Layer::symbols(id, "place", layout, lettered(paint.names))
        .only(class_in(&[class]))
        .past_zoom(from)
        .set("maxzoom", json!(to))
}

/// The towns, each with a dot by its size, and the names of states and countries, which
/// stand over coloured land only.
pub(super) fn of_places(paint: &Paint, detail: MapDetail) -> [Value; 5] {
    let [(small, _), (medium, _), (large, _)] = DOTS;
    let ranked = |test: &str| json!([test, ["coalesce", ["get", "rank"], 99], LARGE]);
    let small_sizes = [(8.8, 10.0), (14.0, 12.0)];
    let medium_sizes = [(7.5, 10.0), (10.0, 12.0), (14.0, 14.0)];
    let large_sizes = [(4.0, 10.0), (8.0, 12.0), (13.0, 16.0)];
    let shown = detail.places;
    [
        town("small-towns", small, 8.8, &small_sizes, paint)
            .only(class_in(&["village", "hamlet"]))
            .shown(shown),
        town("medium-towns", medium, 7.5, &medium_sizes, paint)
            .only(json!([
                "any",
                class_in(&["town"]),
                ["all", class_in(&["city"]), ranked(">")]
            ]))
            .shown(shown),
        town("large-towns", large, 4.0, &large_sizes, paint)
            .only(json!(["all", class_in(&["city"]), ranked("<=")]))
            .shown(shown),
        region(
            ("states", "state"),
            [3.0, 7.5],
            &[(3.0, 10.0), (7.0, 15.0)],
            paint,
        )
        .shown(shown && detail.topography),
        region(
            ("countries", "country"),
            [0.0, 6.0],
            &[(2.0, 12.0), (6.0, 18.0)],
            paint,
        )
        .shown(shown && detail.topography),
    ]
}
