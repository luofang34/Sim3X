//! What lies around on the map of the navigator, of which the unit tells what it shows.

use sim3x_avionics::Suite;
use sim3x_avionics::navdata::{
    AirportMark, Airspace, AirspaceClass, AirwayLevel, Around, NavDb, NavPoint, NavaidKind,
    NavaidMark, PointKind, Site, Wanted,
};
use sim3x_flight_chart::{airspaces, airways, led_to, points_around, runway_ends};
use sim3x_navigator::{Airspace as Kind, MapShows, WaypointKind};
use sim3x_unit_faces::{MapSight, Nearby};
use web_time::Instant;

#[cfg(test)]
mod tests;

/// The rules of the unit, as the database is asked by them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rules(MapShows);

impl Wanted for Rules {
    fn airports(&self) -> bool {
        self.0.airports()
    }

    fn airport(&self, mark: &AirportMark) -> bool {
        if mark.site == Site::Heliport {
            return self.0.heliports();
        }
        let longest_ft = mark.point.longest_runway_ft.unwrap_or_default();
        self.0.airport(longest_ft, mark.point.towered)
    }

    fn runways(&self) -> bool {
        self.0.extensions()
    }

    fn navaids(&self) -> bool {
        let kinds = [WaypointKind::Vor, WaypointKind::Ndb];
        kinds.into_iter().any(|kind| self.0.waypoints(kind))
    }

    fn navaid(&self, mark: &NavaidMark) -> bool {
        self.0.waypoints(match mark.kind {
            NavaidKind::Ndb | NavaidKind::Locator => WaypointKind::Ndb,
            _ => WaypointKind::Vor,
        })
    }

    fn place(&self, kind: PointKind) -> bool {
        self.0.waypoints(match kind {
            PointKind::VisualPoint => WaypointKind::Visual,
            PointKind::User => WaypointKind::User,
            _ => WaypointKind::Intersection,
        })
    }

    fn airways(&self, level: AirwayLevel) -> bool {
        let [low, high] = self.0.airways();
        match level {
            AirwayLevel::Low => low,
            AirwayLevel::High => high,
        }
    }

    fn airspace(&self, space: &Airspace) -> bool {
        let is_wanted = kind(space.class).is_some_and(|kind| self.0.airspaces(kind));
        is_wanted && self.0.is_low_enough(space.floor_ft)
    }

    // The unit's lines for these two say that they are not available.
    fn obstacles(&self) -> bool {
        false
    }

    fn diagrams(&self) -> bool {
        false
    }
}

/// Which of the unit's settings an airspace goes by (table 8-10). It has none for class E.
const fn kind(class: AirspaceClass) -> Option<Kind> {
    Some(match class {
        AirspaceClass::E => return None,
        AirspaceClass::B => Kind::ClassB,
        AirspaceClass::C => Kind::ClassC,
        AirspaceClass::A | AirspaceClass::D => Kind::ClassD,
        AirspaceClass::Prohibited | AirspaceClass::Restricted => Kind::Restricted,
        AirspaceClass::Military => Kind::Military,
        AirspaceClass::Warning
        | AirspaceClass::Alert
        | AirspaceClass::RadarService
        | AirspaceClass::ModeCVeil
        | AirspaceClass::Identification
        | AirspaceClass::Radar
        | AirspaceClass::TrafficZone
        | AirspaceClass::MilitaryZone
        | AirspaceClass::EuroAirway
        | AirspaceClass::Other => Kind::Other,
    })
}

/// What the database knows around the map of a unit.
pub(super) struct Surroundings {
    around: Around<Rules>,
    /// Since when they are kept.
    began: Instant,
}

impl Default for Surroundings {
    fn default() -> Self {
        Self {
            around: Around::default(),
            began: Instant::now(),
        }
    }
}

impl Surroundings {
    /// Asks `db` again for what the map with this `sight` wants to know, if that no longer holds.
    pub(super) fn refresh(&mut self, sight: &MapSight, db: &dyn NavDb) {
        let within = (sight.centre, sight.reach_nm);
        let now_s = self.began.elapsed().as_secs_f64();
        self.around.refresh(within, Rules(sight.shows), db, now_s);
    }

    /// The true course of the longest runway of the airport `ident`, where its symbol has a stroke
    /// for it.
    pub(super) fn main_course(&self, ident: &str) -> Option<f64> {
        self.around.main_course(ident)
    }

    /// What lies around on a map that `shows` this, while the navigator of `suite` flies.
    pub(super) fn near<'a>(
        &'a self,
        suite: &'a Suite,
        shows: &MapShows,
        main_course: &'a dyn Fn(&str) -> Option<f64>,
    ) -> Nearby<'a> {
        let stored: &[NavPoint] = if shows.waypoints(WaypointKind::User) {
            &suite.fms.user_points
        } else {
            &[]
        };
        let flown = &suite.fms.navigator.flown;
        let led_to = led_to(flown, suite.nearest_airport.as_ref());
        Nearby {
            points: points_around(&self.around, stored),
            main_course,
            extended: runway_ends(&self.around, led_to).collect(),
            airspaces: airspaces(&self.around).collect(),
            airways: airways(&self.around).collect(),
        }
    }
}
