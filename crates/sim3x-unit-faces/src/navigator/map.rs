//! The page with the map (fig. 8-1). The ground is a map of the frame, which lies beneath the
//! pictures; what the unit does not know itself is lent for one picture as [`OnMap`].

use avionics_base::earth::{LatLon, METRES_PER_NM};
use avionics_base::navdata::NavPoint;
use sim_glass::MapView as GroundView;
use sim_glass::{
    Canvas, GlassError, MapContent, MapDetail, MapProjection, PageCaps, Point, Rect, Theme,
    TopDownView,
};
use sim3x_chart::rings::LevelsOff;
use sim3x_chart::route::{ActiveLeg, Leg};
use sim3x_chart::symbols::Known;
use sim3x_navigator::{
    MapLooks, MapPageView, MapRange, MapShows, MapTouch, MapView, Navigator, PageView, Screen,
    Touch,
};

use super::PLACE;
use super::keys::Key;
use super::writing::Writing;
use crate::faces::bold;

mod chart;
mod corners;
mod marks;
mod menu;
mod setup;

use marks::Layer;
pub use marks::Nearby;
pub(super) use setup::LIST;

/// What the ground beneath the page is called, the same from frame to frame.
const GROUND: &str = "navigator";
/// The map in the room of the unit. On the screen it begins at whole pixels, or its picture would
/// be blurred.
pub(crate) const MAP: Rect = Rect::new(68.0, 0.5, 412.0, 251.0);
/// How long the scale is.
const LENGTH: f32 = 46.0;
/// The leg being flown.
pub(crate) const ACTIVE: ActiveLeg = ActiveLeg {
    width: 5.4,
    core: None,
};

/// What lies on the map that the unit does not know itself, lent for one picture.
pub struct OnMap<'a> {
    /// The legs of the plan that is flown.
    pub legs: Vec<Leg<'a>>,
    /// Its points, each with whether it is the one flown to.
    pub points: Vec<(bool, &'a NavPoint)>,
    /// What a database knows of one of them.
    pub known: &'a dyn Fn(&NavPoint) -> Known,
    /// What lies around.
    pub near: Nearby<'a>,
    /// Where the aircraft comes to the altitude that is selected.
    pub levels_off: Option<LevelsOff>,
    /// The ground cannot be drawn.
    pub is_lost: bool,
}

/// Nothing: what a page without a map has.
impl Default for OnMap<'_> {
    fn default() -> Self {
        Self {
            legs: Vec::new(),
            points: Vec::new(),
            known: &nowhere_known,
            near: Nearby::default(),
            levels_off: None,
            is_lost: false,
        }
    }
}

const fn nowhere_known(_: &NavPoint) -> Known {
    Known::Place
}

/// The page with the map, if that is on `screen`.
fn shown(screen: &Screen) -> Option<&MapPageView> {
    let Screen::Page(view) = screen else {
        return None;
    };
    match &view.page {
        PageView::Map(MapView::Shown(page) | MapView::Corners(page)) => Some(page),
        _ => None,
    }
}

/// What a map wants to know of a database.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapSight {
    /// Where its middle is.
    pub centre: LatLon,
    /// How far it reaches from there to its sides, nautical miles.
    pub reach_nm: f64,
    /// What it shows.
    pub shows: MapShows,
}

impl MapSight {
    /// That of the map on the screen of `unit`, if there is one that knows where to look.
    #[must_use]
    pub fn of(unit: &Navigator) -> Option<Self> {
        let screen = unit.screen()?;
        let page = shown(&screen)?;
        let map = projection(page.looks.as_ref()?, page.range);
        let half_px = f64::from(MAP.w.max(MAP.h)) / 2.0;
        Some(Self {
            centre: LatLon::new(map.lat_deg, map.lon_deg),
            reach_nm: half_px * map.metres_per_pixel() / METRES_PER_NM,
            shows: page.shows,
        })
    }
}

fn projection(looks: &MapLooks, range: MapRange) -> MapProjection {
    let (latitude, longitude) = looks.at;
    let metres = range.nautical_miles() * METRES_PER_NM;
    MapProjection {
        lat_deg: latitude.get(),
        lon_deg: longitude.get(),
        zoom: MapProjection::zoom_for(latitude.get(), metres, f64::from(LENGTH)),
        up_true_deg: looks.up.map_or(0.0, |up| up.get()),
        rect: MAP,
    }
}

/// The ground beneath the picture of `screen`, where it lies on the screen of the aircraft.
pub(crate) fn ground(screen: &Screen) -> Option<GroundView> {
    let page = shown(screen)?;
    let map = projection(page.looks.as_ref()?, page.range);
    let rect = Rect::new(PLACE.x + MAP.x, PLACE.y + MAP.y, MAP.w, MAP.h);
    let projection = MapProjection { rect, ..map };
    let shows = &page.shows;
    let detail = MapDetail {
        topography: shows.setup().topography,
        // The sea, the lakes and the large rivers are one thing to those who draw them, and a map
        // without a coast would mislead.
        water: true,
        small_water: shows.water(),
        roads: shows.roads(),
        places: shows.cities(),
        borders: shows.borders(),
        airport_surface: false,
        taxiway_names: false,
        ..MapDetail::default()
    };
    Some(GroundView {
        id: GROUND.to_owned(),
        rect,
        content: MapContent::TopDown(TopDownView { projection, detail }),
    })
}

/// Draws what lies on that ground, each part of it on a `layer` over those before it.
///
/// # Errors
///
/// Returns that of a layer; those after it are not drawn.
pub(crate) fn chart(
    layer: Layer<'_>,
    screen: &Screen,
    on_map: &OnMap<'_>,
) -> Result<(), GlassError> {
    shown(screen).map_or(Ok(()), |page| chart::draw(layer, page, on_map))
}

/// The keys of the pages with the map, and of those behind its menu.
pub(super) fn keys(page: &MapView) -> Vec<Key> {
    match page {
        MapView::Shown(page) => corners::keys(page, false),
        MapView::Corners(page) => corners::keys(page, true),
        MapView::Menu(_) => menu::of_menu(),
        MapView::Overlays(page) => menu::of_overlays(page),
        MapView::Setup(page) => setup::keys(page),
    }
}

/// Draws what stands beneath those keys, and beside what lies on the map.
pub(super) fn draw(canvas: &mut Canvas<'_>, page: &MapView, writing: &Writing) {
    match page {
        MapView::Shown(page) => round(canvas, page, writing),
        MapView::Corners(page) => {
            round(canvas, page, writing);
            corners::chosen(canvas, page, writing);
        }
        MapView::Menu(left_out) => menu::menu(canvas, *left_out),
        MapView::Overlays(_) => menu::overlays(canvas),
        MapView::Setup(page) => setup::draw(canvas, page),
    }
}

/// What stands round the edge of the map, or in place of one.
fn round(canvas: &mut Canvas<'_>, page: &MapPageView, writing: &Writing) {
    if let Some(looks) = &page.looks {
        corners::draw(canvas, page, &projection(looks, page.range), writing);
    } else {
        let style = bold(PageCaps::TITLE, Theme::YELLOW);
        canvas.text(MAP.centre(), style, MapPageView::NO_POSITION);
    }
}

/// What the finger does that came down at `start` on the page and is at `at` now, if it has hold
/// of the slider in the menu.
pub(super) fn dragged(page: &MapView, start: Point, at: Point) -> Option<Touch> {
    let MapView::Menu(left_out) = page else {
        return None;
    };
    let step = menu::left_out(start, at).filter(|step| step != left_out)?;
    Some(Touch::Map(MapTouch::LeaveOut(step)))
}
