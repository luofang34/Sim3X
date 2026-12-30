//! How the crew has the map set up (190-01004-03 Rev. P, "Map Setup" and "Map Overlays"). It stays
//! without power, as every setting does.

mod held;
mod item;
mod overlays;

use serde::{Deserialize, Serialize};

use crate::choices::choices;
use crate::field::{Field, FieldData};

use super::MapRange;

pub(crate) use held::Held;
pub use item::{
    AirspaceItem, AviationItem, LandItem, MapItem, MapTab, OwnItem, TrafficItem, WeatherItem,
};
pub use overlays::{TrafficMode, TrafficSetup, WeatherSetup};

choices!(
    /// What is up on the map.
    Orientation = Track {
        /// True north.
        North => "North Up",
        /// The track of the aircraft.
        Track => "Track Up",
        /// Its nose.
        Heading => "Heading Up",
    }
);
choices!(
    /// How far ahead the line on the track reaches.
    TrackVector = Seconds60 {
        /// There is none.
        Off => "OFF",
        /// Half a minute.
        Seconds30 => "30 SEC",
        /// A minute.
        Seconds60 => "60 SEC",
        /// Two minutes.
        Minutes2 => "2 MIN",
        /// Five minutes.
        Minutes5 => "5 MIN",
        /// Ten minutes.
        Minutes10 => "10 MIN",
        /// Twenty minutes.
        Minutes20 => "20 MIN",
    }
);
choices!(
    /// Which altitudes of the plan stand on the map.
    Constraints = SelectedAndActive {
        /// None.
        Off => "Off",
        /// That of the point that is touched.
        Selected => "Selected Only",
        /// And that to which there is guidance.
        SelectedAndActive => "Selected & Active",
        /// All of them.
        All => "All",
    }
);
choices!(
    /// The fuel that the inner ring leaves in the tanks.
    FuelReserve = Minutes45 {
        /// For half an hour.
        Minutes30 => "30 MIN",
        /// For three quarters of an hour.
        Minutes45 => "45 MIN",
        /// For an hour.
        Minutes60 => "60 MIN",
        /// For an hour and a half.
        Minutes90 => "90 MIN",
    }
);
choices!(
    /// How much of a kind of thing stands on the map.
    MapAmount = Normal {
        /// Nothing.
        None => "None",
        /// The least.
        Least => "Least",
        /// Less than usual.
        Less => "Less",
        /// As much as usual.
        Normal => "Normal",
        /// More than usual.
        More => "More",
        /// The most.
        Most => "Most",
    }
);
choices!(
    /// The airspaces are left out that begin above this.
    AirspacesBelow {
        /// None is.
        All => "All",
        /// 18,000 feet.
        Ft18000 => "Below 18000 ft",
        /// 15,000 feet.
        Ft15000 => "Below 15000 ft",
        /// 12,000 feet.
        Ft12000 => "Below 12000 ft",
        /// 9,000 feet.
        Ft9000 => "Below 9000 ft",
        /// 6,000 feet.
        Ft6000 => "Below 6000 ft",
        /// 3,000 feet.
        Ft3000 => "Below 3000 ft",
    }
);
choices!(
    /// The airways on the map. That a new unit has none on it is assumed.
    MapAirways {
        /// None.
        Off => "Off",
        /// Those below 18,000 feet.
        Low => "Low",
        /// Those above.
        High => "High",
        /// Both.
        All => "All",
    }
);

impl FuelReserve {
    /// Reserve duration in minutes.
    pub const fn minutes(self) -> u16 {
        match self {
            Self::Minutes30 => 30,
            Self::Minutes45 => 45,
            Self::Minutes60 => 60,
            Self::Minutes90 => 90,
        }
    }
}

impl TrackVector {
    /// Seconds. None if there is no line.
    pub const fn seconds(self) -> Option<f64> {
        Some(match self {
            Self::Off => return None,
            Self::Seconds30 => 30.0,
            Self::Seconds60 => 60.0,
            Self::Minutes2 => 120.0,
            Self::Minutes5 => 300.0,
            Self::Minutes10 => 600.0,
            Self::Minutes20 => 1_200.0,
        })
    }
}

impl MapAmount {
    /// How many times as wide as usual a map may be that still shows such a thing. That the
    /// steps are these is assumed: no document at hand tells what they do.
    pub(crate) const fn stretch(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Least => 0.25,
            Self::Less => 0.5,
            Self::Normal => 1.0,
            Self::More => 2.0,
            Self::Most => 4.0,
        }
    }
}

