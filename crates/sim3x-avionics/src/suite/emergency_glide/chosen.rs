//! Another airport, chosen by the crew while a glide is flown.

use crate::navdata::{NavDb, NavPoint, PointKind};
use crate::suite::Suite;
use crate::suite::glide::{Glide, Known, Performance, Start};
use crate::sun::is_down;

use super::Destination;

impl Suite {
    /// Leads the glide that is being flown to `point` from now on, if that is an airport within
    /// its reach, and says whether it was. The external navigator lets its crew choose no course
    /// there: any but the straight way costs height.
    pub(in crate::suite) fn glides_on_to(&mut self, point: &NavPoint, db: &dyn NavDb) -> bool {
        let active = self.emergency_glide.active.as_ref();
        let glides = active.filter(|glide| glide.failure.is_none());
        let is_airport = point.kind == PointKind::Airport;
        let Some((glide, fix)) = glides.zip(self.sensed.gps).filter(|_| is_airport) else {
            return false;
        };
        let start = Start {
            at: fix.at,
            altitude_ft: fix.altitude_ft,
            track_deg: fix.track_deg,
            wind: self.flight.wind,
        };
        let weather = self.sensed.weather.as_ref();
        let known = Known {
            glides: Performance::of(&self.aircraft),
            limits: self.aircraft.glide_limits,
            dark: self.sensed.utc_s.is_some_and(|utc| is_down(start.at, utc)),
            db,
            reports: weather.map_or(&[], |weather| &weather.metars),
        };
        let Some(runway) = Glide::runway_at(point, start, known, glide.ratio()) else {
            return false;
        };
        let airport = point.clone();
        self.glide_to(Some(Destination { airport, runway }), db);
        true
    }
}
