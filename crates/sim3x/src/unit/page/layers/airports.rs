//! Airports drawn with their runways.

use sim_glass::{Canvas, MapProjection, PageCaps, Point, Rect, Rgba8, Theme, polar};

use sim3x_avionics::earth::FEET_PER_METRE;
use sim3x_avionics::navdata::{Airport, Runway, RunwayEnd, Surface};

use super::super::super::View;
use super::super::super::detail::Shows;
use super::super::super::style::{bold, narrow};
use super::super::super::symbols::Ground;
use super::super::chart_frame::{dashed, scale_nm};
use super::room::overlap;

/// Across the disc a runway's number stands on, pixels.
const NUMBER_PX: f32 = 20.0;
/// Length of an extended centre line, nautical miles.
const EXTENSION_NM: f64 = 12.5;
/// How far out along it a runway's number stands: so many scale bars, but no farther than
/// so many nautical miles.
const NUMBER_AT: [f64; 2] = [2.5, 10.0];

/// Between two places a number can stand at along its runway, pixels.
const NUMBER_STEP: f32 = 21.0;
/// Where along the extended centre line a number stands where another is in its way, as parts
/// of where it would stand alone.
const FARTHER: [f64; 6] = [1.0, 0.8, 1.2, 0.6, 0.4, 0.2];

/// The runways of the airports near, to scale, where the map is close enough.
pub(crate) fn diagrams(c: &mut Canvas<'_>, view: &View<'_>, map: &MapProjection) {
    let shows = Shows::on(view, map);
    if !shows.pavement() {
        return;
    }
    let airports = &view.cache.around.airports;
    for runway in airports.iter().flat_map(|airport| &airport.runways) {
        pavement(c, runway, map);
    }
    if shows.runway_numbers() {
        for (at, number) in numbers(airports, map) {
            lettered(c, at, number, shows.ground());
        }
    }
}

fn pavement(c: &mut Canvas<'_>, runway: &Runway, map: &MapProjection) {
    let feet_per_px = map.metres_per_pixel() * FEET_PER_METRE;
    let ends = runway.ends.each_ref();
    let [from, to] = ends.map(|end| map.project(end.threshold.lat_deg, end.threshold.lon_deg));
    let width = (runway.width_ft / feet_per_px).clamp(3.0, 40.0) as f32;
    let surface = if Surface::of(runway.surface) == Surface::Soft {
        Rgba8::rgb(106, 142, 84)
    } else {
        Rgba8::rgb(196, 200, 204)
    };
    c.line(from, to, width + 2.0, Theme::BLACK);
    c.line(from, to, width, surface);
}

/// Lets each number take the first of its places that those before it leave.
fn stood_apart<'a>(
    numbers: impl Iterator<Item = (Vec<Point>, &'a str)>,
    taken: &mut Vec<Rect>,
) -> Vec<(Point, &'a str)> {
    let free = numbers.filter_map(|(places, number)| {
        let wide = NUMBER_PX.max(number.len() as f32 * 8.0 + 4.0);
        let plate = |at: Point| Rect::centred(at, wide, NUMBER_PX);
        let is_free = |at: &Point| !taken.iter().any(|other| overlap(other, &plate(*at)));
        let at = places.into_iter().find(is_free)?;
        taken.push(plate(at));
        Some((at, number))
    });
    free.collect()
}

/// The numbers beyond the ends of the runways long enough on the screen to tell them apart.
fn numbers<'a>(airports: &'a [Airport], map: &MapProjection) -> Vec<(Point, &'a str)> {
    let runways = airports.iter().flat_map(|airport| &airport.runways);
    let ends = runways.flat_map(|runway| {
        let ends = runway.ends.each_ref();
        let places = ends.map(|end| map.project(end.threshold.lat_deg, end.threshold.lon_deg));
        let [from, to] = places;
        let apart = (from.x - to.x).hypot(from.y - to.y) >= 40.0;
        let ends = ends.into_iter().zip(places);
        ends.filter(move |_| apart)
    });
    let numbers = ends.map(|(end, place)| {
        let angle = map.screen_angle(end.course_deg + 180.0);
        let out = |step: u8| polar(place, 13.0 + f32::from(step) * NUMBER_STEP, angle);
        ((0..5).map(out).collect(), end.ident.as_str())
    });
    stood_apart(numbers, &mut Vec::new())
}

