//! What lies on the ground of the map: the plan, the aircraft and what shows where it goes (table
//! 8-1; fig. 8-17, 8-19 and 8-27).

use avionics_base::earth::LatLon;
use sim_glass::{Canvas, GlassError, MapProjection, PageCaps, Point, Theme, polar, pt};
use sim3x_chart::lines::{Pattern, patterned};
use sim3x_chart::points::plan;
use sim3x_chart::rings::arc;
use sim3x_chart::symbols::{self, Ground};
use sim3x_chart::{Room, lost};
use sim3x_navigator::{MapLooks, MapPageView, MapRange};

use super::super::measured::rimmed;
use super::marks::{self, Layer};
use super::{ACTIVE, LENGTH, MAP, OnMap, edit, pan, projection};
use crate::faces::bold;

/// How large the aircraft is.
const AIRCRAFT: f32 = 21.0;
/// The disc that stands for it while nobody knows where its nose points, and that disc with its
/// edge. Assumed.
const DISC: [f32; 2] = [4.0, 5.5];
/// How wide a line round the aircraft is, and with its dark edges.
const LINE: f32 = 2.0;
const EDGED: f32 = 4.0;
/// The radius of the ring round the aircraft.
const RING: f32 = LENGTH * MapRange::SCALES_IN_RING as f32;
/// The marks inside the ring: those with a letter are longer. The letters stand at this part of
/// its radius.
const TICKS: [f32; 2] = [9.0, 6.0];
const LETTERS: f32 = 0.83;
/// Where the ring says how far away it is: to the upper left, clockwise from the top.
const FAR_DEG: f32 = -45.0;
/// The dashes of the line on the track, and the arrow at its end.
const DASHES: Pattern = Pattern {
    mark: 6.0,
    step: 11.0,
};
const TIP: f32 = 6.0;
/// How far the arc reaches to each side, degrees.
const ARC_DEG: i16 = 45;

/// Draws what lies on the map of `page`, if it knows where to look: each part of it on a `layer`
/// over those before it.
pub(super) fn draw(
    layer: Layer<'_>,
    page: &MapPageView,
    on_map: &OnMap<'_>,
) -> Result<(), GlassError> {
    let Some(looks) = &page.looks else {
        return Ok(());
    };
    let map = &projection(looks, page.range);
    if on_map.is_lost {
        // The display says so in the same way.
        layer(&mut |canvas| lost::map(canvas, MAP))?;
    }
    marks::draw(layer, (page, looks), map, on_map)?;
    layer(&mut |canvas| {
        canvas.clipped(MAP, |canvas| {
            around(canvas, (page, looks), map, on_map);
            flown(canvas, map, on_map);
            aircraft(canvas, map, looks, page.is_dead_reckoning);
            if let Some(moved) = &page.pan {
                pan::pointer(canvas, moved, map, on_map);
            }
            if let Some(changed) = &page.edit {
                edit::pulled(canvas, changed, map, on_map);
            }
        });
    })
}

/// What shows round the aircraft where it can be.
fn around(
    canvas: &mut Canvas<'_>,
    (page, looks): (&MapPageView, &MapLooks),
    map: &MapProjection,
    on_map: &OnMap<'_>,
) {
    if has_ring(page) {
        ring(canvas, map, looks.variation_deg);
        let style = bold(PageCaps::SMALL, Theme::WHITE);
        for (at, words) in on_ring(page, looks, map) {
            rimmed(canvas, at, style, words);
        }
    }
    vector(canvas, map, looks);
    let has_arc = page.shows.setup().own.altitude_arc;
    if let Some(there) = on_map.levels_off.filter(|_| has_arc) {
        arc(canvas, map, there, ARC_DEG);
    }
}

/// Whether the map of the `page` has the ring round the aircraft. No figure of one that is moved has
/// it (fig. 8-38 to 8-46).
fn has_ring(page: &MapPageView) -> bool {
    page.shows.setup().own.ring && page.pan.is_none() && page.edit.is_none()
}

fn at(looks: &MapLooks) -> LatLon {
    let (latitude, longitude) = looks.at;
    LatLon::new(latitude.get(), longitude.get())
}

