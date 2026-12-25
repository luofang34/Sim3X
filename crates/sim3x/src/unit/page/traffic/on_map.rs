//! The traffic on the maps, and what the receiver gives of it.

use sim_glass::{Canvas, GlassError, Keep, MapProjection, Point, Rect, Rgba8, Theme, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::earth::METRES_PER_NM;
use sim3x_avionics::sensed::TrafficService;
use sim3x_avionics::suite::hazards::{Threat, TrafficTrack};

use super::super::super::View;
use super::super::super::painter::Painter;
use super::super::super::state::look_ahead_s;
use super::super::{features, scale_nm};
use super::symbol::{self, IN_SCENE, Mark, Vector};

/// The symbols, their labels and their names can be told apart up to these ranges,
/// nautical miles.
const READABLE_NM: [f64; 3] = [12.0, 5.0, 3.0];
/// Traffic on the ground matters to an aircraft lower than this above it, feet.
const NEAR_GROUND_FT: f64 = 1_500.0;

/// What half of the width of a map spans, nautical miles.
fn half_width_nm(map: &MapProjection) -> f64 {
    map.metres_per_pixel() * f64::from(map.rect.w) / 2.0 / METRES_PER_NM
}

/// The aircraft may meet what stands on the ground.
fn near_ground(suite: &Suite) -> bool {
    let above = suite.flight.above_ground_ft;
    suite.sensed.on_ground || above.is_some_and(|ft| ft < NEAR_GROUND_FT)
}

/// Traffic is drawn on a map of this range.
pub(crate) fn is_drawn(suite: &Suite, range_nm: f64) -> bool {
    let [symbols, ..] = READABLE_NM;
    let setup = &suite.settings.map;
    setup.layers.traffic && setup.traffic.symbols.at(range_nm, symbols)
}

/// The traffic, as the map is set up to show it.
pub(crate) fn draw(
    p: &mut Painter<'_>,
    view: &View<'_>,
    map: &MapProjection,
) -> Result<(), GlassError> {
    let suite = view.suite;
    let range_nm = scale_nm(map);
    let Some(fix) = suite.sensed.gps.filter(|_| is_drawn(suite, range_nm)) else {
        return Ok(());
    };
    let setup = suite.settings.map.traffic;
    let [_, labels, idents] = READABLE_NM;
    let ends = |track: &TrafficTrack| {
        let [north, east] = track.place_in_nm(look_ahead_s(half_width_nm(map)))?;
        let course = east.atan2(north).to_degrees();
        let end = fix.at.moved(course, north.hypot(east));
        Some(Vector::Relative(map.project(end.lat_deg, end.lon_deg)))
    };
    let shown = map.rect.inset(6.0);
    let touched = features::traffic_at(view, map).map(|track| track.traffic.ident.as_str());
    let seen = suite.hazards.traffic.iter().filter_map(|track| {
        let place = map.project(track.traffic.at.lat_deg, track.traffic.at.lon_deg);
        let hidden = track.threat == Threat::Ground && !near_ground(suite);
        (!hidden && shown.contains(place)).then_some((place, track))
    });
    let mut seen: Vec<_> = seen.collect();
    let mut draw = |c: &mut Canvas<'_>, (place, track): &(Point, &TrafficTrack)| {
        // Of the one that is looked at the box beside it tells.
        let chosen = touched == Some(track.traffic.ident.as_str());
        let label = !chosen && setup.labels.at(range_nm, labels);
        let vector = if setup.relative_vectors {
            ends(track)
        } else {
            (label || chosen).then_some(Vector::Absolute)
        };
        let mark = Mark {
            track,
            back: false,
            turned_rad: track.traffic.track_deg.map(|deg| map.screen_angle(deg)),
            vector,
            label,
            ident: !chosen && setup.idents.at(range_nm, idents),
            chosen,
            off_scale: None,
            small: true,
        };
        symbol::draw(c, *place, &mark);
    };
    // The most threatening come last, over the others.
    seen.reverse();
    let others = seen.partition_point(|(_, track)| track.threat != Threat::Alert);
    let (others, alerts) = seen.split_at(others);
    p.keeping(Keep::Long, |p| {
        p.in_parts(map.rect, (others, IN_SCENE), &mut draw)
    })?;
    p.in_parts(map.rect, (alerts, IN_SCENE), &mut draw)
}

