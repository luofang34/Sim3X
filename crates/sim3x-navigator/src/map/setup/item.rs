//! The lines of the page 'Map Setup', and what each of them holds.

use crate::choices::choices;

use super::MapSetup;
use super::held::{Held, Ranges, ranges};

choices!(
    /// The tabs of the page (fig. 8-11).
    MapTab {
        /// What belongs to the map itself.
        Own => "Map",
        /// What an aircraft flies by.
        Aviation => "Aviation",
        /// The land.
        Land => "Land",
        /// The airspaces.
        Airspace => "Airspace",
        /// Other aircraft.
        Traffic => "Traffic",
        /// The weather.
        Weather => "Weather",
    }
);
choices!(
    /// A line of the tab 'Map' (table 8-2).
    OwnItem {
        /// What is up.
        Orientation => "Orientation",
        /// From where on north is.
        NorthUpFrom => "North Up Above",
        /// From where on a visual approach is offered.
        VisualSelector => "Visual APPR Selector",
        /// The map changes its range by itself.
        ZoomsItself => "Auto Zoom",
        /// The shortest range to which it does so.
        Closest => "Auto Zoom Min",
        /// The longest.
        Farthest => "Auto Zoom Max",
        /// The line on the track.
        Vector => "Track Vector Length",
        /// The altitudes of the plan.
        Constraints => "Altitude Constraints",
        /// The ring about the aircraft.
        Ring => "Nav Range Ring",
        /// The ring to which the fuel lasts.
        FuelRing => "Fuel Range Ring",
        /// What that leaves in the tanks.
        Reserve => "Fuel Reserve Time",
        /// The scale of the colours of the heights.
        TopoScale => "Topo Scale",
        /// Masts and towers.
        Obstacles => "Point Obstacle Range",
        /// Power lines.
        Wires => "Wire Obstacle Range",
        /// The arc where the selected altitude is reached.
        AltitudeArc => "Selected ALT Range Arc",
    }
);
choices!(
    /// A line of the tab 'Aviation' (table 8-7).
    AviationItem {
        /// Airports.
        Airports => "Airport Range",
        /// Heliports.
        Heliports => "Heliports",
        /// The taxiways of an airport.
        Taxiways => "SafeTaxi Diagrams",
        /// The centre lines before the runways.
        Extensions => "Runway Extensions",
        /// Intersections.
        Intersections => "Intersection Range",
        /// Radio beacons.
        Beacons => "NDB Range",
        /// VORs.
        Vors => "VOR Range",
        /// Visual reporting points.
        VisualPoints => "VRP Range",
        /// The waypoints of the crew.
        Own => "User Wpt Range",
        /// How much of the airspaces.
        Airspace => "Airspace Detail",
        /// Airways.
        Airways => "Airway Range",
        /// Flight restrictions for a time.
        Restrictions => "TFR",
    }
);
choices!(
    /// A line of the tab 'Land' (table 8-9).
    LandItem {
        /// Roads.
        Roads => "Road Detail",
        /// Cities.
        Cities => "City Detail",
        /// The names of states.
        States => "State/Province Names",
        /// Rivers and lakes.
        Water => "River/Lake Detail",
    }
);
choices!(
    /// A line of the tab 'Airspace' (table 8-10).
    AirspaceItem {
        /// Their limits.
        Labels => "Airspace Label Range",
        /// Those far above or below are gray.
        Smart => "Smart Airspace",
        /// Those that begin above an altitude are left out.
        Below => "Show Airspaces",
        /// Class B.
        ClassB => "Class B/TMA Range",
        /// Class C.
        ClassC => "Class C/TCA Range",
        /// Class D.
        ClassD => "Class A/D Range",
        /// Restricted.
        Restricted => "Restricted Range",
        /// Military.
        Military => "MOA (Military) Range",
        /// Any other.
        Other => "Other/ADIZ Range",
    }
);
choices!(
    /// A line of the tab 'Traffic' (table 8-11).
    TrafficItem {
        /// Maximum traffic symbol display range.
        Range => "Range",
        /// Which traffic threat levels are shown.
        Mode => "Traffic",
    }
);
choices!(
    /// A line of the tab 'Weather' (tables 8-12 to 8-14).
    WeatherItem {
        /// Surface airport METAR flight-category dots.
        Metar => "METAR",
        /// Recent lightning strike markers.
        Lightning => "Lightning",
        /// Cloud top altitude overlay.
        CloudTops => "Cloud Tops",
        /// Storm cell movement vectors.
        CellMovement => "Cell Movement",
    }
);