impl AirspacesBelow {
    /// Feet. None if no airspace is left out.
    pub const fn feet(self) -> Option<f64> {
        Some(match self {
            Self::All => return None,
            Self::Ft18000 => 18_000.0,
            Self::Ft15000 => 15_000.0,
            Self::Ft12000 => 12_000.0,
            Self::Ft9000 => 9_000.0,
            Self::Ft6000 => 6_000.0,
            Self::Ft3000 => 3_000.0,
        })
    }
}

impl MapAirways {
    /// Whether the low ones are shown, and whether the high ones are.
    pub const fn shows(self) -> [bool; 2] {
        match self {
            Self::Off => [false; 2],
            Self::Low => [true, false],
            Self::High => [false, true],
            Self::All => [true; 2],
        }
    }

    /// The next that the key leads to.
    pub(crate) const fn next(self) -> Self {
        match self {
            Self::Off => Self::Low,
            Self::Low => Self::High,
            Self::High => Self::All,
            Self::All => Self::Off,
        }
    }
}

/// What the tab 'Map' holds (table 8-2). A range that is none stands for 'Off'.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnSetup {
    /// 'Orientation'.
    pub orientation: Orientation,
    /// 'North Up Above': from this range on north is up.
    pub north_up_from: Option<MapRange>,
    /// 'Visual APPR Selector'.
    pub visual_selector: Option<MapRange>,
    /// 'Auto Zoom'.
    pub zooms_itself: bool,
    /// 'Auto Zoom Min' and 'Auto Zoom Max'.
    pub zooms_within: [MapRange; 2],
    /// 'Track Vector Length'.
    pub vector: TrackVector,
    /// 'Altitude Constraints'.
    pub constraints: Constraints,
    /// 'Nav Range Ring'.
    pub ring: bool,
    /// 'Fuel Range Ring'.
    pub fuel_ring: bool,
    /// 'Fuel Reserve Time'.
    pub reserve: FuelReserve,
    /// 'Topo Scale'.
    pub topo_scale: bool,
    /// 'Point Obstacle Range'.
    pub obstacles: Option<MapRange>,
    /// 'Wire Obstacle Range'.
    pub wires: Option<MapRange>,
    /// 'Selected ALT Range Arc'.
    pub altitude_arc: bool,
}

impl Default for OwnSetup {
    fn default() -> Self {
        Self {
            orientation: Orientation::default(),
            north_up_from: Some(MapRange::Nm40),
            visual_selector: Some(MapRange::Nm10),
            zooms_itself: true,
            zooms_within: [MapRange::Nm1p5, MapRange::Nm25],
            vector: TrackVector::default(),
            constraints: Constraints::default(),
            ring: true,
            fuel_ring: false,
            reserve: FuelReserve::default(),
            topo_scale: false,
            obstacles: Some(MapRange::Nm5),
            wires: Some(MapRange::Nm1p5),
            altitude_arc: true,
        }
    }
}

/// What the tab 'Aviation' holds (table 8-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AviationSetup {
    /// 'Airport Range': that of the large ones, of which the others have a part.
    pub airports: Option<MapRange>,
    /// 'Heliports'.
    pub heliports: bool,
    /// 'SafeTaxi Diagrams'.
    pub taxiways: Option<MapRange>,
    /// 'Runway Extensions'.
    pub extensions: Option<MapRange>,
    /// 'Intersection Range'.
    pub intersections: Option<MapRange>,
    /// 'NDB Range'.
    pub beacons: Option<MapRange>,
    /// 'VOR Range'.
    pub vors: Option<MapRange>,
    /// 'VRP Range': the visual reporting points.
    pub visual_points: Option<MapRange>,
    /// 'User Wpt Range'.
    pub own: Option<MapRange>,
    /// 'Airspace Detail'.
    pub airspace: MapAmount,
    /// 'Airway Range'.
    pub airways: MapRange,
    /// 'TFR'.
    pub restrictions: bool,
}

impl Default for AviationSetup {
    fn default() -> Self {
        Self {
            airports: Some(MapRange::Nm25),
            heliports: true,
            taxiways: Some(MapRange::Nm1),
            extensions: Some(MapRange::Nm5),
            intersections: Some(MapRange::Nm4),
            beacons: Some(MapRange::Nm5),
            vors: Some(MapRange::Nm10),
            visual_points: Some(MapRange::Nm4),
            own: Some(MapRange::Nm5),
            airspace: MapAmount::default(),
            airways: MapRange::Nm25,
            restrictions: false,
        }
    }
}

