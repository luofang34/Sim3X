//! The field at the right under the windows of the radios (NUN-025, NSY-033), and those on the
//! page with the guidance (sec. 1.11.1).

use serde::{Deserialize, Serialize};
use sim3x_lines::{GroundSpeed, Height, Miles, Seconds};

use crate::choices::choices;
use crate::clock::Clock;
use crate::navigator::Navigator;
use crate::text::Text;
use crate::view::Angle;

choices!(
    /// Values that can stand there (NSY-034). The first is the one of the figures.
    FieldData {
        /// The time to the waypoint.
        Enroute => "ETE",
        /// The active waypoint.
        ActiveWaypoint => "ACTV WPT",
        /// Bearing and distance from the destination.
        DestinationBearing => "B/D APT",
        /// The bearing to the waypoint.
        Bearing => "BRG",
        /// The distance to the waypoint.
        Distance => "DIS",
        /// The distance to the destination.
        DestinationDistance => "DIS to Dest",
        /// The desired track.
        DesiredTrack => "DTK",
        /// The safe altitude en route.
        SafeAltitude => "ESA",
        /// The time of arrival.
        Arrival => "ETA",
        /// The time of arrival at the destination.
        DestinationArrival => "ETA at Dest",
        /// The flow of the fuel.
        FuelFlow => "Fuel Flow",
        /// The ground speed.
        GroundSpeed => "GS",
        /// The height by satellite.
        SatelliteHeight => "GSL",
        /// The timer.
        GenericTimer => "Generic Timer",
        /// The time to the destination.
        DestinationEnroute => "ETE to Dest",
        /// The minimum safe altitude.
        MinimumSafeAltitude => "MSA",
        /// The active frequencies.
        Radio => "NAV/COM",
        /// The static temperature.
        StaticTemperature => "OAT (static)",
        /// The total temperature.
        TotalTemperature => "OAT (total)",
        /// The height by radar.
        RadarHeight => "RAD ALT",
        /// The time.
        Time => "Time",
        /// The time to the descent.
        Descent => "Time to TOD",
        /// The error of the track.
        TrackError => "TKE",
        /// The track.
        Track => "TRK",
        /// The timer of the trip.
        TripTimer => "Trip Timer",
        /// The station that is tuned.
        Receiver => "VOR/LOC",
        /// The vertical speed that is needed.
        VerticalSpeed => "VSR",
        /// The wind.
        Wind => "Wind",
        /// The distance from the track.
        CrossTrack => "XTK",
        /// Nothing.
        Off => "OFF",
    }
);
choices!(
    /// Functions that can stand there (NSY-035). Those of terrain systems are missing: none is
    /// known to be fitted.
    FieldFunction {
        /// The key for the source of the course.
        Course => "CDI",
        /// The key that holds the leg.
        Suspend => "OBS/Suspend",
        /// The switch for work on the scene.
        OnScene => "On Scene",
        /// The key of the timer.
        Timer => "Gen Timer",
        /// Nothing.
        Off => "OFF",
    }
);
choices!(
    /// Pages that it can open (NSY-036). Those that belong to fitted options are missing.
    FieldPage {
        /// The page with the course.
        DefaultNavigation => "DFLT NAV",
        /// The flight plan.
        FlightPlan => "Flight Plan",
        /// The map.
        Map => "Map",
        /// What is nearest.
        Nearest => "Nearest",
        /// The nearest airports.
        NearestAirport => "NEAR APT",
        /// Procedures.
        Procedures => "PROC",
        /// Approaches.
        Approach => "Approach",
        /// Arrivals.
        Arrival => "Arrival",
        /// Departures.
        Departure => "Departure",
        /// The light of the picture.
        Backlight => "Backlight",
        /// Services.
        Services => "Services",
        /// Traffic.
        Traffic => "Traffic",
        /// Terrain.
        Terrain => "Terrain",
        /// Utilities.
        Utilities => "Utilities",
        /// Checklists.
        Checklist => "Checklist",
        /// The planning of the fuel.
        FuelPlan => "Fuel PLAN",
        /// Messages at a time.
        ScheduledMessages => "SCHED MSG",
        /// The planning of a trip.
        TripPlan => "Trip PLAN",
        /// The planning of a descent.
        VerticalPlan => "VCALC",
        /// The frequencies of the crew.
        OwnFrequencies => "User FREQ",
        /// What is known of a waypoint.
        WaypointInfo => "WPT INFO",
        /// Weather.
        Weather => "Weather",
        /// Nothing.
        Off => "OFF",
    }
);

