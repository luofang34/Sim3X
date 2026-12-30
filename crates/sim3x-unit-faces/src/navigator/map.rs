//! The page with the map (fig. 8-1). The ground is a map of the frame, which lies beneath the
//! pictures; what the unit does not know itself is lent for one picture as [`OnMap`].

use avionics_base::earth::METRES_PER_NM;
use avionics_base::navdata::NavPoint;
use sim_glass::{
    Canvas, MapContent, MapDetail, MapProjection, MapView, PageCaps, Point, Rect, Theme,
    TopDownView, polar, pt,
};
use sim3x_chart::points::plan;
use sim3x_chart::route::{ActiveLeg, Leg};
use sim3x_chart::symbols::{self, Ground, Known};
use sim3x_chart::{Room, lost};
use sim3x_navigator::{MapLooks, MapPageView, MapRange, PageView, Screen};

use super::PLACE;
use super::measured::rimmed;
use crate::faces::bold;

/// What the ground beneath the page is called, the same from frame to frame.
const GROUND: &str = "navigator";
/// The map in the room of the unit. On the screen it begins at whole pixels, or its picture would
/// be blurred.
pub(crate) const MAP: Rect = Rect::new(68.0, 0.5, 412.0, 251.0);
/// How long the scale is.
const LENGTH: f32 = 46.0;
/// Where it begins, its foot and how tall its ends are.
const SCALE: Point = pt(308.5, 244.0);
const END: f32 = 7.0;
/// Where the arrow to the north stands, and the words under it.
const ARROW: Point = pt(112.7, 102.0);
const ORIENTATION: Point = pt(111.4, 138.5);
/// The leg being flown.
pub(crate) const ACTIVE: ActiveLeg = ActiveLeg {
    width: 5.4,
    core: None,
};
/// How large the aircraft is.
const AIRCRAFT: f32 = 21.0;
/// The disc that stands for it while nobody knows where its nose points, and that disc with its
/// edge. Assumed.
const DISC: [f32; 2] = [4.0, 5.5];

/// What lies on the map that the unit does not know itself, lent for one picture.
pub struct OnMap<'a> {
    /// The legs of the plan that is flown.
    pub legs: Vec<Leg<'a>>,
    /// Its points, each with whether it is the one flown to.
    pub points: Vec<(bool, &'a NavPoint)>,
    /// What a database knows of one of them.
    pub known: &'a dyn Fn(&NavPoint) -> Known,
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
            is_lost: false,
        }
    }
}

const fn nowhere_known(_: &NavPoint) -> Known {
    Known::Place
}

/// The map that the page on `screen` shows, if it is one and knows where to look.
fn shown(screen: &Screen) -> Option<(MapLooks, MapProjection)> {
    let Screen::Page(view) = screen else {
        return None;
    };
    let PageView::Map(MapPageView {
        range,
        looks: Some(looks),
        ..
    }) = &view.page
    else {
        return None;
    };
    Some((*looks, projection(looks, *range)))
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
pub(crate) fn ground(screen: &Screen) -> Option<MapView> {
    let (_, map) = shown(screen)?;
    let rect = Rect::new(PLACE.x + MAP.x, PLACE.y + MAP.y, MAP.w, MAP.h);
    let projection = MapProjection { rect, ..map };
    let detail = MapDetail {
        airport_surface: false,
        taxiway_names: false,
        ..MapDetail::default()
    };
    Some(MapView {
        id: GROUND.to_owned(),
        rect,
        content: MapContent::TopDown(TopDownView { projection, detail }),
    })
}

/// Draws what lies on the ground: the plan, and over it the aircraft (table 8-1).
pub(crate) fn chart(canvas: &mut Canvas<'_>, screen: &Screen, on_map: &OnMap<'_>) {
    let Some((looks, map)) = shown(screen) else {
        return;
    };
    canvas.clipped(MAP, |canvas| {
        if on_map.is_lost {
            // The display says so in the same way.
            lost::map(canvas, MAP);
        }
        let points = on_map.points.iter().copied();
        plan(
            canvas,
            &map,
            (&on_map.legs, ACTIVE),
            points,
            &Room::default(),
            |canvas, place, point| {
                let known = (on_map.known)(point);
                symbols::known(canvas, place, point, &known, Ground::Coloured);
            },
        );
        aircraft(canvas, &map, &looks);
    });
}

/// The aircraft, the nose of which is where it is.
fn aircraft(canvas: &mut Canvas<'_>, map: &MapProjection, looks: &MapLooks) {
    let at = map.rect.centre();
    let Some(nose) = looks.nose else {
        let [white, black] = DISC;
        canvas.disc(at, black, Theme::BLACK);
        canvas.disc(at, white, Theme::WHITE);
        return;
    };
    let angle = map.screen_angle(nose.get());
    let middle = polar(at, -symbols::NOSE * AIRCRAFT, angle);
    symbols::ownship(canvas, middle, angle, AIRCRAFT);
}

/// Draws what stands in the corners of the map, or in place of one.
pub(super) fn draw(canvas: &mut Canvas<'_>, page: &MapPageView) {
    let Some(looks) = &page.looks else {
        let style = bold(PageCaps::TITLE, Theme::YELLOW);
        canvas.text(MAP.centre(), style, MapPageView::NO_POSITION);
        return;
    };
    let map = projection(looks, page.range);
    arrow(canvas, map.screen_angle(0.0));
    let words = bold(PageCaps::SMALL, Theme::WHITE);
    rimmed(canvas, ORIENTATION, words, page.up.as_str());
    scale(canvas, page.range);
}

/// The arrow to true north.
fn arrow(canvas: &mut Canvas<'_>, clockwise_rad: f32) {
    let corners = [
        pt(0.0, -22.0),
        pt(16.0, 19.0),
        pt(0.0, 11.0),
        pt(-16.0, 19.0),
    ];
    canvas.placed(ARROW, clockwise_rad, |canvas| {
        canvas.edged_polygon(&corners, Theme::WHITE, 2.0, Theme::BLACK);
        let letter = bold(PageCaps::SMALL, Theme::BLACK);
        canvas.text(pt(0.0, 3.0), letter, "N");
    });
}

/// The scale with its length over it.
fn scale(canvas: &mut Canvas<'_>, range: MapRange) {
    let (left, right) = (SCALE.x, SCALE.x + LENGTH);
    let ends = [
        pt(left, SCALE.y - END),
        SCALE,
        pt(right, SCALE.y),
        pt(right, SCALE.y - END),
    ];
    canvas.path(&ends, 4.6, Theme::BLACK);
    canvas.path(&ends, 2.0, Theme::WHITE);
    let at = pt(SCALE.x + LENGTH / 2.0, SCALE.y - 12.5);
    let style = bold(PageCaps::SMALL, Theme::WHITE);
    rimmed(canvas, at, style, range.as_str());
}
