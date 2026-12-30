//! Where a map looks, and what stands round it: the range, the north arrow, the zoom
//! buttons and the compass arc.

mod arc;
mod keys;
mod strokes;

use sim_glass::{
    Canvas, MapContent, MapProjection, MapView, PageCaps, Point, Rect, Rgba8, TopDownView, Ui, pt,
};

use sim3x_avionics::Suite;
use sim3x_avionics::earth::{FEET_PER_NM, LatLon, METRES_PER_NM, wrap_360};
use sim3x_avionics::suite::settings::{ColourMode, MapOrientation};

use super::super::View;
use super::super::act::{Act, MapAct, Page};
use super::super::detail::Shows;
use super::super::forms::rimmed_measured;
use super::super::painter::SCREEN;
use super::super::state::{BAR_PX, MapLook, nearest_range, north_is_set};
use super::super::style::bold;
use super::super::symbols::Ground;
use super::traffic;

pub(crate) use arc::compass_arc;
pub(crate) use keys::{INSET_KEYS_W, frame as frame_keys, inset_keys, zoom_buttons};
pub(crate) use strokes::{
    Across, Pattern, TEES_PX, across, patterned, tees, toothed, visible_length, visible_middle,
};

/// How far down the map the aircraft stands when the way ahead is up, as a part of its
/// height.
const AHEAD: f32 = 0.68;

/// The dashes between the two points of a measured distance.
pub(crate) const MEASURED: Pattern = Pattern {
    mark: 4.0,
    step: 8.0,
};
/// Those of the sides of the synthetic view, page 262.
pub(crate) const VIEW_AHEAD: Pattern = Pattern {
    mark: 6.5,
    step: 8.7,
};
/// Those round areas of weather, pages 206 and 207.
pub(crate) const WEATHER: Pattern = Pattern {
    mark: 6.4,
    step: 11.7,
};

/// Draws a chain of lines in dashes.
pub(crate) fn dashed(c: &mut Canvas<'_>, points: &[Point], width: f32, colour: Rgba8) {
    patterned(c, SCREEN, points, Pattern::DASHES, width, colour);
}

/// Draws a chain of lines in dots.
pub(crate) fn dotted(c: &mut Canvas<'_>, points: &[Point], width: f32, colour: Rgba8) {
    patterned(c, SCREEN, points, Pattern::DOTS, width, colour);
}

/// How a map is framed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Framing {
    /// Its rectangle.
    pub(crate) rect: Rect,
    /// What half of its width spans, nautical miles.
    pub(crate) range_nm: f64,
    /// The aircraft stands below the middle when the way ahead is up.
    pub(crate) ahead: bool,
}

impl Framing {
    /// A map in `rect` whose scale bar carries `scale_nm`.
    pub(crate) fn of_scale(rect: Rect, scale_nm: f64) -> Self {
        Self {
            rect,
            range_nm: scale_nm * f64::from(rect.w) / (2.0 * BAR_PX),
            ahead: false,
        }
    }

    /// The range its scale bar carries, nautical miles.
    fn scale_nm(&self) -> f64 {
        nearest_range(self.range_nm * 2.0 * BAR_PX / f64::from(self.rect.w))
    }
}

/// Which way is up now, true, and whether that is north. Above `scale_nm` the pilot may
/// want north.
fn upward(suite: &Suite, look: &MapLook, scale_nm: f64) -> (f64, bool) {
    let setup = &suite.settings.map;
    let Some(fix) = suite.flight.last_fix else {
        return (0.0, true);
    };
    let north = look.turned_north;
    if north.unwrap_or_else(|| north_is_set(suite, scale_nm)) {
        return (0.0, true);
    }
    let course = suite.fms.guidance.map(|g| g.shown_deg);
    let course = course.filter(|_| setup.orientation == MapOrientation::CourseUp);
    let slow = fix.ground_speed_kt < 5.0;
    let heading = suite.sensed.attitude.and_then(|a| a.heading_deg);
    let variation = suite.flight.variation_deg;
    let up = match (course, slow, heading) {
        (Some(course), _, _) => course,
        // A track is meaningless while standing.
        (None, true, Some(heading)) => heading + variation,
        _ => fix.track_deg,
    };
    (wrap_360(up), false)
}

/// What is up on a map that is turned as the map page is, true.
pub(crate) fn up(suite: &Suite, look: &MapLook, framing: Framing) -> f64 {
    upward(suite, look, framing.scale_nm()).0
}

