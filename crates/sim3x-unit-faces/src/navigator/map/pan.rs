//! The map while the crew moves it: the pointer, the keys that lie over the map meanwhile, and the
//! fingers that move it (sec. 8.2; fig. 8-38 to 8-41).

use avionics_base::earth::LatLon;
use sim_glass::{Canvas, MapProjection, PageCaps, Point, Rect, Rgba8, Theme, pt};
use sim3x_chart::airspace::Airspace;
use sim3x_lines::{Latitude, Longitude};
use sim3x_navigator::{
    EditTouch, MapPageView, MapThing, MapTouch, MapView, PanKey, PanTouch, PanView, Spot, Touch,
    Waypoint,
};

use super::super::entries::wrapped;
use super::super::keys::{Key, Look};
use super::super::measured::measured;
use super::super::writing::{Writing, angle, in_lines};
use super::{MAP, OnMap, edit, projection};
use crate::faces::bold;

/// The area to which the pointer on the map points, lent for one picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Chosen<'a> {
    /// An airspace.
    Airspace(Airspace<'a>),
    /// A place on the ground of an airport where pilots go wrong.
    HotSpot {
        /// Its outlines.
        outlines: &'a [Vec<LatLon>],
        /// What pilots are told of it.
        note: &'a str,
    },
}

impl Chosen<'_> {
    fn outlines(&self) -> impl Iterator<Item = &[LatLon]> {
        let (one, more) = match self {
            Self::Airspace(space) => (Some(space.outline), [].as_slice()),
            Self::HotSpot { outlines, .. } => (None, *outlines),
        };
        one.into_iter().chain(more.iter().map(Vec::as_slice))
    }
}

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

/// How high a line of what is told of a hot spot is, and how much wider than its letters.
const NOTE_LINE: f32 = 18.0;
const NOTE_EDGE: f32 = 8.0;

/// The four marks of the pointer: how far each begins from the place that is pointed at and ends,
/// and how far its outer end reaches to both sides.
const MARK: [f32; 2] = [9.0, 20.0];
const ACROSS: f32 = 5.0;
/// How wide its lines are, and with their dark edges.
const LINE: f32 = 2.0;
const EDGED: f32 = 4.6;

/// The colour of the area that is chosen on the map, lighter than it is by itself, and how wide the
/// line is with which it is drawn.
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
            PanKey::Info(MapThing::HotSpot(name)) => {
                Look::Value(key.as_str().to_owned(), in_lines(name.as_str()))
            }
        };
        let is_more = !matches!(key, PanKey::Info(MapThing::HotSpot(_)));
        // The figure has this key like the others, though all is told on the map.
        Key::new(first, look, touch(PanTouch::Thing))
            .working(is_more)
            .lit(true)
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
        disc(canvas, &waypoint, map);
    }
}

/// Draws that under one waypoint.
pub(super) fn disc(canvas: &mut Canvas<'_>, waypoint: &Waypoint, map: &MapProjection) {
    let at = map.project(waypoint.latitude.get(), waypoint.longitude.get());
    for (radius, colour) in DISC {
        canvas.disc(at, radius, colour);
    }
}

/// Draws the pointer over the `map`, and an airspace to which it points lighter than the rest.
pub(super) fn pointer(
    canvas: &mut Canvas<'_>,
    pan: &PanView,
    map: &MapProjection,
    on_map: &OnMap<'_>,
) {
    for outline in on_map.chosen.iter().flat_map(Chosen::outlines) {
        let ends = outline.iter().chain(outline.first());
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
    if let Some(Chosen::HotSpot { outlines, note }) = on_map.chosen {
        let ends = outlines.iter().flatten();
        let ends = ends.map(|end| map.project(end.lat_deg, end.lon_deg));
        note_over(canvas, ends, note);
    }
}

/// Letters what pilots are told of an area between these `ends` over it, as far beside the keys and
/// on the map as it has to be to be read whole.
fn note_over(canvas: &mut Canvas<'_>, ends: impl Iterator<Item = Point>, note: &str) {
    let ends: Vec<Point> = ends.collect();
    let middle = |of: fn(&Point) -> f32| {
        let least = ends.iter().map(of).fold(f32::INFINITY, f32::min);
        let most = ends.iter().map(of).fold(f32::NEG_INFINITY, f32::max);
        f32::midpoint(least, most)
    };
    let style = bold(PageCaps::ROW, Theme::WHITE);
    let free = Rect::new(COLUMN.right(), MAP.y, MAP.right() - COLUMN.right(), MAP.h).inset(4.0);
    let lines = wrapped(canvas, style, free.w - NOTE_EDGE, note);
    let high = NOTE_LINE * lines.len() as f32;
    let top = middle(|at| at.y) - high / 2.0;
    let top = top.min(free.bottom() - high).max(free.y);
    for (nth, line) in lines.iter().enumerate() {
        let wide = canvas.width(style, line) + NOTE_EDGE;
        let half = wide / 2.0;
        let x = middle(|at| at.x)
            .min(free.right() - half)
            .max(free.x + half);
        let y = top + NOTE_LINE * (nth as f32 + 0.5);
        let plate = Rect::centred(pt(x, y), wide, NOTE_LINE);
        canvas.fill(plate, Theme::BLACK);
        canvas.text(plate.centre(), style, line);
    }
}

/// The place on the earth that lies at `at` on the page.
pub(super) fn spot(map: &MapProjection, at: Point) -> Option<Spot> {
    let [latitude, longitude] = map.unproject(at);
    Some(Spot {
        latitude: Latitude::new(latitude).ok()?,
        longitude: Longitude::new(longitude).ok()?,
    })
}

/// The map on `page`, if that can be moved.
pub(super) fn movable(page: &MapView) -> Option<(&MapPageView, MapProjection)> {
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
        MAP.contains(at) && !is_covered && edit::is_free(page, at)
    })
}

/// What a touch of the map itself does, at `at` on the page.
pub(in crate::navigator) fn touched(page: &MapView, at: Point) -> Option<Touch> {
    let (shown, map) = movable(page).filter(|_| is_free(page, at))?;
    let at = spot(&map, at)?;
    Some(Touch::Map(match shown.edit {
        Some(_) => MapTouch::Edit(EditTouch::Enter(at)),
        None => MapTouch::Pan(PanTouch::Point(at)),
    }))
}

/// What a finger does that has hold of the map, is at `at` and has moved `by` since it was last
/// looked at: the ground goes with it, or what it pulls of the plan.
pub(in crate::navigator) fn moved(page: &MapView, at: Point, by: Point) -> Option<Touch> {
    let (shown, map) = movable(page)?;
    let middle = map.rect.centre();
    let centre = spot(&map, pt(middle.x - by.x, middle.y - by.y))?;
    Some(Touch::Map(match shown.edit {
        Some(_) => MapTouch::Edit(EditTouch::Pull {
            to: spot(&map, at)?,
            centre,
        }),
        None => MapTouch::Pan(PanTouch::Move(centre)),
    }))
}
