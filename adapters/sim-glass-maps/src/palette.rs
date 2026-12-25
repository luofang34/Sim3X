//! The colours of the ground.
//!
//! From above the land runs from green through yellow to brown with its height, and the
//! towns are orange on it. It is light enough for the dark edge every symbol has to show,
//! whatever the height. At night it is dark, and what is drawn on it brighter. A chart for
//! flight by instruments has a white ground, with little on it but what is flown by.
//! Through the windscreen the ground stands in for the outside.

use serde_json::{Value, json};
use sim_glass::{MapDetail, Rgba8};

/// Land with nothing known about it.
pub(crate) const GROUND: &str = "#0e120f";
/// Lakes, rivers and the sea.
pub(crate) const WATER: &str = "#1249a2";
/// The same through the windscreen.
pub(crate) const WATER_AHEAD: &str = "#2b5fa8";
/// Low land through the windscreen, and what stands in for land until its height is known.
pub(crate) const LOWLAND_AHEAD: &str = "#4a6b34";

/// Heights, metres, and the colour of the ground there, for a map from above.
pub(crate) const FROM_ABOVE: [(f64, &str); 10] = [
    (-100.0, "#527d38"),
    (0.0, "#5c8639"),
    (100.0, "#6a8d3b"),
    (250.0, "#81913d"),
    (500.0, "#b3b04a"),
    (1000.0, "#f3bd59"),
    (1800.0, "#cb8540"),
    (2800.0, "#a5683c"),
    (3800.0, "#b09a8e"),
    (5000.0, "#dcdbd8"),
];