/// The values on the page with the guidance before anybody has chosen others (fig. 1-24).
pub(crate) const NAVIGATION_FIELDS: [Field; 6] = [
    Field::Data(FieldData::Distance),
    Field::Data(FieldData::DesiredTrack),
    Field::Data(FieldData::Bearing),
    Field::Data(FieldData::GroundSpeed),
    Field::Data(FieldData::Track),
    Field::Data(FieldData::Enroute),
];

/// Where a field stands whose content the crew chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FieldPlace {
    /// At the right, under the windows of the radios.
    Side,
    /// On the page with the guidance, by its place there, row by row.
    Navigation(usize),
}

impl FieldPlace {
    pub(crate) const fn is_there(self) -> bool {
        match self {
            Self::Side => true,
            Self::Navigation(place) => place < NAVIGATION_FIELDS.len(),
        }
    }
}

/// What the field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Field {
    /// A value.
    Data(FieldData),
    /// A function.
    Function(FieldFunction),
    /// The way to a page.
    Page(FieldPage),
}

impl Default for Field {
    fn default() -> Self {
        Self::Data(FieldData::default())
    }
}

impl Field {
    /// Whether nothing is to stand there.
    pub const fn is_off(self) -> bool {
        matches!(
            self,
            Self::Data(FieldData::Off)
                | Self::Function(FieldFunction::Off)
                | Self::Page(FieldPage::Off)
        )
    }

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Data(data) => data.as_str(),
            Self::Function(function) => function.as_str(),
            Self::Page(page) => page.as_str(),
        }
    }
}

choices!(
    /// The lists from which the content of the field is chosen (NSY-033).
    FieldTab {
        /// Values.
        Data => "Data",
        /// Functions.
        Function => "Function",
        /// Pages.
        Page => "Page",
    }
);

impl FieldTab {
    pub(crate) const fn words(self) -> &'static [&'static str] {
        match self {
            Self::Data => FieldData::WORDS,
            Self::Function => FieldFunction::WORDS,
            Self::Page => FieldPage::WORDS,
        }
    }

    pub(crate) fn field(self, place: usize) -> Option<Field> {
        match self {
            Self::Data => FieldData::ALL.get(place).copied().map(Field::Data),
            Self::Function => FieldFunction::ALL.get(place).copied().map(Field::Function),
            Self::Page => FieldPage::ALL.get(place).copied().map(Field::Page),
        }
    }
}

/// A value in the field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldValue {
    /// The ground speed.
    Speed(GroundSpeed),
    /// A height.
    Height(Height),
    /// A direction, counted as the crew wants it.
    Angle(Angle),
    /// A time of day.
    Time(Clock),
    /// The flow of the fuel, in the unit that is chosen.
    Flow(f64),
    /// A waypoint.
    Name(Text<8>),
    /// A distance.
    Distance(Miles),
    /// How long something takes.
    Duration(Seconds),
}

impl Navigator {
    /// The value that `field` shows. None stands for dashes: without a position nothing that rests
    /// on it is known (NGP-022), and of some the unit is not told.
    pub(crate) fn value_of(&self, field: Field) -> Option<FieldValue> {
        let Field::Data(data) = field else {
            return None;
        };
        let report = self.position();
        let destination = || self.guidance()?.destination;
        let at = |enroute: Option<Seconds>| self.clock_in(enroute?).map(FieldValue::Time);
        match data {
            FieldData::GroundSpeed => report?.ground_speed.map(FieldValue::Speed),
            FieldData::SatelliteHeight => report?.height.map(FieldValue::Height),
            FieldData::Track => self.angle(report?.track?).map(FieldValue::Angle),
            FieldData::Time => self.clock().map(FieldValue::Time),
            FieldData::FuelFlow => self.fuel(crate::FuelField::Flow).map(FieldValue::Flow),
            FieldData::ActiveWaypoint => self.leg().map(|leg| FieldValue::Name(leg.to)),
            FieldData::DesiredTrack => self.angle(self.guidance()?.track).map(FieldValue::Angle),
            FieldData::Bearing => self.angle(self.guidance()?.bearing?).map(FieldValue::Angle),
            FieldData::Distance => self.guidance()?.distance.map(FieldValue::Distance),
            FieldData::Enroute => self.guidance()?.enroute.map(FieldValue::Duration),
            FieldData::Arrival => at(self.guidance()?.enroute),
            FieldData::DestinationDistance => Some(FieldValue::Distance(destination()?.distance)),
            FieldData::DestinationEnroute => destination()?.enroute.map(FieldValue::Duration),
            FieldData::DestinationArrival => at(destination()?.enroute),
            _ => None,
        }
    }
}
