//! The data fields a bar or a page can show.

use serde::{Deserialize, Serialize};

use crate::aircraft::Aircraft;

/// A field about the flight plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanField {
    /// Bearing to the next waypoint.
    Bearing,
    /// Distance to the next waypoint.
    Distance,
    /// Distance to the destination.
    DistanceToDestination,
    /// Desired track.
    DesiredTrack,
    /// Course that rejoins the leg.
    CourseToSteer,
    /// Time of arrival at the next waypoint.
    ArrivalTime,
    /// Time of arrival at the destination.
    ArrivalAtDestination,
    /// Time to the next waypoint.
    TimeEnroute,
    /// Time to the destination.
    TimeToDestination,
    /// Time to the vertical profile.
    TimeToProfile,
    /// Vertical speed the profile needs.
    RequiredVerticalSpeed,
    /// Safe altitude along the route.
    RouteSafeAltitude,
    /// The next waypoint.
    Waypoint,
    /// Distance off the course.
    CrossTrack,
}

/// A field about how the aircraft flies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightField {
    /// Height above the ground.
    AboveGround,
    /// Pressure altitude of the cabin.
    CabinAltitude,
    /// Carbon monoxide in the cabin.
    CarbonMonoxide,
    /// Climb gradient, percent.
    ClimbPercent,
    /// Climb gradient, feet per nautical mile.
    ClimbPerMile,
    /// Density altitude.
    DensityAltitude,
    /// Flight level.
    FlightLevel,
    /// Normal acceleration.
    Load,
    /// Geometric altitude.
    GpsAltitude,
    /// Glide ratio.
    GlideRatio,
    /// Ground speed.
    GroundSpeed,
    /// Difference from the standard temperature.
    StandardDeviation,
    /// Mach number.
    Mach,
    /// Outside air temperature.
    AirTemperature,
    /// Ram air temperature.
    RamTemperature,
    /// Ground track.
    Track,
    /// Rate of climb by the satellites.
    VerticalSpeed,
}

/// A field about fuel and time flown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FuelField {
    /// Distance per gallon.
    Economy,
    /// Endurance.
    Endurance,
    /// Fuel over the destination.
    OverDestination,
    /// Time in flight.
    FlightTime,
    /// Fuel flow.
    Flow,
    /// Fuel remaining.
    Remaining,
    /// Fuel used.
    Used,
    /// Time since the tanks were last to be changed.
    TankTimer,
}

/// A field about the place and the time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaceField {
    /// Local time.
    Local,
    /// Universal time.
    Universal,
    /// Safe altitude around the aircraft.
    SafeAltitude,
    /// Altimeter setting of the nearest reporting station.
    ReportedAltimeter,
    /// Wind at the nearest reporting station.
    ReportedWind,
    /// Dew point at the nearest reporting station.
    ReportedDewPoint,
    /// Relative humidity at the nearest reporting station.
    ReportedHumidity,
    /// Temperature at the nearest reporting station.
    ReportedTemperature,
    /// Accuracy of the position.
    Accuracy,
    /// When the sun rises here today.
    Sunrise,
    /// When it sets.
    Sunset,
}

/// A data field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataField {
    /// About the flight plan.
    Plan(PlanField),
    /// About how the aircraft flies.
    Flight(FlightField),
    /// About fuel and time flown.
    Fuel(FuelField),
    /// About the place and the time.
    Place(PlaceField),
    /// No value: a button of the bar that opens the emergency page.
    Emergency,
}

/// Where a field is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Offered {
    /// In the bar along the top.
    Bar,
    /// On the information page.
    Page,
    /// In both.
    Both,
}

macro_rules! fields {
    ($($place:ident $group:ident $kind:ident $name:ident $short:literal $long:literal;)*) => {
        /// Every field with a value and where it is offered, in the order a list shows them.
        const FIELDS: &[(Offered, DataField)] =
            &[$((Offered::$place, DataField::$group($kind::$name))),*];

        impl DataField {
            /// The label over the value.
            #[must_use]
            pub const fn label(self) -> &'static str {
                match self {
                    Self::Emergency => "Emergency",
                    $(Self::$group($kind::$name) => $short),*
                }
            }

            /// What the field is, in words.
            #[must_use]
            pub const fn title(self) -> &'static str {
                match self {
                    Self::Emergency => "Emergency",
                    $(Self::$group($kind::$name) => $long),*
                }
            }
        }
    };
}

impl DataField {
    /// Whether `aircraft` has what measures it.
    const fn is_measured_in(self, aircraft: &Aircraft) -> bool {
        match self {
            Self::Flight(FlightField::CabinAltitude | FlightField::CarbonMonoxide) => {
                aircraft.fitted.co_detector.is_some()
            }
            _ => true,
        }
    }

