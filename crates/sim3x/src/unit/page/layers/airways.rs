//! The airways.

use sim_glass::{Canvas, MapProjection, PageCaps, Point, Rect, Rgba8, Theme, pt};

use avionics_base::earth::LatLon;
use avionics_base::navdata::AirwayLevel;

use super::super::super::style::narrow;
use super::super::super::symbols::Ground;
use super::{Room, may_show};

/// A leg of an airway, lent for one picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Airway<'a> {
    /// The airway, `V16`.
    pub(crate) route: &'a str,
    /// The part of the sky it is in.
    pub(crate) level: AirwayLevel,
    /// Where the leg begins and where it ends.
    pub(crate) ends: [LatLon; 2],
}

/// The airways, the low ones grey and the high ones green. With `named`, their names stand on
/// them where there is `room`.
pub(crate) fn airways<'a>(
    c: &mut Canvas<'_>,
    map: &MapProjection,
    airways: impl Iterator<Item = Airway<'a>>,
    (named, ground): (bool, Ground),
    room: &mut Room,
) {
    const GREY: Rgba8 = Rgba8::rgb(176, 182, 188);
    const DARK_GREY: Rgba8 = Rgba8::rgb(74, 80, 86);
    const GREEN: Rgba8 = Rgba8::rgb(62, 176, 74);
    const PLATE: Rgba8 = Rgba8::rgb(44, 122, 52);
    let mut names: Vec<([Point; 2], &str, Rgba8)> = Vec::new();
    for leg in airways {
        let [a, b] = leg.ends.map(|end| map.project(end.lat_deg, end.lon_deg));
        if !may_show(&[a, b], map.rect) {
            continue;
        }
        let colour = match (leg.level, ground) {
            (AirwayLevel::High, _) => GREEN,
            (AirwayLevel::Low, Ground::Coloured) => GREY,
            (AirwayLevel::Low, Ground::White) => DARK_GREY,
        };
        c.line(a, b, 1.6, colour);
        let long = (a.x - b.x).hypot(a.y - b.y) > 60.0;
        if named && long {
            let plate = match leg.level {
                AirwayLevel::High => PLATE,
                AirwayLevel::Low => Theme::BLACK,
            };
            names.push(([a, b], leg.route, plate));
        }
    }
    for ([a, b], route, ground) in names {
        let style = narrow(PageCaps::SMALL, Theme::WHITE);
        let wide = c.width(style, route) + 6.0;
        let along = |part: f32| pt(a.x + (b.x - a.x) * part, a.y + (b.y - a.y) * part);
        let places = [0.5, 0.4, 0.6, 0.3, 0.7].map(along);
        let mut plates = places.map(|at| Rect::centred(at, wide, 16.0)).into_iter();
        if let Some(plate) = plates.find(|plate| room.take(*plate)) {
            c.fill(plate, ground);
            c.text(plate.centre(), style, route);
        }
    }
}