/// What is received of the traffic, beside the zoom buttons of a map that shows it.
pub(crate) fn status(c: &mut Canvas<'_>, suite: &Suite, map: &MapProjection) {
    if is_drawn(suite, scale_nm(map)) {
        let corner = pt(map.rect.right() - 90.0, map.rect.y + 8.0);
        let beneath = pt(corner.x, corner.y + SIGN_PX + 1.0);
        service(c, [corner, beneath], suite);
    }
}

/// How long the sides of the signs of what is received are, pixels.
pub(super) const SIGN_PX: f32 = 24.0;
/// The dish of a ground station that is not heard.
const UNHEARD: Rgba8 = Rgba8::rgb(144, 149, 153);

/// Two signs at `corners`: aircraft that send their own position are heard, and a ground
/// station is.
pub(super) fn service(c: &mut Canvas<'_>, corners: [Point; 2], suite: &Suite) {
    let given = suite.sensed.traffic_service();
    let full = given == TrafficService::Full;
    let grounds = if full {
        Rgba8::rgb(58, 132, 58)
    } else {
        Rgba8::rgb(38, 41, 46)
    };
    let heard = [given != TrafficService::None, full];
    for (station, (corner, heard)) in [false, true]
        .into_iter()
        .zip(corners.into_iter().zip(heard))
    {
        let plate = Rect::new(corner.x, corner.y, SIGN_PX, SIGN_PX);
        c.fill(plate, grounds);
        c.frame(plate, 1.0, Theme::BLACK);
        let at = plate.centre();
        if station {
            dish(c, at, if heard { Theme::WHITE } else { UNHEARD });
        } else {
            c.disc(pt(at.x - 3.0, at.y), 6.5, Theme::YELLOW);
            c.path(
                &[
                    pt(at.x + 5.0, at.y - 2.0),
                    pt(at.x + 8.0, at.y - 6.0),
                    pt(at.x + 11.0, at.y - 2.0),
                ],
                1.6,
                Theme::YELLOW,
            );
            c.line(
                pt(at.x + 8.0, at.y - 5.0),
                pt(at.x + 8.0, at.y + 6.0),
                1.6,
                Theme::YELLOW,
            );
        }
        if !heard {
            for side in [-1.0_f32, 1.0] {
                let from = pt(at.x - side * 8.0, at.y - 8.0);
                let to = pt(at.x + side * 8.0, at.y + 8.0);
                c.line(from, to, 5.0, Theme::BLACK);
                c.line(from, to, 3.0, Theme::WHITE);
            }
        }
    }
}

/// The dish of a ground station.
fn dish(c: &mut Canvas<'_>, at: Point, ink: Rgba8) {
    let bowl: Vec<Point> = (0..=10_u8)
        .map(|step| {
            let angle = 2.3 + f32::from(step) / 10.0 * std::f32::consts::PI;
            sim_glass::polar(pt(at.x - 1.0, at.y - 1.0), 7.5, angle)
        })
        .collect();
    c.polygon(&bowl, ink);
    c.line(
        pt(at.x - 1.0, at.y - 1.0),
        pt(at.x + 6.0, at.y - 6.0),
        1.6,
        ink,
    );
    c.disc(pt(at.x + 6.0, at.y - 6.0), 1.8, ink);
    c.line(
        pt(at.x - 2.0, at.y + 3.0),
        pt(at.x + 3.0, at.y + 9.0),
        2.0,
        ink,
    );
}

/// Inset maps have their range controls on the opposite side.
pub(crate) fn status_in_corner(c: &mut Canvas<'_>, suite: &Suite, map: &MapProjection) {
    if is_drawn(suite, scale_nm(map)) {
        let at = pt(map.rect.right() - 27.0, map.rect.y + 3.5);
        service(c, [at, pt(at.x, at.y + SIGN_PX + 1.0)], suite);
    }
}
