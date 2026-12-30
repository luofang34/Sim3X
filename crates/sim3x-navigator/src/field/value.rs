//! The values that the fields show (table 1-1).

use sim3x_lines::{Direction, GroundSpeed, Guidance, Height, Miles, Seconds, StationIdent};

use crate::clock::Clock;
use crate::frequency::{Frequency, Side};
use crate::fuel::FuelField;
use crate::home::{TimerTime, wind};
use crate::navigator::Navigator;
use crate::plan::PointName;
use crate::view::Angle;

use super::{Field, FieldData};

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
    Name(PointName),
    /// A distance.
    Distance(Miles),
    /// How long something takes.
    Duration(Seconds),
    /// Where the aircraft is from a place: the direction, counted as the crew wants it, and how
    /// far.
    Apart(Angle, Miles),
    /// How far the aircraft is to the right of the line, nautical miles.
    CrossTrack(f64),
    /// How far to the right of the desired track the aircraft goes, degrees.
    TrackError(f64),
    /// The active frequencies of the receiver for navigation and of the radio for speech.
    Radios([Frequency; 2]),
    /// What the receiver for navigation gets.
    Received(Received),
    /// A temperature, Celsius.
    Temperature(f64),
    /// From where the wind blows, counted as the crew wants it, and how fast, knots.
    Wind(Angle, f64),
    /// What a timer shows.
    Timer(TimerTime),
    /// How fast the aircraft goes up, feet in a minute.
    VerticalSpeed(f64),
}

/// What the receiver for navigation is tuned to, and what it gets of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Received {
    /// The frequency.
    pub frequency: Frequency,
    /// The station, once its Morse code is read.
    pub station: Option<StationIdent>,
    /// The radial of a range, or the course of a localizer, from the magnetic north.
    pub direction: Option<Direction>,
}

impl Navigator {
    /// Whether the crew has a field with a safe height, which takes the databases some work.
    pub fn shows_safe_heights(&self) -> bool {
        let settings = &self.memory.settings;
        let is_one = |field: &Field| {
            matches!(
                field,
                Field::Data(FieldData::SafeAltitude | FieldData::MinimumSafeAltitude)
            )
        };
        let mut more = settings
            .navigation_fields
            .iter()
            .chain(&settings.map.corners);
        is_one(&settings.field) || more.any(is_one)
    }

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
            FieldData::FuelFlow => self.fuel(FuelField::Flow).map(FieldValue::Flow),
            FieldData::ActiveWaypoint => self.leg().map(|leg| FieldValue::Name(leg.to.ident)),
            FieldData::DesiredTrack => self.angle(self.guidance()?.track).map(FieldValue::Angle),
            FieldData::Bearing => self.angle(self.guidance()?.bearing?).map(FieldValue::Angle),
            FieldData::Distance => self.guidance()?.distance.map(FieldValue::Distance),
            FieldData::Enroute => self.guidance()?.enroute.map(FieldValue::Duration),
            FieldData::Arrival => at(self.guidance()?.enroute),
            FieldData::DestinationDistance => Some(FieldValue::Distance(destination()?.distance)),
            FieldData::DestinationEnroute => destination()?.enroute.map(FieldValue::Duration),
            FieldData::DestinationArrival => at(destination()?.enroute),
            FieldData::DestinationBearing => self.airport_apart(),
            FieldData::CrossTrack => self.guidance()?.across_nm.map(FieldValue::CrossTrack),
            FieldData::TrackError => {
                let beside_deg = report?.track?.get() - self.guidance()?.track.get();
                Some(FieldValue::TrackError(within_half_a_turn(beside_deg)))
            }
            FieldData::Radio => {
                let both = [Side::Nav, Side::Com].map(|side| self.memory.radios.channels(side));
                Some(FieldValue::Radios(both.map(|channels| channels.active)))
            }
            FieldData::Receiver => self.received().map(FieldValue::Received),
            FieldData::StaticTemperature => {
                self.inputs.sensors.static_c.map(FieldValue::Temperature)
            }
            FieldData::TotalTemperature => self.inputs.sensors.total_c.map(FieldValue::Temperature),
            FieldData::Wind => self.wind(),
            FieldData::GenericTimer => {
                let time = self.session.timer.time(self.memory.timer);
                Some(FieldValue::Timer(time))
            }
            FieldData::Descent => self.time_to_descent().map(FieldValue::Duration),
            FieldData::VerticalSpeed => {
                let path = self.descent_path()?;
                Some(FieldValue::VerticalSpeed(path.required_fpm))
            }
            FieldData::TripTimer => Some(FieldValue::Timer(self.session.trip.time())),
            FieldData::MinimumSafeAltitude => self.inputs.safe.around.map(FieldValue::Height),
            FieldData::SafeAltitude => self.inputs.safe.route.map(FieldValue::Height),
            _ => None,
        }
    }

    /// The wind is what carries the aircraft away from where its nose points (sec. 14.6).
    fn wind(&self) -> Option<FieldValue> {
        let report = self.position()?;
        let ground = (report.track?.get(), report.ground_speed?.get());
        let through = (self.true_heading()?.get(), self.inputs.sensors.true_kt?);
        let (from, knots) = wind(ground, through);
        let from = Direction::new(from).ok()?;
        Some(FieldValue::Wind(self.angle(from)?, knots))
    }

    /// The airport is the last one of the plan, and the way from it the straight one (table 1-1).
    fn airport_apart(&self) -> Option<FieldValue> {
        self.position()?;
        let apart = self.plan()?.airport?;
        let direction = self.angle(apart.direction)?;
        Some(FieldValue::Apart(direction, apart.distance))
    }

    /// None while the receiver has failed.
    fn received(&self) -> Option<Received> {
        let works = !self.has_failed(Side::Nav);
        works.then(|| Received {
            frequency: self.memory.radios.channels(Side::Nav).active,
            station: self.decoded(),
            direction: self.nav_signal().map(|signal| match signal.guidance {
                Guidance::Vor { radial } => radial,
                Guidance::Localizer { course, .. } => course,
            }),
        })
    }
}

/// An angle between two directions, from -180 to 180 degrees.
fn within_half_a_turn(deg: f64) -> f64 {
    match deg {
        _ if deg > 180.0 => deg - 360.0,
        _ if deg <= -180.0 => deg + 360.0,
        _ => deg,
    }
}