/// The projection of a map that follows the aircraft, or looks where it was dragged to.
/// Without a position it stays where the aircraft was last known to be.
pub(crate) fn frame(suite: &Suite, look: &MapLook, framing: Framing) -> Option<MapProjection> {
    let here = suite.flight.last_fix.map(|fix| fix.at);
    let (up, north) = upward(suite, look, framing.scale_nm());
    let centre = match (look.centre, here) {
        (Some(centre), _) => centre,
        (None, Some(here)) if framing.ahead && !north => {
            let rect = framing.rect;
            let below = rect.h * (AHEAD - 0.5);
            here.moved(up, framing.range_nm * f64::from(below / (rect.w / 2.0)))
        }
        (None, Some(here)) => here,
        (None, None) => return None,
    };
    Some(looking_at(centre, up, framing))
}

/// The projection of a map that looks at `centre`.
pub(crate) fn looking_at(centre: LatLon, up_true_deg: f64, framing: Framing) -> MapProjection {
    let rect = framing.rect;
    let metres = framing.range_nm * METRES_PER_NM;
    MapProjection {
        lat_deg: centre.lat_deg,
        lon_deg: centre.lon_deg,
        zoom: MapProjection::zoom_for(centre.lat_deg, metres, f64::from(rect.w) / 2.0),
        up_true_deg,
        rect,
    }
}

/// Whether a map or a chart coloured by `mode` is drawn for the night now. By itself it is
/// between seven in the evening and six by the sun where the aircraft is.
pub(crate) fn night(suite: &Suite, mode: ColourMode) -> bool {
    match mode {
        ColourMode::Day => false,
        ColourMode::Night => true,
        ColourMode::Auto => {
            let here = suite.sensed.utc_s.zip(suite.sensed.gps);
            here.is_some_and(|(utc_s, fix)| {
                let hour = (utc_s / 3_600.0 + fix.at.lon_deg / 15.0).rem_euclid(24.0);
                !(6.0..19.0).contains(&hour)
            })
        }
    }
}

/// The picture of the ground beneath a map, as the map is set up.
pub(crate) fn ground(view: &View<'_>, id: &str, projection: MapProjection) -> MapView {
    let mut detail = Shows::on(view, &projection).ground_parts();
    // The page letters the taxiways itself when the database has their names.
    detail.taxiway_names &= !view.cache.around.has_taxiway_names();
    MapView {
        id: id.to_owned(),
        rect: projection.rect,
        content: MapContent::TopDown(TopDownView { projection, detail }),
    }
}

/// The same with nothing but waters, borders and towns on black, which leaves the colours to
/// what is drawn over it.
pub(crate) fn bare_ground(view: &View<'_>, id: &str, projection: MapProjection) -> MapView {
    let mut bare = ground(view, id, projection);
    if let MapContent::TopDown(TopDownView { detail, .. }) = &mut bare.content {
        detail.topography = false;
        detail.roads = false;
    }
    bare
}

/// What stands round a map with a range of its own, whose keys do `zooms`.
pub(crate) fn chrome_of(
    ui: &mut Ui<'_, '_, Act>,
    view: &View<'_>,
    map: &MapProjection,
    zooms: [Act; 2],
) {
    let ground = Shows::on(view, map).ground();
    if is_turned(map) {
        north_arrow(ui, map, ground);
    }
    scale(ui, map, ground, 0.0);
    cross_failed(ui, view, map.rect);
    zoom_buttons(ui, view.suite, map.rect, zooms);
}

/// Crosses out the map in `rect` that fills the page, or the window in its place, while the
/// host cannot draw it. Drawn before the map's keys, which still work and lie over the cross.
pub(crate) fn cross_failed(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, rect: Rect) {
    if view.state.host.lacks_page() {
        super::layers::crossed_map(ui.canvas, rect);
    }
}

/// What stands round the small map of a window, beside its keys.
pub(crate) fn inset_chrome(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, map: &MapProjection) {
    let ground = Shows::on(view, map).ground();
    if is_turned(map) {
        north_arrow(ui, map, ground);
    }
    scale(ui, map, ground, 6.0);
    traffic::status_in_corner(ui.canvas, view.suite, map);
}

/// Whether north is not up.
fn is_turned(map: &MapProjection) -> bool {
    map.up_true_deg.abs() >= f64::EPSILON
}