    /// What the bar along the top of `aircraft` can show, in the order of its list.
    pub fn of_the_bar(aircraft: &Aircraft) -> impl Iterator<Item = Self> + '_ {
        let all = FIELDS.iter().filter(|(place, _)| *place != Offered::Page);
        all.map(|(_, field)| *field)
            .filter(|field| field.is_measured_in(aircraft))
            .chain(core::iter::once(Self::Emergency))
    }

    /// What the information page of `aircraft` can show, in the order of its list.
    pub fn of_the_page(aircraft: &Aircraft) -> impl Iterator<Item = Self> + '_ {
        let all = FIELDS.iter().filter(|(place, _)| *place != Offered::Bar);
        all.map(|(_, field)| *field)
            .filter(|field| field.is_measured_in(aircraft))
    }
}

fields! {
    Both Flight FlightField AboveGround "AGL" "Height Above Ground";
    Both Plan PlanField Bearing "BRG" "Bearing";
    Both Flight FlightField CabinAltitude "CABIN" "Cabin Altitude";
    Both Flight FlightField ClimbPercent "CLG" "Climb Gradient (Percent)";
    Both Flight FlightField ClimbPerMile "CLM" "Climb Gradient (Alt/NM)";
    Bar Flight FlightField CarbonMonoxide "CO" "PPM";
    Page Plan PlanField CourseToSteer "CTS" "Course to Steer";
    Both Flight FlightField DensityAltitude "DA" "Density Altitude";
    Both Plan PlanField Distance "DIST" "Distance";
    Both Plan PlanField DistanceToDestination "DISTD" "Distance to Destination";
    Both Plan PlanField DesiredTrack "DTK" "Desired Track";
    Both Fuel FuelField Economy "ECO" "Fuel Economy";
    Both Fuel FuelField Endurance "EDR" "Fuel Endurance";
    Both Plan PlanField RouteSafeAltitude "ESA" "En Route Safe Altitude";
    Both Plan PlanField ArrivalTime "ETA" "Time of Arrival";
    Both Plan PlanField ArrivalAtDestination "ETAD" "Time of Arrival at Destination";
    Both Plan PlanField TimeEnroute "ETE" "Time En Route";
    Both Plan PlanField TimeToDestination "ETED" "Time to Destination";
    Both Plan PlanField TimeToProfile "ETV" "Time to VNAV";
    Both Fuel FuelField Flow "FF" "Fuel Flow";
    Both Flight FlightField FlightLevel "FL" "Flight Level";
    Both Fuel FuelField FlightTime "FLT" "Flight Time";
    Both Fuel FuelField OverDestination "FOD" "Fuel Over Destination";
    Page Fuel FuelField TankTimer "FUEL TMR" "Fuel Tank Timer";
    Bar Flight FlightField Load "G" "G Meter";
    Both Flight FlightField GpsAltitude "GPS ALT" "GPS Altitude";
    Both Flight FlightField GlideRatio "GR" "Glide Ratio";
    Both Flight FlightField GroundSpeed "GS" "Ground Speed";
    Both Flight FlightField StandardDeviation "ISA" "ISA Temperature Deviation";
    Both Place PlaceField Local "LCL" "Local Time";
    Both Flight FlightField Mach "MACH" "Mach Number";
    Both Place PlaceField SafeAltitude "MSA" "Minimum Safe Altitude";
    Both Flight FlightField AirTemperature "OAT" "Outside Air Temperature";
    Page Place PlaceField Accuracy "ACC" "Position Accuracy";
    Both Flight FlightField RamTemperature "RAT" "Ram Air Temperature";
    Both Fuel FuelField Remaining "REM" "Fuel Remaining";
    Page Place PlaceField Sunrise "SUNRISE" "Sunrise";
    Page Place PlaceField Sunset "SUNSET" "Sunset";
    Both Flight FlightField Track "TRK" "Ground Track";
    Both Fuel FuelField Used "USD" "Fuel Used";
    Both Place PlaceField Universal "UTC" "Universal Time";
    Page Flight FlightField VerticalSpeed "VS" "Vertical Speed";
    Both Plan PlanField RequiredVerticalSpeed "VSR" "Vertical Speed Required";
    Both Plan PlanField Waypoint "WPT" "Next Waypoint";
    Both Place PlaceField ReportedAltimeter "WX ALTIM" "Reported Altimeter Setting";
    Page Place PlaceField ReportedDewPoint "WX DEW PT" "Wx (Dew Point)";
    Page Place PlaceField ReportedHumidity "WX HUMIDITY" "Wx (Rel. Humidity)";
    Page Place PlaceField ReportedTemperature "WX TEMP" "Wx (Temperature)";
    Both Place PlaceField ReportedWind "WX WIND" "Reported Wind";
    Both Plan PlanField CrossTrack "XTK" "Crosstrack Error";
}
