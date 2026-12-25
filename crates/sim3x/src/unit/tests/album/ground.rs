//! The ground ahead as the album's host draws it, from the heights the display has too: what
//! the display lays over the ground must lie on it.

use sim_glass::{ConformalView, MapContent, Theme};

use sim3x_avionics::earth::{FEET_PER_METRE, FEET_PER_NM, LatLon};
use sim3x_avionics::navdata::NavDb;

use super::super::crew::Crew;
use crate::unit::HostTerrain;

/// Pixels of the display that one of the picture covers, on each side.
const COARSE: f32 = 2.0;
/// Directions looked in, all the way round.
const WAYS: usize = 1_440;
/// Places looked at in each direction: the nearest, nautical miles, and how much farther each
/// is than the one before.
const PLACES: (i32, f64, f64) = (160, 0.02, 1.05);
/// Feet the round Earth falls away from a level line at one nautical mile.
const FALL_FT: f64 = 0.883;
/// Low and high ground.
const GREEN: [f64; 3] = [74.0, 104.0, 46.0];
const BROWN: [f64; 3] = [150.0, 112.0, 66.0];
/// Where the ground is as brown as it gets, feet.
const HIGH_FT: f64 = 3_000.0;

/// What lies in one direction: how high above the level the ground reaches as far as each
/// place, degrees, and its colour there.
type Way = Vec<(f64, [f64; 3])>;

/// A picture: its size and its rows, red, green, blue and alpha.
type Picture = ([u32; 2], Vec<u8>);

/// The ground the display of `crew` asks for, if its host has it.
pub(super) fn of(crew: &Crew) -> Option<Picture> {
    let maps = crew.frame().sheets.iter().flat_map(|sheet| &sheet.maps);
    let mut asked = maps.filter_map(|map| match &map.content {
        MapContent::Conformal(view) => Some((map.rect, view)),
        _ => None,
    });
    let (rect, view) = asked.next()?;
    let size = [rect.w, rect.h].map(|px| (px / COARSE) as u32);
    let whole = crew.unit.state.host.terrain == HostTerrain::Whole;
    whole.then(|| (size, rows(view, size, &crew.flier.world)))
}

fn rows(view: &ConformalView, [width, height]: [u32; 2], db: &dyn NavDb) -> Vec<u8> {
    let ways: Vec<Way> = (0..WAYS)
        .map(|index| way(view, index as f64 * 360.0 / WAYS as f64, db))
        .collect();
    let places = (0..height).flat_map(|y| (0..width).map(move |x| [x, y]));
    places
        .flat_map(|at| {
            let [right, up] = direction(view, at.map(|px| (f64::from(px) + 0.5) * COARSE as f64));
            let index = (right / 360.0 * WAYS as f64).round() as usize % WAYS;
            let way = &ways[index];
            let met = way.partition_point(|(reaches, _)| *reaches < up);
            let rgb = way.get(met).map_or_else(|| sky(up), |(_, colour)| *colour);
            let [r, g, b] = rgb.map(|part| part.round() as u8);
            [r, g, b, 255]
        })
        .collect()
}

/// Where the eye looks through the pixel `at` of the display: degrees clockwise from north and
/// above the level.
fn direction(view: &ConformalView, at: [f64; 2]) -> [f64; 2] {
    let focal = view.pixels_per_degree.to_degrees();
    let [x, y] = [0, 1].map(|axis| (at[axis] - view.boresight[axis]) / focal);
    let (sin, cos) = view.bank_deg.to_radians().sin_cos();
    let (side, above) = (x * cos - y * sin, -(x * sin + y * cos));
    let (dip, along) = view.pitch_deg.to_radians().sin_cos();
    let (forth, up) = (along - above * dip, dip + above * along);
    let right = side.atan2(forth).to_degrees();
    let up = up.atan2(side.hypot(forth)).to_degrees();
    [(view.heading_true_deg + right).rem_euclid(360.0), up]
}

fn way(view: &ConformalView, bearing: f64, db: &dyn NavDb) -> Way {
    let eye = LatLon::new(view.lat_deg, view.lon_deg);
    let eye_ft = view.height_msl_m * FEET_PER_METRE;
    let (count, nearest, farther) = PLACES;
    let ground = |place: i32| {
        let nm = nearest * farther.powi(place);
        let at = eye.moved(bearing, nm);
        (nm, db.terrain_ft(at).unwrap_or_default())
    };
    let mut highest = f64::MIN;
    (0..count)
        .map(|place| {
            let ((nm, ft), (beyond, beyond_ft)) = (ground(place), ground(place + 1));
            let up = (ft - eye_ft - FALL_FT * nm * nm).atan2(nm * FEET_PER_NM);
            highest = highest.max(up.to_degrees());
            // Ground that rises away from the eye is lit, and dims toward the sky afar.
            let rise = (beyond_ft - ft) / ((beyond - nm) * FEET_PER_NM);
            let light = (0.85 + 3.0 * rise).clamp(0.5, 1.2);
            let share = (ft / HIGH_FT).clamp(0.0, 1.0);
            let haze = (nm / 60.0).clamp(0.0, 0.5);
            let far = rgb(Theme::SKY_LOW);
            let colour = [0, 1, 2].map(|part| {
                let own = (GREEN[part] + (BROWN[part] - GREEN[part]) * share) * light;
                own + (far[part] - own) * haze
            });
            (highest, colour)
        })
        .collect()
}

fn sky(up: f64) -> [f64; 3] {
    rgb(Theme::mix(
        Theme::SKY_LOW,
        Theme::SKY_HIGH,
        (up / 36.0).clamp(0.0, 1.0) as f32,
    ))
}

fn rgb(colour: sim_glass::Rgba8) -> [f64; 3] {
    [colour.r, colour.g, colour.b].map(f64::from)
}
