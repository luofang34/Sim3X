//! The airspaces, each class by its own line.

mod line;

use sim_glass::{Canvas, MapProjection, PageCaps, Point, Rect, Rgba8, Theme, pt};

use avionics_base::earth::LatLon;
use avionics_base::navdata::AirspaceClass;

use crate::lines::{Across, TEES_PX, across, patterned, tees, toothed};
use crate::style::bold;
use crate::symbols::Ground;
use crate::{Room, may_show, traced};
use line::{Edge, SWELLING, line_of};

/// Bytes of lines put into one scene, well below what it holds.
const SCENE_WEIGHT: f32 = 40_000.0;

/// How far inside the edge the altitudes can stand, pixels: the nearest place that is free.
const LABEL_IN_PX: [f32; 3] = [22.0, 34.0, 46.0];
/// The room they take, pixels.
const LABEL_PX: [f32; 2] = [36.0, 38.0];
/// The edge round their letters and lines, pixels.
const RIM_PX: f32 = 1.6;

/// An airspace, lent for one picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Airspace<'a> {
    /// What kind it is.
    pub class: AirspaceClass,
    /// Floor above mean sea level, feet; zero at the surface.
    pub floor_ft: f64,
    /// Ceiling above mean sea level, feet.
    pub ceiling_ft: f64,
    /// Its outline, not closed.
    pub outline: &'a [LatLon],
}

/// An airspace as it falls on a map.
#[derive(Debug, Clone)]
pub struct Laid<'a> {
    space: Airspace<'a>,
    /// Its outline, closed.
    points: Vec<Point>,
    /// It takes a step back, if it does.
    pale: Option<Pale>,
}

/// How an airspace is drawn that the aircraft has nothing to do with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pale {
    /// The ground shows through it.
    Faded,
    /// It is gray.
    Gray,
}

impl Pale {
    /// `colour` as such an airspace has it.
    const fn of(self, colour: Rgba8) -> Rgba8 {
        match self {
            Self::Faded => Theme::with_alpha(colour, 130),
            Self::Gray => Rgba8::rgb(150, 154, 158),
        }
    }
}

