//! The moving map.

use serde_json::{Value, json};
use sim_glass::MapDetail;

use super::{Layer, TERRAIN, airport, by_zoom, class_in, ground_sources, names};
use crate::MapSources;
use crate::palette::{self, Paint};

/// The style of a map from above showing `detail`.
///
/// Every part of `detail` keeps its layers, hidden when switched off, so that a switch
/// thrown shows at once from the tiles already at hand.
pub(super) fn document(detail: MapDetail, sources: &MapSources, vectors: bool) -> Value {
    let vectors = vectors && sources.endpoints.vector_tilejson.is_some();
    let paint = palette::from_above(&detail);
    let mut layers = relief(paint, detail, vectors);
    if vectors {
        layers.push(built_up(paint, detail.places && detail.topography));
        layers.extend(water(paint, detail));
        layers.extend(airport::ground(paint, detail.airport_surface));
        layers.extend(roads(paint, detail.roads));
        layers.extend(borders(paint, detail));
        layers.extend(airport::runways(detail.airport_surface));
    }
    let mut style = json!({
        "version": 8,
        "name": "glass moving map",
        "projection": { "type": "mercator" },
        "sources": ground_sources(sources, vectors),
    });
    if let Some(style) = style.as_object_mut() {
        if let Some(glyphs) = sources.glyphs.as_ref().filter(|_| vectors) {
            style.insert("glyphs".to_owned(), json!(glyphs));
            layers.extend(airport::names(detail.taxiway_names));
            layers.extend(names::of_waters(paint, detail.small_water));
            layers.extend(names::of_roads(detail.roads));
            layers.extend(names::of_places(paint, detail));
        }
        style.insert("layers".to_owned(), Value::Array(layers));
    }
    style
}

fn relief(paint: &Paint, detail: MapDetail, vectors: bool) -> Vec<Value> {
    let visibility = if detail.topography { "visible" } else { "none" };
    let [sunlit, shaded] = paint.slopes;
    let by_height = palette::heights_from_above(paint, detail.water && !vectors);
    vec![
        json!({
            "id": "ground", "type": "background",
            "paint": { "background-color": paint.ground }
        }),
        json!({
            "id": "heights", "type": "color-relief", "source": TERRAIN,
            "layout": { "visibility": visibility },
            "paint": { "color-relief-color": by_height }
        }),
        json!({
            "id": "slopes", "type": "hillshade", "source": TERRAIN,
            "layout": { "visibility": visibility },
            "paint": {
                "hillshade-exaggeration": by_zoom(&[(5.0, 0.3), (9.0, 0.42), (13.0, 0.3)]),
                "hillshade-shadow-color": shaded,
                "hillshade-highlight-color": sunlit,
                "hillshade-accent-color": "#0c120c"
            }
        }),
    ]
}

/// The ground towns stand on.
fn built_up(paint: &Paint, shown: bool) -> Value {
    Layer::fill("built-up", "landuse", paint.towns)
        .only(class_in(&[
            "residential",
            "suburb",
            "quarter",
            "neighbourhood",
        ]))
        .past_zoom(4.0)
        .shown(shown)
}

fn water(paint: &Paint, detail: MapDetail) -> [Value; 3] {
    let line = |id: &str, classes: &[&str], from: f64, widths: &[(f64, f64)]| {
        Layer::line(id, "waterway", paint.water, widths)
            .only(class_in(classes))
            .past_zoom(from)
    };
    [
        Layer::fill("water", "water", paint.water).shown(detail.water),
        line(
            "rivers",
            &["river"],
            7.0,
            &[(7.0, 0.8), (10.0, 1.6), (12.0, 2.0), (16.0, 3.0)],
        )
        .shown(detail.water),
        line(
            "small-rivers",
            &["canal", "stream"],
            11.0,
            &[(11.0, 0.8), (16.0, 1.6)],
        )
        .shown(detail.small_water),
    ]
}

/// The zoom from which a motorway stands out by its colour.
const MOTORWAY_ZOOM: f64 = 9.25;

fn roads(paint: &Paint, shown: bool) -> [Value; 7] {
    let [road, motorway] = paint.roads;
    let line = |id: &str, classes: &[&str], colour: Value, from: f64, widths: &[(f64, f64)]| {
        let paint = json!({ "line-color": colour, "line-width": by_zoom(widths) });
        Layer::new(id, "line", "transportation", paint)
            .only(class_in(classes))
            .past_zoom(from)
    };
    let plain = || json!(road);
    let railway = |id: &str, colour: Value, from: f64, paint: Value| {
        let mut layer = Layer::new(id, "line", "transportation", paint);
        if let Some(paint) = layer.json.get_mut("paint").and_then(Value::as_object_mut) {
            paint.insert("line-color".to_owned(), colour);
        }
        layer.only(class_in(&["rail"])).past_zoom(from)
    };
    let motorways: &[(f64, f64)] = &[(5.0, 0.9), (9.0, 2.0), (12.0, 3.2), (16.0, 4.4)];
    [
        railway("railways", plain(), 9.0, json!({ "line-width": 0.9 })).shown(shown),
        // Short pieces of a wide line stand across the rails as their ties.
        railway(
            "railway-ties",
            plain(),
            9.0,
            json!({ "line-width": 5.0, "line-dasharray": [0.2, 1.4] }),
        )
        .shown(shown),
        line(
            "streets",
            &["minor", "tertiary"],
            plain(),
            12.0,
            &[(12.0, 0.4), (16.0, 2.0)],
        )
        .shown(shown),
        line(
            "secondary-roads",
            &["secondary"],
            plain(),
            10.0,
            &[(10.0, 0.7), (16.0, 2.4)],
        )
        .shown(shown),
        line(
            "main-roads",
            &["primary", "trunk"],
            plain(),
            8.0,
            &[(8.0, 0.8), (12.0, 1.8), (16.0, 3.0)],
        )
        .shown(shown),
        line(
            "motorway-edges",
            &["motorway"],
            plain(),
            MOTORWAY_ZOOM,
            &[(9.0, 3.6), (12.0, 5.0), (16.0, 6.4)],
        )
        .shown(shown),
        line(
            "motorways",
            &["motorway"],
            json!(["step", ["zoom"], road, MOTORWAY_ZOOM, motorway]),
            5.0,
            motorways,
        )
        .shown(shown),
    ]
}

/// The borders of states and nations. On black ground, where little else is drawn, those of
/// states are dashed.
fn borders(paint: &Paint, detail: MapDetail) -> [Value; 2] {
    let [state, nation] = paint.borders;
    let on_black = !detail.topography && !detail.white;
    let level = |id: &str, level: u8, colour: &str, widths: &[(f64, f64)]| {
        Layer::line(id, "boundary", colour, widths).only(json!([
            "==",
            ["get", "admin_level"],
            level
        ]))
    };
    let states = level("state-borders", 4, state, &[(4.0, 0.7), (12.0, 1.4)]);
    let states = if on_black {
        states.dashed([4.0, 3.0])
    } else {
        states
    };
    let nations = level("national-borders", 2, nation, &[(2.0, 1.0), (12.0, 2.2)]);
    [states.shown(detail.borders), nations.shown(detail.borders)]
}
