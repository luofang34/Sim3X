//! The map while the crew moves it: the pointer, the keys that lie over the map meanwhile, and the
//! fingers that move it (sec. 8.2; fig. 8-38 to 8-41).

use sim_glass::{Canvas, MapProjection, PageCaps, Point, Rect, Rgba8, Theme, pt};
use sim3x_lines::{Latitude, Longitude};
use sim3x_navigator::{
    MapPageView, MapThing, MapTouch, MapView, PanKey, PanTouch, PanView, Spot, Touch,
};

use super::super::keys::{Key, Look};
use super::super::measured::measured;
use super::super::writing::{Writing, angle, in_lines};
use super::{MAP, OnMap, projection};
use crate::faces::bold;

/// The column over the map, and what stands in it from the top: where the pointer is, and three
/// keys.
pub(super) const COLUMN: Rect = Rect::new(68.0, 0.5, 121.0, 251.0);
const PLACE: Rect = Rect::new(70.0, 2.0, 117.0, 42.0);
const KEYS: [Rect; 3] = [
    Rect::new(70.0, 46.0, 117.0, 65.0),
    Rect::new(70.0, 113.0, 117.0, 65.0),
    Rect::new(70.0, 180.0, 117.0, 65.0),
];
/// How far under the top of its place the word for the mode stands, and the figures.
const LINES: [f32; 2] = [12.0, 31.0];

/// The four marks of the pointer: how far each begins from the place that is pointed at and ends,
/// and how far its outer end reaches to both sides.
const MARK: [f32; 2] = [9.0, 20.0];
const ACROSS: f32 = 5.0;
/// How wide its lines are, and with their dark edges.
const LINE: f32 = 2.0;
const EDGED: f32 = 4.6;

/// The colour of the airspace that is chosen on the map, lighter than it is by itself, and how wide
/// the line is with which it is drawn.
const CHOSEN: Rgba8 = Rgba8::rgb(255, 190, 255);
const CHOSEN_LINE: f32 = 3.0;
/// The disc under a waypoint that is chosen, with its edge and without it.
const DISC: [(f32, Rgba8); 2] = [
    (14.5, Rgba8::rgb(200, 204, 200)),
    (13.2, Rgba8::rgb(68, 68, 68)),
];

pub(super) fn keys(pan: &PanView) -> Vec<Key> {
    let touch = |touch| Touch::Map(MapTouch::Pan(touch));
    let [first, second, third] = KEYS;
    let thing = pan.key.map(|key| {
        let look = match key {
            PanKey::Create => Look::Words(key.as_str().to_owned(), false),
            PanKey::Info(MapThing::Waypoint(waypoint)) => {
                Look::Value(key.as_str().to_owned(), waypoint.ident.as_str().to_owned())
            }
            PanKey::Info(MapThing::Airspace(sector)) => {
                Look::Value(key.as_str().to_owned(), in_lines(sector.name.as_str()))
            }
        };
        Key::new(first, look, touch(PanTouch::Thing))
    });
    let next = Key::words(second, PanView::NEXT, touch(PanTouch::Next)).working(pan.has_next);
    let edit = Key::words(third, PanView::EDIT, touch(PanTouch::EditPlan));
    thing.into_iter().chain([next, edit]).collect()
}

/// Draws the column that those keys stand in, with the bearing and the distance of the pointer.
pub(super) fn draw(canvas: &mut Canvas<'_>, pan: &PanView, writing: &Writing) {
    canvas.fill(COLUMN, Theme::BLACK);
    let [title, figures] = LINES.map(|down| PLACE.y + down);
    let middle = PLACE.centre().x;
    canvas.text(
        pt(middle, title),
        bold(PageCaps::LABEL, Theme::WHITE),
        PanView::TITLE,
    );
    let style = bold(PageCaps::LABEL, Theme::WHITE);
    let half = PLACE.w / 2.0;
    canvas.text_fitted(
        pt(PLACE.x + 2.0, figures),
        style.left(),
        half - 12.0,
        &angle(pan.bearing),
    );
    measured(
        canvas,
        pt(PLACE.right() - 2.0, figures),
        style.right(),
        half + 6.0,
        &writing.distance_or_dashes(pan.distance),
    );
}

/// Draws what lies under a waypoint to which the pointer points: its symbol comes over that.
pub(super) fn beneath(canvas: &mut Canvas<'_>, pan: &PanView, map: &MapProjection) {
    if let Some(PanKey::Info(MapThing::Waypoint(waypoint))) = pan.key {
        let at = map.project(waypoint.latitude.get(), waypoint.longitude.get());
        for (radius, colour) in DISC {
            canvas.disc(at, radius, colour);
        }
    }
}

/// Draws the pointer over the `map`, and an airspace to which it points lighter than the rest.
pub(super) fn pointer(
    canvas: &mut Canvas<'_>,
    pan: &PanView,
    map: &MapProjection,
    on_map: &OnMap<'_>,
) {
    if let Some(space) = on_map.chosen {
        let ends = space.outline.iter().chain(space.outline.first());
        let ends = ends.map(|end| map.project(end.lat_deg, end.lon_deg));
        canvas.path(&ends.collect::<Vec<Point>>(), CHOSEN_LINE, CHOSEN);
    }
    let at = map.project(pan.pointer.latitude.get(), pan.pointer.longitude.get());
    let [inner, outer] = MARK;
    let marks = [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]].map(|[x, y]: [f32; 2]| {
        let end = pt(at.x + x * outer, at.y + y * outer);
        let stem = [pt(at.x + x * inner, at.y + y * inner), end];
        let bar = [-ACROSS, ACROSS].map(|far| pt(end.x + y * far, end.y + x * far));
        [stem, bar]
    });
    for (wide, ink) in [(EDGED, Theme::BLACK), (LINE, Theme::WHITE)] {
        for line in marks.iter().flatten() {
            canvas.path(line, wide, ink);
        }
    }
}

/// The place on the earth that lies at `at` on the page.
fn spot(map: &MapProjection, at: Point) -> Option<Spot> {
    let [latitude, longitude] = map.unproject(at);
    Some(Spot {
        latitude: Latitude::new(latitude).ok()?,
        longitude: Longitude::new(longitude).ok()?,
    })
}

/// The map on `page`, if that can be moved.
fn movable(page: &MapView) -> Option<(&MapPageView, MapProjection)> {
    let MapView::Shown(page) = page else {
        return None;
    };
    let looks = page.looks.as_ref()?;
    Some((page, projection(looks, page.range)))
}

/// Whether the map lies free at `at` on the page.
pub(in crate::navigator) fn is_free(page: &MapView, at: Point) -> bool {
    movable(page).is_some_and(|(page, _)| {
        let is_covered = page.pan.is_some() && COLUMN.contains(at);
        MAP.contains(at) && !is_covered
    })
}

/// What a touch of the map itself does, at `at` on the page.
pub(in crate::navigator) fn touched(page: &MapView, at: Point) -> Option<Touch> {
    let (_, map) = movable(page).filter(|_| is_free(page, at))?;
    Some(Touch::Map(MapTouch::Pan(PanTouch::Point(spot(&map, at)?))))
}

/// What a finger does that has hold of the map and has moved `by` since it was last looked at: the
/// ground goes with it.
pub(in crate::navigator) fn moved(page: &MapView, by: Point) -> Option<Touch> {
    let (_, map) = movable(page)?;
    let middle = map.rect.centre();
    let to = spot(&map, pt(middle.x - by.x, middle.y - by.y))?;
    Some(Touch::Map(MapTouch::Pan(PanTouch::Move(to))))
}