/// What stands round a map: its frame is drawn over every symbol.
pub(crate) fn chrome(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, map: &MapProjection) {
    let rect = map.rect;
    let ground = Shows::on(view, map).ground();
    // On the map page the arrow turns the map, on a chart it shows where north is, and
    // elsewhere it is there while the map is turned.
    let is_button = view.state.page == Page::Map;
    if is_button || view.state.page == Page::Charts || is_turned(map) {
        north_arrow(ui, map, ground);
    }
    if is_button {
        ui.hit(arrow(map), Act::Map(MapAct::ToggleNorth));
    }
    scale(ui, map, ground, super::features::strip_h(view, rect.w));
    cross_failed(ui, view, rect);
    map_keys(ui, view, rect);
}

/// Whether `map` looks at a place. Nothing has a place on one that does not.
pub(crate) fn is_somewhere(map: &MapProjection) -> bool {
    let looks = [map.lat_deg, map.lon_deg, map.zoom, map.up_true_deg];
    looks.into_iter().all(f64::is_finite)
}

/// What is left of a map that looks at no place: a cross, and the keys it has in `rect`.
pub(crate) fn nowhere(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, rect: Rect) {
    super::layers::crossed_map(ui.canvas, rect);
    map_keys(ui, view, rect);
}

/// The keys over the map of the page.
fn map_keys(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, rect: Rect) {
    let zooms = [1, -1].map(|steps| Act::Map(MapAct::Zoom(steps)));
    let back = view.state.map.centre.map(|_| Act::Map(MapAct::Recentre));
    keys::strip(ui, view.suite, rect, zooms, back);
}

/// Where the arrow to true north is.
fn arrow(map: &MapProjection) -> Rect {
    Rect::centred(pt(map.rect.x + 38.0, map.rect.y + 38.0), 64.0, 64.0)
}

/// The arrow to true north. It stands on a disc while north is up.
fn north_arrow(ui: &mut Ui<'_, '_, Act>, map: &MapProjection, ground: Ground) {
    const DISC: Rgba8 = Rgba8::rgba(36, 67, 110, 190);
    const RING: Rgba8 = Rgba8::rgb(160, 164, 168);
    let at = arrow(map).centre();
    if !is_turned(map) {
        ui.canvas.disc(at, 34.0, DISC);
        ui.canvas.ring(at, 33.5, 1.5, RING);
    }
    ui.canvas.placed(at, map.screen_angle(0.0), |c| {
        let shape = [
            pt(0.0, -30.0),
            pt(16.0, 19.0),
            pt(0.0, 10.5),
            pt(-16.0, 19.0),
        ];
        c.edged_polygon(&shape, ground.ink(), 3.0, ground.edge());
        c.text(pt(0.0, -0.5), bold(PageCaps::SMALL, ground.edge()), "N");
    });
}

/// The range a map is set to, nautical miles: what its scale bar spans.
pub(crate) fn scale_nm(map: &MapProjection) -> f64 {
    nearest_range(BAR_PX * map.metres_per_pixel() / METRES_PER_NM)
}

/// The range, and a bar that spans as much of the ground as it says, in the lower right of a
/// map of whose foot `foot` pixels are taken.
pub(crate) fn scale(ui: &mut Ui<'_, '_, Act>, map: &MapProjection, ground: Ground, foot: f32) {
    let px_per_nm = METRES_PER_NM / map.metres_per_pixel();
    let range = scale_nm(map);
    let long = (range * px_per_nm) as f32;
    let (number, unit) = scale_text(range);
    let (ink, edge) = (ground.ink(), (1.6, ground.edge()));
    let (right, y) = (map.rect.right() - 9.0, map.rect.bottom() - foot - 7.0);
    let style = bold(PageCaps::LABEL, ink);
    rimmed_measured(ui, pt(right - 3.0, y - 13.0), style, edge, (&number, unit));
    let left = right - long;
    let bar = [
        pt(left, y - 5.0),
        pt(left, y),
        pt(right, y),
        pt(right, y - 5.0),
    ];
    ui.canvas.path(&bar, 4.6, ground.edge());
    ui.canvas.path(&bar, 2.0, ink);
}

/// A range as the scale bar carries it: the closest are in feet.
pub(crate) fn scale_text(nm: f64) -> (String, &'static str) {
    if nm < 0.15 {
        (format!("{:.0}", nm * FEET_PER_NM), "FT")
    } else {
        (nm.to_string(), "NM")
    }
}
