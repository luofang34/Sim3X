//! What the databases know around the map of the navigator (190-01004-03 Rev. P, sec. 8), and what
//! of it lies at its pointer. Which things those are the unit says.

use alloc::vec::Vec;

use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::navdata::{
    AirportMark, Airspace, AirspaceClass, AirwayLeg, AirwayLevel, Around, NavDb, NavPoint,
    NavaidKind, NavaidMark, PointKind, Site, SurfaceKind, SurfacePart, Wanted,
};
use sim3x_avionics::suite::Suite;
use sim3x_avionics::suite::fms::{FlightPlan, Fms, off_leg_nm};
use sim3x_lines::{Direction, Miles};
use sim3x_navigator::{
    Airspace as Kind, AirspaceSector, MapShows, MapThing, Navigator, Pointed, Pointing, Waypoint,
    WaypointKind,
};

use super::airspaces::sector;
use super::kinds::cut;
use super::own::place_on_earth;
use super::places::waypoint;
use super::{Here, Stations};

/// The rules of the unit, as the database is asked by them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapRules(MapShows);

impl From<MapShows> for MapRules {
    fn from(shows: MapShows) -> Self {
        Self(shows)
    }
}

impl Wanted for MapRules {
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
        self.0.extensions() || self.0.grounds()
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

    // The unit's lines for them say that they are not available.
    fn obstacles(&self) -> bool {
        false
    }

    fn diagrams(&self) -> bool {
        self.0.grounds()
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

/// What is known around the map, and of the place at its pointer.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct OnMap {
    around: Around<MapRules>,
    /// What lay at the pointer when it was last looked at.
    at_pointer: Option<AtPointer>,
}

#[derive(Debug, Clone, PartialEq)]
struct AtPointer {
    asked: Pointing,
    /// When the database was asked for all of it.
    since_s: f64,
    count: usize,
    thing: Option<MapThing>,
    /// It, if it is an area.
    area: Option<Area>,
}

/// An area on the map to which its pointer points.
#[derive(Debug, Clone, PartialEq)]
pub enum Area {
    /// An airspace.
    Airspace(Airspace),
    /// A place on the ground of an airport where pilots go wrong.
    HotSpot(SurfacePart),
}

impl Stations {
    /// What the databases know around the map of the navigator, as they last told it: whoever draws
    /// the map lays it there. It stays while no map is shown.
    #[must_use]
    pub const fn around_map(&self) -> &Around<MapRules> {
        &self.on_map.around
    }

    /// The area to which the pointer on that map points.
    #[must_use]
    pub fn area_at_pointer(&self) -> Option<&Area> {
        self.on_map.at_pointer.as_ref()?.area.as_ref()
    }

    /// Asks `db` again for what lies around the map of `unit`, if it shows one of which that is no
    /// longer known, and answers what the unit [wants to know](Navigator::asks_pointed) of the
    /// place at its pointer.
    pub(super) fn pointed(
        &mut self,
        unit: &Navigator,
        suite: &Suite,
        db: &dyn NavDb,
    ) -> Option<Pointed> {
        let map = &mut self.on_map;
        if let Some(sight) = unit.map_sight() {
            let within = (place_on_earth(&sight.centre), sight.reach_nm);
            let now_s = suite.sensed.uptime_s;
            map.around.refresh(within, sight.shows.into(), db, now_s);
        }
        let Some(asked) = unit.asks_pointed() else {
            map.at_pointer = None;
            return None;
        };
        let since_s = map.around.since_s();
        let still_holds = |last: &AtPointer| last.asked == asked && last.since_s == since_s;
        if !map.at_pointer.as_ref().is_some_and(still_holds) {
            map.at_pointer = Some(look(&map.around, asked, &suite.fms));
        }
        let found = map.at_pointer.as_ref()?;
        let at = place_on_earth(&asked.at);
        let here = Here::of(unit).map(|here| here.at);
        Some(Pointed {
            asked,
            count: found.count,
            thing: found.thing,
            distance: here.and_then(|here| Miles::new(here.distance_nm(at)).ok()),
            bearing: here.and_then(|here| Direction::new(wrap_360(here.course_deg(at))).ok()),
        })
    }

    /// The waypoints on that map at the place that is `asked` for, with those of a `plan` that is
    /// drawn there and those that the crew has `stored`.
    pub(crate) fn points_there(
        &self,
        asked: Pointing,
        plan: &FlightPlan,
        stored: &[NavPoint],
    ) -> Vec<NavPoint> {
        let found = near(&self.on_map.around, asked, plan.points(), stored);
        found.into_iter().map(|(_, point)| point.clone()).collect()
    }

