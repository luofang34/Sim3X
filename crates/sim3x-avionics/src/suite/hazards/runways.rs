//! The runways around the aircraft, and the one it is coming down to.

use alloc::vec::Vec;

use libm::{fabs, sqrt, tan};

use crate::earth::{AlongAcross, FEET_PER_NM, LatLon, wrap_180};
use crate::navdata::{NavDb, PointKind};
use crate::sensed::GpsFix;

use super::Surroundings;

/// How many of the nearest airports are asked for their runways. Within four miles before a
/// runway its own airport is always among them, though not always the first.
const AIRPORTS: usize = 4;
/// How far behind the beginning of a runway an aircraft that lands on it touches down, nautical
/// miles: a thousand feet.
const TOUCHES_NM: f64 = 0.165;
/// The steepest way down to a runway that is taken for an approach, degrees. Of the angles
/// published for the runways of the United States five in seven thousand are steeper.
const STEEP_DEG: f64 = 5.5;
/// How steeply an aircraft that comes down to a runway sinks at any moment, as a part of the
/// slope to it. On a slope of three degrees at a hundred knots a sink may be less by 175 feet a
/// minute and more by 265. Who sinks still less would pass over the runway, and who sinks still
/// more is taken to meet the ground before it.
const SINKS_PART: [f64; 2] = [2.0 / 3.0, 1.5];
/// How far the track may be off the direction of the runway, degrees: as far as the last leg
/// of an approach may be.
const OFFSET_DEG: f64 = 30.0;

/// The way down to a runway.
#[derive(Debug, Clone, Copy)]
pub(super) struct Descent {
    /// How far along the track the runway begins, nautical miles.
    pub(super) along_nm: f64,
    /// Feet for each mile.
    slope: f64,
    /// Height the runway begins at, feet.
    elevation_ft: f64,
}

impl Descent {
    /// How high the way down is `along_nm` ahead, feet.
    pub(super) fn height_ft(&self, along_nm: f64) -> f64 {
        self.elevation_ft + (self.along_nm - along_nm + TOUCHES_NM) * self.slope
    }
}

/// The beginning of a runway.
#[derive(Debug, Clone, Copy)]
struct End {
    place: AlongAcross,
    /// How far its direction is off the track, degrees.
    turned_deg: f64,
    elevation_ft: f64,
}

/// Where aircraft land around the aircraft, all by their place about its track.
#[derive(Debug, Default)]
pub(super) struct Runways {
    ends: Vec<End>,
    /// Airports whose runways are not known, and those the pilot stored.
    points: Vec<AlongAcross>,
}

impl Runways {
    /// Those of the airports nearest to the aircraft.
    pub(super) fn around(fix: &GpsFix, around: &Surroundings<'_>, db: &dyn NavDb) -> Self {
        let place = |at: LatLon| at.about(fix.at, fix.track_deg);
        let stored = around.user_points.iter().filter(|point| point.is_airport());
        let mut found = Self {
            ends: Vec::new(),
            points: stored.map(|point| place(point.at)).collect(),
        };
        for point in db.nearest(PointKind::Airport, fix.at, AIRPORTS) {
            let airport = db.airport(&point.ident);
            let runways = airport.into_iter().flat_map(|airport| airport.runways);
            let ends = runways.flat_map(|runway| runway.ends).map(|end| End {
                place: place(end.threshold),
                turned_deg: fabs(wrap_180(end.course_deg - fix.track_deg)),
                elevation_ft: end.elevation_ft,
            });
            let known = found.ends.len();
            found.ends.extend(ends);
            if found.ends.len() == known {
                found.points.push(place(point.at));
            }
        }
        found
    }

    /// How far `from` is from the nearest beginning of a runway, or from the nearest airport
    /// whose runways are not known, nautical miles.
    pub(super) fn distance_nm(&self, from: AlongAcross) -> Option<f64> {
        let places = self.ends.iter().map(|end| end.place);
        let places = places.chain(self.points.iter().copied());
        // Over the few miles this matters for the ground is flat.
        let squares = places.map(|place| {
            let along = place.along_nm - from.along_nm;
            let across = place.across_nm - from.across_nm;
            along * along + across * across
        });
        squares.min_by(f64::total_cmp).map(sqrt)
    }

    /// The way down to the runway the aircraft is about to land on. `half_width_nm` is that of
    /// the way looked along, so many miles ahead.
    ///
    /// An aircraft that climbs or flies level comes down to none, nor does one that would pass
    /// over the runway or would have to dive to it.
    pub(super) fn descent(
        &self,
        fix: &GpsFix,
        half_width_nm: impl Fn(f64) -> f64,
    ) -> Option<Descent> {
        let sinks = -fix.vertical_fpm * 60.0 / fix.ground_speed_kt;
        let steepest = tan(STEEP_DEG.to_radians()) * FEET_PER_NM;
        let [least, most] = SINKS_PART;
        let led_to = self.ends.iter().filter_map(|end| {
            let along_nm = end.place.along_nm;
            let in_the_way = along_nm > 0.0
                && fabs(end.place.across_nm) <= half_width_nm(along_nm)
                && end.turned_deg <= OFFSET_DEG;
            let slope = (fix.altitude_ft - end.elevation_ft) / (along_nm + TOUCHES_NM);
            let comes_down =
                slope > 0.0 && slope <= steepest && (slope * least..=slope * most).contains(&sinks);
            (in_the_way && comes_down).then_some(Descent {
                along_nm,
                slope,
                elevation_ft: end.elevation_ft,
            })
        });
        // Of runways one behind the other it is the one its path ends at.
        led_to.min_by(|a, b| fabs(a.slope - sinks).total_cmp(&fabs(b.slope - sinks)))
    }
}
