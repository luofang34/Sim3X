//! Which things the map shows at its range (table 8-7 to 8-10 and 8-18).

use crate::plan::WaypointKind;
use crate::settings::Airspace;

use super::{MapAmount, MapRange, MapSetup, TrafficMode, WeatherSetup};

/// Runways as long as this make an airport a large one, feet (table 8-8).
const LARGE_FT: f64 = 8_100.0;
/// And as this one of middle size.
const MEDIUM_FT: f64 = 5_000.0;
/// The part of the range for airports at which those of middle size are shown, and the small ones.
const MEDIUM: f64 = 0.5;
const SMALL: f64 = 0.25;
/// A road, a city and a lake are shown up to these ranges, nautical miles, while the crew has them
/// at 'Normal'. Assumed: no document at hand tells them.
const ROADS_NM: f64 = 5.0;
const CITIES_NM: f64 = 50.0;
const WATER_NM: f64 = 50.0;
/// The buffer above and below an airspace beyond which it is far away: at sea level, and from this
/// altitude on (sec. 8.1.2.4).
const BUFFER_FT: [f64; 2] = [1_000.0, 2_000.0];
const FULL_BUFFER_FT: f64 = 10_000.0;

/// How much is left out at most where a thing is still shown (table 8-18).
const ONLY_WITH_ALL: u8 = 0;
const WITH_WAYPOINTS: u8 = 1;
const WITH_AIRPORTS: u8 = 2;

/// What the map shows. Whoever draws it asks here, and leaves the rest out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapShows {
    setup: MapSetup,
    range: MapRange,
}

impl MapShows {
    /// What it shows where its scale is as long as `range`.
    pub const fn new(setup: MapSetup, range: MapRange) -> Self {
        Self { setup, range }
    }

    /// How the crew has the map set up.
    pub const fn setup(&self) -> &MapSetup {
        &self.setup
    }

    /// Whether what is shown up to a `share` of the range `up_to` is, if no more is left out than
    /// `least`.
    fn is_within(&self, up_to: Option<MapRange>, share: f64, least: u8) -> bool {
        let is_close =
            |up_to: MapRange| self.range.nautical_miles() <= up_to.nautical_miles() * share;
        self.setup.declutter <= least && up_to.is_some_and(is_close)
    }

    fn has(&self, amount: MapAmount, usual_nm: f64) -> bool {
        self.setup.declutter == ONLY_WITH_ALL
            && self.range.nautical_miles() <= usual_nm * amount.stretch()
    }

    /// Whether airports of any size are shown.
    pub fn airports(&self) -> bool {
        self.is_within(self.setup.aviation.airports, 1.0, WITH_AIRPORTS)
    }

    /// Whether an airport is with so long a runway, feet, and with a tower or without. One with
    /// a tower is at least of middle size.
    pub fn airport(&self, runway_ft: f64, has_tower: bool) -> bool {
        let share = if runway_ft >= LARGE_FT {
            1.0
        } else if runway_ft >= MEDIUM_FT || has_tower {
            MEDIUM
        } else {
            SMALL
        };
        self.is_within(self.setup.aviation.airports, share, WITH_AIRPORTS)
    }

    /// Whether heliports are shown.
    pub fn heliports(&self) -> bool {
        self.setup.aviation.heliports
            && self.is_within(self.setup.aviation.airports, SMALL, WITH_AIRPORTS)
    }

    /// Whether the centre lines before the runways are shown.
    pub fn extensions(&self) -> bool {
        self.is_within(self.setup.aviation.extensions, 1.0, WITH_AIRPORTS)
    }

    /// Whether the ground of the airports is: runways, taxiways, aprons and buildings, with their
    /// names. That it goes with the airports is assumed; table 8-18 does not have it.
    pub fn grounds(&self) -> bool {
        self.is_within(self.setup.aviation.taxiways, 1.0, WITH_AIRPORTS)
    }

    /// Whether waypoints of this kind are shown. Of airports, whether any are.
    pub fn waypoints(&self, kind: WaypointKind) -> bool {
        let aviation = &self.setup.aviation;
        let up_to = match kind {
            WaypointKind::Airport => return self.airports(),
            WaypointKind::Intersection => aviation.intersections,
            WaypointKind::Vor => aviation.vors,
            WaypointKind::Ndb => aviation.beacons,
            WaypointKind::Visual => aviation.visual_points,
            WaypointKind::User => aviation.own,
        };
        self.is_within(up_to, 1.0, WITH_WAYPOINTS)
    }