impl Laid<'_> {
    /// About how many bytes its line takes, on the ground where it takes more.
    fn weight(&self) -> f32 {
        let on = |ground| self.weight_on(ground);
        on(Ground::Coloured).max(on(Ground::White))
    }

    fn weight_on(&self, ground: Ground) -> f32 {
        let pairs = self.points.iter().zip(self.points.iter().skip(1));
        let length: f32 = pairs.map(|(a, b)| (a.x - b.x).hypot(a.y - b.y)).sum();
        let corners = self.points.len() as f32 * 16.0;
        // No more of it is drawn than what crosses the map, whatever its size.
        let shown = length.min(6_000.0);
        match line_of(self.space.class, ground).edge {
            Edge::Solid => corners,
            Edge::Dashed(pattern) => corners + shown / pattern.step * 24.0,
            Edge::Swelling => corners * 2.0 + shown / SWELLING.step * 48.0,
            // Each block has its edge beneath it.
            Edge::Blocks => corners + shown / Across::BLOCKS.step * 36.0,
            Edge::Toothed => corners + shown / 7.0 * 48.0,
            Edge::Tees => corners + shown / TEES_PX * 48.0,
            Edge::Ticks => corners + shown / Across::TICKS.step * 18.0,
        }
    }

    fn draw(&self, c: &mut Canvas<'_>, window: Rect, ground: Ground) {
        let line = line_of(self.space.class, ground);
        let points = &self.points;
        if let Some(pale) = self.pale {
            let colour = pale.of(line.colour);
            match line.edge {
                Edge::Solid | Edge::Swelling => c.path(points, 1.2, colour),
                Edge::Dashed(pattern) => patterned(c, window, points, pattern, 1.2, colour),
                Edge::Blocks => across(c, window, points, Across::BLOCKS, colour),
                Edge::Toothed => toothed(c, window, points, 1.0, colour),
                Edge::Tees => tees(c, window, points, 1.0, colour),
                Edge::Ticks => across(c, window, points, Across::TICKS, colour),
            }
            return;
        }
        match line.edge {
            Edge::Solid => {
                if let Some(beneath) = line.beneath {
                    c.path(points, line.width + 2.4, beneath);
                }
                c.path(points, line.width, line.colour);
            }
            Edge::Dashed(pattern) => {
                if let Some(beneath) = line.beneath {
                    c.path(points, line.width + 2.0, beneath);
                }
                patterned(c, window, points, pattern, line.width, line.colour);
            }
            Edge::Swelling => {
                let thick = line.width * 2.4;
                if let Some(beneath) = line.beneath {
                    c.path(points, line.width + 2.0, beneath);
                    patterned(c, window, points, SWELLING, thick + 2.0, beneath);
                }
                c.path(points, line.width, line.colour);
                patterned(c, window, points, SWELLING, thick, line.colour);
            }
            Edge::Blocks => {
                if let Some(beneath) = line.beneath {
                    across(c, window, points, Across::BLOCKS.edged(1.0), beneath);
                }
                across(c, window, points, Across::BLOCKS, line.colour);
            }
            Edge::Toothed => {
                if let Some(beneath) = line.beneath {
                    toothed(c, window, points, line.width + 2.4, beneath);
                }
                toothed(c, window, points, line.width, line.colour);
            }
            Edge::Tees => tees(c, window, points, line.width, line.colour),
            Edge::Ticks => across(c, window, points, Across::TICKS, line.colour),
        }
    }

    /// Places a little inside its edge at which its altitudes can stand, all round it.
    fn label_places(&self) -> impl Iterator<Item = Point> + '_ {
        const PLACES: usize = 40;
        let count = self.points.len().max(1) as f32;
        let sum = |get: fn(&Point) -> f32| self.points.iter().map(get).sum::<f32>();
        let middle = pt(sum(|p| p.x) / count, sum(|p| p.y) / count);
        let every = self.points.len().div_ceil(PLACES).max(1);
        LABEL_IN_PX.into_iter().flat_map(move |inside| {
            self.points.iter().step_by(every).map(move |edge| {
                let (dx, dy) = (middle.x - edge.x, middle.y - edge.y);
                let part = (inside / dx.hypot(dy).max(1.0)).min(1.0);
                pt(edge.x + dx * part, edge.y + dy * part)
            })
        })
    }
}

/// Those of the airspaces `spaces` that may show on `map`, the `pale` ones first.
pub fn airspaces<'a>(
    map: &MapProjection,
    spaces: impl Iterator<Item = Airspace<'a>>,
    pale: impl Fn(&Airspace<'a>) -> Option<Pale>,
) -> Vec<Laid<'a>> {
    let mut laid = Vec::new();
    for space in spaces {
        let mut points = traced(map, space.outline);
        if points.len() < 3 || !may_show(&points, map.rect) {
            continue;
        }
        points.extend(points.first().copied());
        let pale = pale(&space);
        laid.push(Laid {
            space,
            points,
            pale,
        });
    }
    laid.sort_by_key(|laid| laid.pale.is_none());
    laid
}

/// Parts of `laid` that each fit in a scene.
pub fn in_scenes<'l, 'a>(laid: &'l [Laid<'a>]) -> Vec<&'l [Laid<'a>]> {
    let mut parts = Vec::new();
    let mut rest = laid;
    while !rest.is_empty() {
        let mut weight = 0.0;
        let fits = rest.iter().take_while(|space| {
            weight += space.weight();
            weight <= SCENE_WEIGHT
        });
        let count = fits.count().max(1);
        let (part, more) = rest.split_at(count.min(rest.len()));
        parts.push(part);
        rest = more;
    }
    parts
}

/// Draws the airspaces `laid` on `map`.
pub fn draw_airspaces(c: &mut Canvas<'_>, map: &MapProjection, laid: &[Laid<'_>], ground: Ground) {
    for space in laid {
        space.draw(c, map.rect, ground);
    }
}