fn lettered(c: &mut Canvas<'_>, at: Point, number: &str, ground: Ground) {
    c.disc(at, NUMBER_PX / 2.0, ground.shade());
    c.text(at, narrow(PageCaps::SMALL, ground.ink()), number);
}

/// The airport the flight leads to, or the nearest.
fn led_to<'a>(view: &View<'a>) -> Option<&'a str> {
    let planned = view.suite.fms.plan.points();
    let direct = view.suite.fms.leg.iter().filter_map(|leg| leg.to.point());
    let mut airports = planned.chain(direct).filter(|point| point.is_airport());
    let nearest = view.suite.nearest_airport.as_ref();
    let point = airports.next_back().or(nearest)?;
    Some(&point.ident)
}

/// The ends of the runways of the airport the flight leads to, where their centre lines are
/// extended.
fn extended<'a>(view: &View<'a>, map: &MapProjection) -> impl Iterator<Item = &'a RunwayEnd> {
    let airports = &view.cache.around.airports;
    let shown = Shows::on(view, map).runway_extensions();
    let ident = led_to(view).filter(|_| shown);
    let airport = ident.and_then(|ident| airports.iter().find(|a| a.point.ident == ident));
    let runways = airport.into_iter().flat_map(|airport| &airport.runways);
    runways.flat_map(|runway| &runway.ends)
}

/// The place `nm` before the threshold of `end`.
fn before(end: &RunwayEnd, nm: f64, map: &MapProjection) -> Point {
    let at = end.threshold.moved(end.course_deg + 180.0, nm);
    map.project(at.lat_deg, at.lon_deg)
}

/// The numbers along the extended centre lines.
fn numbers_far<'a>(view: &View<'a>, map: &MapProjection) -> Vec<(Point, &'a str)> {
    let [bars, most_nm] = NUMBER_AT;
    let nm = (scale_nm(map) * bars).min(most_nm);
    let shown = Shows::on(view, map).runway_numbers();
    let ends = extended(view, map).filter(|_| shown);
    let numbers = ends.map(|end| {
        let places = FARTHER.map(|part| before(end, nm * part, map));
        (places.to_vec(), end.ident.as_str())
    });
    stood_apart(numbers, &mut Vec::new())
}

/// The places of all runway numbers on a map.
pub(crate) fn number_places(view: &View<'_>, map: &MapProjection) -> Vec<Rect> {
    let shows = Shows::on(view, map);
    let near = shows.pavement() && shows.runway_numbers();
    let airports = view.cache.around.airports.as_slice();
    let near = numbers(if near { airports } else { &[] }, map);
    let all = near.into_iter().chain(numbers_far(view, map));
    let places = all.map(|(at, _)| Rect::centred(at, NUMBER_PX, NUMBER_PX));
    places.collect()
}

/// The extended centre lines of the runways of the airport the flight leads to, each with
/// its number.
pub(crate) fn extensions(c: &mut Canvas<'_>, view: &View<'_>, map: &MapProjection) {
    const GREEN: Rgba8 = Rgba8::rgb(108, 204, 92);
    const DARK_GREEN: Rgba8 = Rgba8::rgb(28, 58, 28);
    for end in extended(view, map) {
        let line = [0.0, EXTENSION_NM].map(|nm| before(end, nm, map));
        c.path(&line, 4.6, DARK_GREEN);
        dashed(c, &line, 2.4, GREEN);
    }
    for (at, number) in numbers_far(view, map) {
        let style = bold(PageCaps::UNIT, Theme::BLACK);
        let plate = Rect::centred(at, c.width(style, number) + 5.0, 14.0);
        c.fill(plate, Theme::WHITE);
        c.frame(plate, 1.0, Theme::BLACK);
        c.text(plate.centre(), style, number);
    }
}