/// What a map from above is painted with.
pub(crate) struct Paint {
    pub(crate) ground: &'static str,
    pub(crate) water: &'static str,
    /// Heights, metres, and the colour of the ground there.
    pub(crate) heights: [(f64, &'static str); 10],
    /// The sunlit and the shaded side of a slope.
    pub(crate) slopes: [&'static str; 2],
    /// The ground of a town, which only land coloured by its height shows.
    pub(crate) towns: &'static str,
    /// Railways and roads, and the motorways from nearby.
    pub(crate) roads: [&'static str; 2],
    /// The borders of states and of nations.
    pub(crate) borders: [&'static str; 2],
    /// The names of towns, states and countries, and what sets them off from the ground.
    pub(crate) names: [&'static str; 2],
    /// The same for the names of waters.
    pub(crate) waters: [&'static str; 2],
    /// The ground of an airport, and the buildings on it.
    pub(crate) airport: [&'static str; 2],
}

/// For the day, over land coloured by its height.
const DAY: Paint = Paint {
    ground: GROUND,
    water: WATER,
    heights: FROM_ABOVE,
    slopes: ["#fff2c8", "#2a2a12"],
    towns: "#b8812f",
    roads: ["#4a4a48", "#5b7ad0"],
    borders: ["#5a5c58", "#34362f"],
    names: ["#dcdedb", "#26282a"],
    waters: ["#a8ccf4", "#10264c"],
    airport: ["#26301f", "#3a3f45"],
};

/// For the day, over land that is not: the ground is black, and what lies on it lighter.
const PLAIN: Paint = Paint {
    ground: "#000000",
    roads: ["#66686a", "#5b7ad0"],
    borders: ["#8c8e8c", "#b9bcb8"],
    names: ["#dcdedb", "#000000"],
    airport: ["#1a2217", "#3a3f45"],
    ..DAY
};

/// High contrast, for the night: the ground gives little light, and the marks on it more.
const NIGHT: Paint = Paint {
    ground: "#000000",
    water: "#0a2468",
    heights: [
        (-100.0, "#09130c"),
        (0.0, "#0b180e"),
        (100.0, "#112010"),
        (250.0, "#1b2611"),
        (500.0, "#242611"),
        (1000.0, "#2c230f"),
        (1800.0, "#2e1c0e"),
        (2800.0, "#25150d"),
        (3800.0, "#2a2421"),
        (5000.0, "#393837"),
    ],
    slopes: ["#39301f", "#000000"],
    towns: "#4a3310",
    roads: ["#77776f", "#7f9cf0"],
    borders: ["#d8dbd4", "#ffffff"],
    names: ["#ffffff", "#0b0f0b"],
    waters: ["#a8ccf4", "#06101f"],
    airport: ["#141a10", "#2b2f34"],
};

/// Over a white ground.
const WHITE: Paint = Paint {
    ground: "#ffffff",
    water: "#c3cbe8",
    heights: FROM_ABOVE,
    slopes: ["#8f7650", "#050805"],
    towns: DAY.towns,
    roads: ["#cfd4d4", "#c3cbd6"],
    borders: ["#a7abb0", "#7d8288"],
    names: ["#33383d", "#ffffff"],
    waters: ["#4a5a9a", "#ffffff"],
    airport: ["#eef0ea", "#cfd3d8"],
};

/// What a map from above that shows `detail` is painted with. A white chart stays white at
/// night.
pub(crate) const fn from_above(detail: &MapDetail) -> &'static Paint {
    if detail.white {
        &WHITE
    } else if detail.night {
        &NIGHT
    } else if detail.topography {
        &DAY
    } else {
        &PLAIN
    }
}

/// The colours a map from above that shows `detail` has for its ground: bare land, waters,
/// the grounds of airports, and land by its height with its towns where that is shown. What
/// a unit draws over the map has to show on each of them.
#[must_use]
pub fn ground_colours(detail: &MapDetail) -> Vec<Rgba8> {
    let paint = from_above(detail);
    let heights = paint.heights.iter().map(|(_, colour)| *colour);
    let land = heights.chain([paint.towns]).filter(|_| detail.topography);
    let all = [paint.ground, paint.water, paint.airport[0]]
        .into_iter()
        .chain(land);
    all.filter_map(parsed).collect()
}

/// The same for the view ahead: waters, and land by its height.
#[must_use]
pub fn ground_colours_ahead() -> Vec<Rgba8> {
    let heights = AHEAD.iter().map(|(_, colour)| *colour);
    let all = [WATER_AHEAD].into_iter().chain(heights);
    all.filter_map(parsed).collect()
}

/// The colour written as `#rrggbb`.
fn parsed(colour: &str) -> Option<Rgba8> {
    let [_, r, g, b] = u32::from_str_radix(colour.strip_prefix('#')?, 16)
        .ok()?
        .to_be_bytes();
    Some(Rgba8::rgb(r, g, b))
}

/// The same for the terrain ahead.
const AHEAD: [(f64, &str); 10] = [
    (-100.0, "#40603a"),
    (0.0, "#4a6b34"),
    (100.0, "#587a38"),
    (250.0, "#76893f"),
    (500.0, "#978f48"),
    (1000.0, "#a47f42"),
    (1800.0, "#966035"),
    (2800.0, "#7f4d33"),
    (3800.0, "#93847b"),
    (5000.0, "#d5d5d6"),
];

/// Highest ground taken for sea where no map of the water is at hand: the terrain tiles
/// give the sea a height of zero.
const SEA_M: f64 = 0.0;
/// Lowest ground taken for land there.
const SHORE_M: f64 = 1.0;

fn ramp(stops: &[(f64, &str)], sea: Option<&str>) -> Value {
    let mut expression = vec![
        json!("interpolate"),
        json!(["linear"]),
        json!(["elevation"]),
    ];
    if let Some(sea) = sea {
        expression.extend([json!(SEA_M), json!(sea)]);
    }
    for &(height_m, colour) in stops {
        // With the sea told by its height the lowest land colour starts at the shore.
        let height_m = match sea {
            Some(_) if height_m < SEA_M => continue,
            Some(_) => height_m.max(SHORE_M),
            None => height_m,
        };
        expression.extend([json!(height_m), json!(colour)]);
    }
    Value::Array(expression)
}

/// Colour by height for a map from above; `sea_by_height` draws ground at sea level as
/// water.
pub(crate) fn heights_from_above(paint: &Paint, sea_by_height: bool) -> Value {
    ramp(&paint.heights, sea_by_height.then_some(paint.water))
}

/// Colour by height for the terrain ahead. Ground not yet known stands there at sea level,
/// so the sea is not told by its height: all would be water until the tiles came.
pub(crate) fn heights_ahead() -> Value {
    ramp(&AHEAD, None)
}