/// What the tab 'Land' holds (table 8-9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LandSetup {
    /// 'Road Detail'.
    pub roads: MapAmount,
    /// 'City Detail'.
    pub cities: MapAmount,
    /// 'State/Province Names'.
    pub states: bool,
    /// 'River/Lake Detail'.
    pub water: MapAmount,
}

impl Default for LandSetup {
    fn default() -> Self {
        Self {
            roads: MapAmount::default(),
            cities: MapAmount::default(),
            states: true,
            water: MapAmount::default(),
        }
    }
}

/// What the tab 'Airspace' holds (table 8-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AirspaceSetup {
    /// 'Airspace Label Range'.
    pub labels: Option<MapRange>,
    /// 'Smart Airspace': those far above or below the aircraft are gray.
    pub is_smart: bool,
    /// 'Show Airspaces'.
    pub below: AirspacesBelow,
    /// 'Class B/TMA Range'.
    pub class_b: Option<MapRange>,
    /// 'Class C/TCA Range'.
    pub class_c: Option<MapRange>,
    /// 'Class A/D Range'.
    pub class_d: Option<MapRange>,
    /// 'Restricted Range'.
    pub restricted: Option<MapRange>,
    /// 'MOA (Military) Range'.
    pub military: Option<MapRange>,
    /// 'Other/ADIZ Range'.
    pub other: Option<MapRange>,
}

impl Default for AirspaceSetup {
    fn default() -> Self {
        Self {
            labels: Some(MapRange::Nm25),
            is_smart: false,
            below: AirspacesBelow::default(),
            class_b: Some(MapRange::Nm75),
            class_c: Some(MapRange::Nm15),
            class_d: Some(MapRange::Nm10),
            restricted: Some(MapRange::Nm100),
            military: Some(MapRange::Nm15),
            other: Some(MapRange::Nm100),
        }
    }
}

/// All of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MapSetup {
    /// What belongs to the map itself.
    pub own: OwnSetup,
    /// What an aircraft flies by.
    pub aviation: AviationSetup,
    /// The land.
    pub land: LandSetup,
    /// The airspaces.
    pub airspace: AirspaceSetup,
    /// Traffic overlay options.
    pub traffic_setup: TrafficSetup,
    /// Weather overlay options.
    pub weather_setup: WeatherSetup,
    /// The ground has the colours of its heights. That a new unit has them is assumed.
    pub topography: bool,
    /// The airways.
    pub airways: MapAirways,
    /// Relative terrain caution/warning overlay.
    pub terrain: bool,
    /// NEXRAD precipitation radar overlay.
    pub rain: bool,
    /// Traffic overlay enabled.
    pub traffic: bool,
    /// How much is left out, from 0 to [`Self::LEAST`] (table 8-18).
    pub declutter: u8,
    /// What stands in the corners, row by row (fig. 8-1 and 8-35).
    pub corners: [Field; 4],
}

impl MapSetup {
    /// The map has the least on it.
    pub const LEAST: u8 = 3;
    /// What stands in the corners of a new unit.
    pub(crate) const CORNERS: [Field; 4] = [
        Field::Data(FieldData::SatelliteHeight),
        Field::Data(FieldData::Track),
        Field::Data(FieldData::GroundSpeed),
        Field::Data(FieldData::Distance),
    ];

    /// The lines of `tab` hold again what they do in a new unit.
    pub(crate) fn restore(&mut self, tab: MapTab) {
        match tab {
            MapTab::Own => self.own = OwnSetup::default(),
            MapTab::Aviation => self.aviation = AviationSetup::default(),
            MapTab::Land => self.land = LandSetup::default(),
            MapTab::Airspace => self.airspace = AirspaceSetup::default(),
            MapTab::Traffic => self.traffic_setup = TrafficSetup::default(),
            MapTab::Weather => self.weather_setup = WeatherSetup::default(),
        }
    }
}

impl Default for MapSetup {
    fn default() -> Self {
        Self {
            own: OwnSetup::default(),
            aviation: AviationSetup::default(),
            land: LandSetup::default(),
            airspace: AirspaceSetup::default(),
            traffic_setup: TrafficSetup::default(),
            weather_setup: WeatherSetup::default(),
            topography: true,
            airways: MapAirways::default(),
            terrain: false,
            rain: false,
            traffic: false,
            declutter: 0,
            corners: Self::CORNERS,
        }
    }
}