/// Where the floors and ceilings of the airspaces `laid` stand, each where there is `room`;
/// those that concern the aircraft choose first.
pub fn altitude_places<'l, 'a>(
    laid: &'l [Laid<'a>],
    room: &mut Room,
) -> Vec<(Point, &'l Laid<'a>)> {
    let [wide, tall] = LABEL_PX;
    let labels = laid.iter().rev().filter_map(|space| {
        let mut places = space.label_places();
        let free = places.find(|at| room.take(Rect::centred(*at, wide, tall)))?;
        Some((free, space))
    });
    labels.collect()
}

/// Letters floors and ceilings at the places they were given.
pub fn airspace_altitudes(c: &mut Canvas<'_>, places: &[(Point, &Laid<'_>)], ground: Ground) {
    for (at, space) in places {
        limits(c, *at, space, ground);
    }
}

/// `colour`, nearer to white.
fn lighter(Rgba8 { r, g, b, .. }: Rgba8) -> Rgba8 {
    const SHARE: f32 = 0.45;
    let part = |part: u8| (f32::from(255 - part)).mul_add(SHARE, f32::from(part)) as u8;
    Rgba8::rgb(part(r), part(g), part(b))
}

/// `colour`, nearer to black.
fn darker(Rgba8 { r, g, b, .. }: Rgba8) -> Rgba8 {
    const SHARE: f32 = 0.45;
    let part = |part: u8| (f32::from(part) * SHARE) as u8;
    Rgba8::rgb(part(r), part(g), part(b))
}

/// A limit in hundreds of feet.
fn hundreds(ft: f64) -> String {
    if ft < 50.0 {
        "SFC".to_owned()
    } else {
        format!("{:.0}", ft / 100.0)
    }
}

/// The ceiling of a class D in brackets; for the others the ceiling over the floor.
fn limits(c: &mut Canvas<'_>, at: Point, laid: &Laid<'_>, ground: Ground) {
    let line = line_of(laid.space.class, ground);
    // The letters are small: farther from the ground than the line, they still read on it.
    let letters = match ground {
        Ground::Coloured => lighter(line.colour),
        Ground::White => darker(line.colour),
    };
    let (letters, edge) = match laid.pale {
        Some(Pale::Faded) => (
            Pale::Faded.of(letters),
            Theme::with_alpha(ground.edge(), 139),
        ),
        Some(Pale::Gray) => (Pale::Gray.of(letters), ground.edge()),
        None => (letters, ground.edge()),
    };
    let style = bold(PageCaps::SMALL, letters);
    let rim = (RIM_PX, edge);
    let ceiling = hundreds(laid.space.ceiling_ft);
    if laid.space.class == AirspaceClass::D {
        let half = [c.width(style, &ceiling) / 2.0 + 6.0, 12.0];
        brackets(c, at, half, (2.0 + 2.0 * RIM_PX, edge));
        brackets(c, at, half, (2.0, letters));
        c.rimmed_text(at, style, rim, &ceiling);
        return;
    }
    let floor = hundreds(laid.space.floor_ft);
    let half = c.width(style, &ceiling).max(c.width(style, &floor)) / 2.0 + 2.0;
    let line = [pt(at.x - half, at.y), pt(at.x + half, at.y)];
    c.path(&line, 2.0 + 2.0 * RIM_PX, edge);
    c.path(&line, 2.0, letters);
    c.rimmed_text(pt(at.x, at.y - 12.0), style, rim, &ceiling);
    c.rimmed_text(pt(at.x, at.y + 12.0), style, rim, &floor);
}

fn brackets(c: &mut Canvas<'_>, at: Point, [wide, tall]: [f32; 2], (width, colour): (f32, Rgba8)) {
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let place = |across: f32, down: f32| pt(at.x + x * across, at.y + y * down);
        let corner = [
            place(wide - 8.0, tall),
            place(wide, tall),
            place(wide, tall - 6.0),
        ];
        c.path(&corner, width, colour);
    }
}
