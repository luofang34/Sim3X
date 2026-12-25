//! Red crosses: over the aircraft while the satellites give no position, and over a map that
//! cannot be relied on.

use sim_glass::{Canvas, Lost, MapProjection, PageCaps, Rect, Theme, pt};

use sim3x_avionics::Suite;

use super::super::super::style::bold;
use super::super::super::symbols;

/// Half the side of the square over the aircraft, pixels.
const HALF: f32 = 23.0;

/// Width of the cross over the map of a page, pixels.
const ON_PAGE: f32 = 11.0;
/// Where that cross ends: so far from the edges of the map beside and above it, and so far from
/// its foot, where the scales stand, pixels. After the guide's picture of the terrain page.
const ENDS: [f32; 2] = [17.0, 37.0];
/// The same over a small map, and how wide one is at most.
const ON_SMALL: f32 = 6.0;
const SMALL: f32 = 400.0;

/// The two diagonals of `r` in red.
pub(crate) fn crossed(c: &mut Canvas<'_>, r: Rect, width: f32) {
    let (left, right) = ([r.x, r.right()], [r.right(), r.x]);
    for [from, to] in [left, right] {
        c.line(pt(from, r.y), pt(to, r.bottom()), width, Theme::RED);
    }
}

/// A whole map crossed out. What is drawn on it stays to be read: only the ground beneath it
/// failed.
pub(crate) fn map(c: &mut Canvas<'_>, rect: Rect) {
    if rect.w < SMALL {
        return crossed(c, rect.inset(ON_SMALL), ON_SMALL);
    }
    let [edge, foot] = ENDS;
    let (above, _) = rect.split_bottom(foot - edge);
    crossed(c, above.inset(edge), ON_PAGE);
}

/// The aircraft where it was last known to be, crossed out, with the name of what is
/// missing.
pub(super) fn draw(c: &mut Canvas<'_>, suite: &Suite, map: &MapProjection) {
    let Some(last) = suite.flight.last_fix else {
        return;
    };
    let at = map.project(last.at.lat_deg, last.at.lon_deg);
    if !map.rect.contains(at) {
        return;
    }
    let heading = suite.sensed.attitude.and_then(|a| a.heading_deg);
    let nose = heading.map_or(last.track_deg, |deg| deg + suite.flight.variation_deg);
    let square = Rect::centred(at, HALF * 2.0, HALF * 2.0);
    c.lost(square, Lost::ON_GROUND, |c| {
        symbols::ownship(c, at, map.screen_angle(nose), 18.0);
    });
    let style = bold(PageCaps::TITLE, Theme::YELLOW);
    c.rimmed_text(at, style, (1.5, Theme::BLACK), "GPS");
}