/// A line of one of the tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MapItem {
    /// Of 'Map'.
    Own(OwnItem),
    /// Of 'Aviation'.
    Aviation(AviationItem),
    /// Of 'Land'.
    Land(LandItem),
    /// Of 'Airspace'.
    Airspace(AirspaceItem),
    /// Of 'Traffic'.
    Traffic(TrafficItem),
    /// Of 'Weather'.
    Weather(WeatherItem),
}

ranges!(NORTH_UP: Nm10, Nm15, Nm25, Nm40, Nm50, Nm75, Nm100, Nm150, Nm250);
ranges!(VISUAL: Nm2p5, Nm4, Nm5, Nm7p5, Nm10, Nm15, Nm25);
ranges!(TRAFFIC: Nm1, Nm1p5, Nm2p5, Nm4, Nm5, Nm7p5, Nm10, Nm15, Nm25);
ranges!(OBSTACLES: Nm4, Nm5, Nm7p5, Nm10, Nm15);
ranges!(WIRES: Nm1, Nm1p5, Nm2p5);
ranges!(AIRPORTS: Nm7p5, Nm10, Nm15, Nm25, Nm40, Nm50, Nm75, Nm100, Nm150);
ranges!(TAXIWAYS: Ft1000, Ft1500, Ft2500, Nm0p5, Nm0p75, Nm1, Nm1p5);
ranges!(EXTENSIONS: Nm1, Nm1p5, Nm2p5, Nm4, Nm5);
ranges!(POINTS: Nm0p75, Nm1, Nm1p5, Nm2p5, Nm4, Nm5, Nm7p5, Nm10);
ranges!(VORS: Nm10, Nm15, Nm25, Nm40, Nm50, Nm75, Nm100);
ranges!(
    OWN: Nm0p75, Nm1, Nm1p5, Nm2p5, Nm4, Nm5, Nm7p5, Nm10, Nm15, Nm25, Nm40, Nm50, Nm75, Nm100
);
ranges!(LABELS: Nm7p5, Nm10, Nm15, Nm25, Nm40, Nm50);
ranges!(AIRSPACES: Nm5, Nm7p5, Nm10, Nm15, Nm25, Nm40, Nm50, Nm75, Nm100);

impl MapItem {
    /// Those of a tab, in their order.
    pub(crate) fn of(tab: MapTab) -> impl Iterator<Item = Self> + Clone {
        let own = OwnItem::ALL.iter().copied().map(Self::Own);
        let aviation = AviationItem::ALL.iter().copied().map(Self::Aviation);
        let land = LandItem::ALL.iter().copied().map(Self::Land);
        let airspace = AirspaceItem::ALL.iter().copied().map(Self::Airspace);
        let traffic = TrafficItem::ALL.iter().copied().map(Self::Traffic);
        let weather = WeatherItem::ALL.iter().copied().map(Self::Weather);
        let all = own
            .chain(aviation)
            .chain(land)
            .chain(airspace)
            .chain(traffic)
            .chain(weather);
        all.filter(move |item| item.tab() == tab)
    }

    /// The tab on which it stands.
    pub const fn tab(self) -> MapTab {
        match self {
            Self::Own(_) => MapTab::Own,
            Self::Aviation(_) => MapTab::Aviation,
            Self::Land(_) => MapTab::Land,
            Self::Airspace(_) => MapTab::Airspace,
            Self::Traffic(_) => MapTab::Traffic,
            Self::Weather(_) => MapTab::Weather,
        }
    }

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Own(item) => item.as_str(),
            Self::Aviation(item) => item.as_str(),
            Self::Land(item) => item.as_str(),
            Self::Airspace(item) => item.as_str(),
            Self::Traffic(item) => item.as_str(),
            Self::Weather(item) => item.as_str(),
        }
    }

    /// Whether the map has what it speaks of. A line without that says so.
    pub const fn is_built(self) -> bool {
        !matches!(
            self,
            Self::Own(OwnItem::VisualSelector | OwnItem::Constraints | OwnItem::Wires)
                | Self::Aviation(AviationItem::Airspace)
                | Self::Land(LandItem::States)
                | Self::Weather(WeatherItem::CellMovement)
        )
    }

    /// The words of its list.
    pub(crate) fn words(self) -> &'static [&'static str] {
        self.held(&mut MapSetup::default()).words()
    }

    /// The place in the list of what it holds in `setup`.
    pub(crate) fn place(self, mut setup: MapSetup) -> Option<usize> {
        self.held(&mut setup).place()
    }

    /// What it holds in `setup`.
    pub(crate) fn held(self, setup: &mut MapSetup) -> Held<'_> {
        match self {
            Self::Own(item) => item.held(setup),
            Self::Aviation(item) => item.held(setup),
            Self::Land(item) => item.held(setup),
            Self::Airspace(item) => item.held(setup),
            Self::Traffic(item) => item.held(setup),
            Self::Weather(item) => item.held(setup),
        }
    }
}