    /// Whether the airways below 18,000 feet are shown, and those above.
    pub fn airways(&self) -> [bool; 2] {
        let is_close = self.is_within(Some(self.setup.aviation.airways), 1.0, MapSetup::LEAST);
        self.setup.airways.shows().map(|shows| shows && is_close)
    }

    /// Whether airspaces of this kind are shown. That the prohibited ones go with the restricted
    /// ones is assumed: they have no line of their own.
    pub fn airspaces(&self, kind: Airspace) -> bool {
        let airspace = &self.setup.airspace;
        let (up_to, least) = match kind {
            Airspace::ClassB => (airspace.class_b, WITH_WAYPOINTS),
            Airspace::ClassC => (airspace.class_c, WITH_WAYPOINTS),
            Airspace::ClassD => (airspace.class_d, WITH_WAYPOINTS),
            Airspace::Restricted => (airspace.restricted, WITH_AIRPORTS),
            Airspace::Military => (airspace.military, WITH_AIRPORTS),
            Airspace::Other => (airspace.other, WITH_WAYPOINTS),
        };
        self.is_within(up_to, 1.0, least)
    }

    /// Whether an airspace is shown that begins at `floor_ft`.
    pub fn is_low_enough(&self, floor_ft: f64) -> bool {
        self.setup
            .airspace
            .below
            .feet()
            .is_none_or(|limit| floor_ft < limit)
    }

    /// Whether the limits of the airspaces stand on the map.
    pub fn airspace_limits(&self) -> bool {
        self.is_within(self.setup.airspace.labels, 1.0, WITH_AIRPORTS)
    }

    /// Whether an airspace between these two altitudes is gray, since an aircraft at `own_ft` is
    /// far above or below it.
    pub fn is_far_away(&self, [floor_ft, ceiling_ft]: [f64; 2], own_ft: f64) -> bool {
        let [least, most] = BUFFER_FT;
        let share = (own_ft / FULL_BUFFER_FT).clamp(0.0, 1.0);
        let buffer = least + (most - least) * share;
        let is_inside = own_ft >= floor_ft - buffer && own_ft <= ceiling_ft + buffer;
        self.setup.airspace.is_smart && !is_inside
    }

    /// Whether roads are shown.
    pub fn roads(&self) -> bool {
        self.has(self.setup.land.roads, ROADS_NM)
    }

    /// Whether cities and their names are.
    pub fn cities(&self) -> bool {
        self.has(self.setup.land.cities, CITIES_NM)
    }

    /// Whether borders are.
    pub const fn borders(&self) -> bool {
        self.setup.declutter == ONLY_WITH_ALL
    }

    /// Whether rivers and lakes are. The sea always is.
    pub fn water(&self) -> bool {
        self.range.nautical_miles() <= WATER_NM * self.setup.land.water.stretch()
    }

    /// Whether point obstacles are shown at the current range and declutter level.
    pub fn obstacles(&self) -> bool {
        self.is_within(self.setup.own.obstacles, 1.0, WITH_AIRPORTS)
    }

    /// Whether the terrain elevation caution/warning overlay is enabled.
    pub const fn terrain(&self) -> bool {
        self.setup.terrain
    }

    /// Whether the NEXRAD precipitation radar overlay is enabled.
    pub const fn rain(&self) -> bool {
        self.setup.rain
    }

    /// Whether traffic symbols are shown at the current range and declutter level.
    pub fn traffic(&self) -> bool {
        self.setup.traffic && self.is_within(self.setup.traffic_setup.range, 1.0, WITH_AIRPORTS)
    }

    /// Which traffic threat levels are shown.
    pub const fn traffic_mode(&self) -> TrafficMode {
        self.setup.traffic_setup.mode
    }

    /// Weather product overlay settings.
    pub const fn weather(&self) -> &WeatherSetup {
        &self.setup.weather_setup
    }

    /// Whether temporary flight restrictions (TFRs) are shown.
    pub const fn restrictions(&self) -> bool {
        self.setup.aviation.restrictions
    }

    /// Whether the fuel range ring is enabled.
    pub const fn fuel_ring(&self) -> bool {
        self.setup.own.fuel_ring
    }

    /// Fuel reserve duration in minutes for the inner range ring.
    pub const fn fuel_reserve_min(&self) -> u16 {
        self.setup.own.reserve.minutes()
    }

    /// Whether the topography elevation scale legend is enabled alongside topography.
    pub const fn topo_scale(&self) -> bool {
        self.setup.own.topo_scale && self.setup.topography
    }
}