    /// The leg of an airway on that map that leads through there, the nearest one.
    pub(crate) fn airway_there(&self, asked: Pointing) -> Option<&AirwayLeg> {
        let at = place_on_earth(&asked.at);
        let legs = self.on_map.around.airways.iter();
        let legs = legs.map(|leg| (leg, off_leg_nm(at, leg.ends.each_ref().map(|end| end.at))));
        legs.filter(|(_, nm)| *nm <= asked.within_nm)
            .min_by(|(_, one), (_, other)| one.total_cmp(other))
            .map(|(leg, _)| leg)
    }

    /// The airspace on that map that the unit knows as `asked`. The crew can have moved the map far
    /// from the aircraft, and only around that are airspaces watched.
    pub(super) fn airspace_on_map(&self, asked: AirspaceSector) -> Option<&Airspace> {
        let mut spaces = self.on_map.around.airspaces.iter();
        spaces.find(|space| sector(space) == Some(asked))
    }
}

/// What of that `around` a map lies at the place that is `asked` for: what a pilot on the ground
/// must heed first, then the waypoints, the nearest first, and the airspaces over it.
fn look(around: &Around<MapRules>, asked: Pointing, fms: &Fms) -> AtPointer {
    let at = place_on_earth(&asked.at);
    let waypoints = waypoints(around, asked, fms);
    let spaces = around.airspaces.iter().filter(|space| space.is_over(at));
    let spaces: Vec<(AirspaceSector, &Airspace)> = spaces
        .filter_map(|space| Some((sector(space)?, space)))
        .collect();
    let hot = around.surface.iter();
    let hot: Vec<&SurfacePart> = hot
        .filter(|part| part.kind == SurfaceKind::HotSpot && part.is_under(at))
        .collect();
    let count = [hot.len(), waypoints.len(), spaces.len()];
    let hot = hot.into_iter().map(|part| {
        let area = Area::HotSpot(part.clone());
        (MapThing::HotSpot(cut(&part.name)), Some(area))
    });
    let points = waypoints.into_iter();
    let points = points.map(|waypoint| (MapThing::Waypoint(waypoint), None));
    let over = spaces.into_iter().map(|(sector, space)| {
        let area = Area::Airspace(space.clone());
        (MapThing::Airspace(sector), Some(area))
    });
    let found = hot.chain(points).chain(over).nth(asked.nth);
    let (thing, area) = found.unzip();
    AtPointer {
        asked,
        since_s: around.since_s(),
        count: count.into_iter().sum(),
        thing,
        area: area.flatten(),
    }
}

/// Those of the plan, of the databases and of the crew, each once.
fn waypoints(around: &Around<MapRules>, asked: Pointing, fms: &Fms) -> Vec<Waypoint> {
    let planned = fms.navigator.flown.plan.points();
    let found = near(around, asked, planned, &fms.user_points);
    found.into_iter().map(|(waypoint, _)| waypoint).collect()
}

/// The waypoints within reach of the place that is `asked` for, the nearest first: those that are
/// `planned`, those of the databases and the `stored` ones of the crew, each once.
fn near<'a>(
    around: &'a Around<MapRules>,
    asked: Pointing,
    planned: impl Iterator<Item = &'a NavPoint>,
    stored: &'a [NavPoint],
) -> Vec<(Waypoint, &'a NavPoint)> {
    let at = place_on_earth(&asked.at);
    let shows_stored = asked.shows.waypoints(WaypointKind::User);
    let stored = stored.iter().filter(|_| shows_stored);
    let all = planned.chain(around.points_shown()).chain(stored);
    let mut near: Vec<(Waypoint, &NavPoint, f64)> = all
        .map(|point| (point, at.distance_nm(point.at)))
        .filter(|(_, nm)| *nm <= asked.within_nm)
        .filter_map(|(point, nm)| Some((waypoint(point)?, point, nm)))
        .collect();
    near.sort_by(|(.., one), (.., other)| one.total_cmp(other));
    let mut found: Vec<(Waypoint, &NavPoint)> = Vec::new();
    for (waypoint, point, _) in near {
        let is_it = |(other, _): &(Waypoint, _)| {
            (other.ident, other.kind) == (waypoint.ident, waypoint.kind)
        };
        if !found.iter().any(is_it) {
            found.push((waypoint, point));
        }
    }
    found
}