impl TrafficItem {
    fn held(self, setup: &mut MapSetup) -> Held<'_> {
        let traffic = &mut setup.traffic_setup;
        match self {
            Self::Range => Held::Range(&mut traffic.range, &TRAFFIC),
            Self::Mode => Held::TrafficMode(&mut traffic.mode),
        }
    }
}

impl WeatherItem {
    fn held(self, setup: &mut MapSetup) -> Held<'_> {
        let weather = &mut setup.weather_setup;
        match self {
            Self::Metar => Held::Switch(&mut weather.metar),
            Self::Lightning => Held::Switch(&mut weather.lightning),
            Self::CloudTops => Held::Switch(&mut weather.cloud_tops),
            Self::CellMovement => Held::Switch(&mut weather.cell_movement),
        }
    }
}

impl OwnItem {
    fn held(self, setup: &mut MapSetup) -> Held<'_> {
        let own = &mut setup.own;
        let [closest, farthest] = &mut own.zooms_within;
        match self {
            Self::Orientation => Held::Orientation(&mut own.orientation),
            Self::NorthUpFrom => Held::Range(&mut own.north_up_from, &NORTH_UP),
            Self::VisualSelector => Held::Range(&mut own.visual_selector, &VISUAL),
            Self::ZoomsItself => Held::Switch(&mut own.zooms_itself),
            Self::Closest => Held::Any(closest),
            Self::Farthest => Held::Any(farthest),
            Self::Vector => Held::Vector(&mut own.vector),
            Self::Constraints => Held::Constraints(&mut own.constraints),
            Self::Ring => Held::Switch(&mut own.ring),
            Self::FuelRing => Held::Switch(&mut own.fuel_ring),
            Self::Reserve => Held::Reserve(&mut own.reserve),
            Self::TopoScale => Held::Switch(&mut own.topo_scale),
            Self::Obstacles => Held::Range(&mut own.obstacles, &OBSTACLES),
            Self::Wires => Held::Range(&mut own.wires, &WIRES),
            Self::AltitudeArc => Held::Switch(&mut own.altitude_arc),
        }
    }
}

impl AviationItem {
    fn held(self, setup: &mut MapSetup) -> Held<'_> {
        let aviation = &mut setup.aviation;
        match self {
            Self::Airports => Held::Range(&mut aviation.airports, &AIRPORTS),
            Self::Heliports => Held::Switch(&mut aviation.heliports),
            Self::Taxiways => Held::Range(&mut aviation.taxiways, &TAXIWAYS),
            Self::Extensions => Held::Range(&mut aviation.extensions, &EXTENSIONS),
            Self::Intersections => Held::Range(&mut aviation.intersections, &POINTS),
            Self::Beacons => Held::Range(&mut aviation.beacons, &POINTS),
            Self::Vors => Held::Range(&mut aviation.vors, &VORS),
            Self::VisualPoints => Held::Range(&mut aviation.visual_points, &POINTS),
            Self::Own => Held::Range(&mut aviation.own, &OWN),
            Self::Airspace => Held::Amount(&mut aviation.airspace),
            Self::Airways => Held::Airways(&mut aviation.airways),
            Self::Restrictions => Held::Switch(&mut aviation.restrictions),
        }
    }
}

impl LandItem {
    fn held(self, setup: &mut MapSetup) -> Held<'_> {
        let land = &mut setup.land;
        match self {
            Self::Roads => Held::Amount(&mut land.roads),
            Self::Cities => Held::Amount(&mut land.cities),
            Self::States => Held::Switch(&mut land.states),
            Self::Water => Held::Amount(&mut land.water),
        }
    }
}

impl AirspaceItem {
    fn held(self, setup: &mut MapSetup) -> Held<'_> {
        let airspace = &mut setup.airspace;
        let range = match self {
            Self::Labels => return Held::Range(&mut airspace.labels, &LABELS),
            Self::Smart => return Held::Switch(&mut airspace.is_smart),
            Self::Below => return Held::Below(&mut airspace.below),
            Self::ClassB => &mut airspace.class_b,
            Self::ClassC => &mut airspace.class_c,
            Self::ClassD => &mut airspace.class_d,
            Self::Restricted => &mut airspace.restricted,
            Self::Military => &mut airspace.military,
            Self::Other => &mut airspace.other,
        };
        Held::Range(range, &AIRSPACES)
    }
}