/// Where the aircraft is on the `map`.
fn place(map: &MapProjection, looks: &MapLooks) -> Point {
    let at = at(looks);
    map.project(at.lat_deg, at.lon_deg)
}

/// The plan.
fn flown(canvas: &mut Canvas<'_>, map: &MapProjection, on_map: &OnMap<'_>) {
    let points = on_map.points.iter().copied();
    let room = Room::default();
    plan(
        canvas,
        map,
        (&on_map.legs, ACTIVE),
        points,
        &room,
        |canvas, place, point| {
            let known = (on_map.known)(point);
            symbols::known(canvas, place, point, &known, Ground::Coloured);
        },
    );
}

/// The ring round the aircraft with the marks of a compass. Where nobody knows the way to the
/// magnetic north it has none; that is assumed.
fn ring(canvas: &mut Canvas<'_>, map: &MapProjection, variation_deg: Option<f64>) {
    let centre = map.rect.centre();
    canvas.ring(centre, RING, EDGED, Theme::BLACK);
    canvas.ring(centre, RING, LINE, Theme::WHITE);
    let Some(north) = variation_deg else {
        return;
    };
    for step in 0..12_u8 {
        let angle = map.screen_angle(north + f64::from(step) * 30.0);
        let [long, short] = TICKS;
        let inward = if step % 3 == 0 { long } else { short };
        let ends = [RING, RING - inward].map(|far| polar(centre, far, angle));
        symbols::line(canvas, ends, LINE, Theme::WHITE);
    }
}

/// What is lettered on the ring, if the `page` has one, and where: how far away it is, and the
/// letters of the compass.
pub(super) fn on_ring(
    page: &MapPageView,
    looks: &MapLooks,
    map: &MapProjection,
) -> Vec<(Point, &'static str)> {
    if !has_ring(page) {
        return Vec::new();
    }
    let centre = map.rect.centre();
    let far = polar(centre, RING, FAR_DEG.to_radians());
    let letters = [("N", 0.0), ("E", 90.0), ("S", 180.0), ("W", 270.0)];
    let letters = looks.variation_deg.map(|north| {
        letters.map(|(letter, course_deg)| {
            let angle = map.screen_angle(north + course_deg);
            (polar(centre, RING * LETTERS, angle), letter)
        })
    });
    let letters = letters.into_iter().flatten();
    letters.chain([(far, page.range.of_ring())]).collect()
}

/// Where the aircraft will be after the time that the crew has set, if it goes on as it does.
fn vector(canvas: &mut Canvas<'_>, map: &MapProjection, looks: &MapLooks) {
    let Some((track, nm)) = looks.ahead else {
        return;
    };
    let to = at(looks).moved(track.get(), nm);
    let from = place(map, looks);
    let line = [from, map.project(to.lat_deg, to.lon_deg)];
    let [_, end] = line;
    canvas.path(&line, EDGED, Theme::BLACK);
    patterned(canvas, map.rect, &line, DASHES, LINE, Theme::CYAN);
    let tip = [pt(-TIP, TIP), pt(0.0, 0.0), pt(TIP, TIP)];
    canvas.placed(end, map.screen_angle(track.get()), |canvas| {
        canvas.path(&tip, EDGED, Theme::BLACK);
        canvas.path(&tip, LINE, Theme::CYAN);
    });
}

/// The aircraft, the nose of which is where it is. In dead reckoning mode `"DR"` is overlaid on
/// the ownship icon (sec. 1.10).
fn aircraft(
    canvas: &mut Canvas<'_>,
    map: &MapProjection,
    looks: &MapLooks,
    is_dead_reckoning: bool,
) {
    let at = place(map, looks);
    let label_at = if let Some(nose) = looks.nose {
        let angle = map.screen_angle(nose.get());
        let middle = polar(at, -symbols::NOSE * AIRCRAFT, angle);
        symbols::ownship(canvas, middle, angle, AIRCRAFT);
        middle
    } else {
        let [white, black] = DISC;
        canvas.disc(at, black, Theme::BLACK);
        canvas.disc(at, white, Theme::WHITE);
        at
    };
    if is_dead_reckoning {
        let style = bold(PageCaps::SMALL, Theme::YELLOW);
        rimmed(canvas, label_at, style, "DR");
    }
}
