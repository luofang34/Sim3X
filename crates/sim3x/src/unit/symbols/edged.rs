//! Lines and letters on a map, each with an edge that sets it off from the ground.

use sim_glass::{Canvas, Point, Rgba8, Text, Theme};

/// How wide the edge is that sets what is flown by off from the ground, on a map as in the
/// view ahead, pixels: the route, the gates and the flight path marker have to stand out from
/// every colour of ground. Light colours are lost on high ground without it, and the magenta
/// of the route on any. Only an edge as wide as this covers a whole pixel on either side
/// wherever a line lies between them.
pub(crate) const EDGE_PX: f32 = 2.0;
/// The dark edge round light letters, as wide as in the guide's full size figure of a map,
/// p. 142: round letters of every height there it is 2.2 to 2.4.
const RIM_PX: f32 = 2.2;
/// The light edge round the black letters of a white chart. The guide shows them without one
/// (p. 151); it is there for the shades of near ground, and a wide one would itself be lost
/// on the yellow.
const LIGHT_RIM_PX: f32 = 1.5;

/// The colour of the edge of what is drawn on a map in `colour`. Black is the ink of white
/// charts, over which the colours of near ground can lie.
pub(crate) fn edge_colour(colour: Rgba8) -> Rgba8 {
    if colour == Theme::BLACK {
        Theme::WHITE
    } else {
        Theme::BLACK
    }
}

/// The edge of a chain of lines `width` wide in `colour` on a map, to be drawn before them.
pub(crate) fn edge(c: &mut Canvas<'_>, points: &[Point], width: f32, colour: Rgba8) {
    c.path(points, width + 2.0 * EDGE_PX, edge_colour(colour));
}

/// A line on a map.
pub(crate) fn line(c: &mut Canvas<'_>, [from, to]: [Point; 2], width: f32, colour: Rgba8) {
    edge(c, &[from, to], width, colour);
    c.line(from, to, width, colour);
}

/// Letters on a map.
pub(crate) fn letters(c: &mut Canvas<'_>, at: Point, style: Text, text: &str) {
    let edge = edge_colour(style.colour);
    let wide = if edge == Theme::BLACK {
        RIM_PX
    } else {
        LIGHT_RIM_PX
    };
    c.rimmed_text(at, style, (wide, edge), text);
}
