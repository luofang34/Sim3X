//! How values are written, in the units that the crew has chosen.

use sim3x_lines::{ComSpacing, Direction, Height, Miles, Seconds};
use sim3x_navigator::{
    AltitudeUnit, Amount, AmountView, Angle, Clock, CourseView, DistanceUnit, Field, FieldData,
    FieldValue, FieldView, Frequency, FuelField, FuelUnit, NavAngle, Received, Side,
    TemperatureUnit, Units, View,
};

const FOOT_M: f64 = 0.3048;
const NAUTICAL_KM: f64 = 1.852;
const NAUTICAL_STATUTE: f64 = 1.852 / 1.609_344;
/// From here on a distance has no decimals.
const WHOLE: f64 = 99.95;
/// What stands where a value is not known.
const DASHES: &str = "____";

/// What decides how a value is written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Writing {
    units: Units,
    spacing: ComSpacing,
}

impl Writing {
    pub(super) const fn of(view: &View) -> Self {
        Self {
            units: view.units,
            spacing: view.spacing,
        }
    }

    pub(super) fn frequency(&self, frequency: Frequency) -> String {
        frequency.written(self.spacing).to_string()
    }

    /// The dashes have the places of a frequency of the radio on `side`.
    pub(super) fn frequency_or_dashes(&self, side: Side, frequency: Option<Frequency>) -> String {
        let dashes = match (side, self.spacing) {
            (Side::Com, ComSpacing::Narrow) => "___.___",
            _ => "___.__",
        };
        frequency.map_or_else(|| dashes.to_owned(), |known| self.frequency(known))
    }

    /// What a mile is in the unit of distances, and the name of that unit.
    const fn mile(&self) -> (f64, &'static str) {
        match self.units.distance {
            DistanceUnit::Nautical => (1.0, "NM"),
            DistanceUnit::Kilometres => (NAUTICAL_KM, "KM"),
            DistanceUnit::Statute => (NAUTICAL_STATUTE, "SM"),
        }
    }

    pub(super) fn distance_or_dashes(&self, miles: Option<Miles>) -> String {
        let (_, unit) = self.mile();
        miles.map_or_else(|| format!("{DASHES} {unit}"), |miles| self.distance(miles))
    }

    pub(super) fn distance(&self, miles: Miles) -> String {
        let (one, unit) = self.mile();
        let far = miles.get() * one;
        if far < WHOLE {
            format!("{far:.1} {unit}")
        } else {
            format!("{far:.0} {unit}")
        }
    }

    pub(super) fn height(&self, feet: f64) -> String {
        match self.units.altitude {
            AltitudeUnit::Feet => format!("{feet:.0} FT"),
            AltitudeUnit::Metres => format!("{:.0} M", feet * FOOT_M),
        }
    }

    pub(super) fn height_or_dashes(&self, height: Option<Height>) -> String {
        let unit = match self.units.altitude {
            AltitudeUnit::Feet => "FT",
            AltitudeUnit::Metres => "M",
        };
        height.map_or_else(
            || format!("{DASHES} {unit}"),
            |height| self.height(height.get()),
        )
    }

    fn speed(&self, knots: f64) -> String {
        match self.units.distance {
            DistanceUnit::Nautical => format!("{knots:.0} KT"),
            DistanceUnit::Kilometres => format!("{:.0} KPH", knots * NAUTICAL_KM),
            DistanceUnit::Statute => format!("{:.0} MPH", knots * NAUTICAL_STATUTE),
        }
    }

    fn temperature(&self, celsius: f64) -> String {
        let (degrees, unit) = match self.units.temperature {
            TemperatureUnit::Celsius => (celsius, 'C'),
            TemperatureUnit::Fahrenheit => (celsius * 1.8 + 32.0, 'F'),
        };
        // A zero has no sign.
        format!("{:.0}\u{b0}{unit}", degrees.round() + 0.0)
    }

    /// The number of a setting. One with two sides is negative behind UTC, or west; `is_minus`
    /// says it for the zero that is entered there.
    pub(super) fn amount(&self, amount: Amount, value: Option<f64>, is_minus: bool) -> String {
        let Some(value) = value else {
            return DASHES.to_owned();
        };
        let unit = AmountView::unit(amount, self.units.altitude);
        match amount {
            Amount::LocalOffset => {
                let sign = if is_minus { '-' } else { '+' };
                let figures = value.abs() as u32;
                format!("{sign}{:02}:{:02}", figures / 100, figures % 100)
            }
            Amount::Variation => {
                let side = if is_minus { 'W' } else { 'E' };
                format!("{:.0}{unit}{side}", value.abs())
            }
            Amount::Proximity => format!("{value:.1} {unit}"),
            Amount::RunwayLength | Amount::AltitudeBuffer => format!("{value:.0} {unit}"),
        }
    }

    /// The value of a field.
    pub(super) fn field(&self, shown: &FieldView) -> String {
        match shown.value {
            None => self.dashes(shown.field),
            Some(FieldValue::Speed(speed)) => self.speed(speed.get()),
            Some(FieldValue::Height(height)) => self.height(height.get()),
            Some(FieldValue::Angle(track)) => angle(Some(track)),
            Some(FieldValue::Time(clock)) => time_of_day(Some(clock)),
            Some(FieldValue::Flow(flow)) => fuel(FuelField::Flow, Some(flow), self.units.fuel),
            Some(FieldValue::Name(name)) => name.as_str().to_owned(),
            Some(FieldValue::Distance(miles)) => self.distance(miles),
            Some(FieldValue::Duration(time)) => duration(Some(time)),
            Some(FieldValue::Apart(direction, far)) => {
                format!("{} {}", angle(Some(direction)), self.distance(far))
            }
            Some(FieldValue::CrossTrack(right_nm)) => {
                let (one, unit) = self.mile();
                beside::<2>(right_nm * one, &format!(" {unit}"))
            }
            Some(FieldValue::TrackError(right_deg)) => beside::<0>(right_deg, "\u{b0}"),
            Some(FieldValue::Radios(both)) => both.map(|one| self.frequency(one)).join(" "),
            Some(FieldValue::Received(received)) => self.received(&received),
            Some(FieldValue::Temperature(celsius)) => self.temperature(celsius),
            Some(FieldValue::Timer(time)) => time.to_string(),
            Some(FieldValue::Wind(from, knots)) => {
                format!("{} {}", angle(Some(from)), self.speed(knots))
            }
        }
    }

    /// The station, or its frequency until it is known, and where the aircraft is about it.
    fn received(&self, received: &Received) -> String {
        let of = received.station.as_ref().map_or_else(
            || self.frequency(received.frequency),
            |station| station.as_str().to_owned(),
        );
        match received.direction {
            Some(direction) => format!("{of} {}", degrees(Some(direction))),
            None => of,
        }
    }

    /// The dashes have the places and the unit of the value where the figures show them
    /// (fig. 1-24).
    fn dashes(&self, field: Field) -> String {
        match field {
            Field::Data(
                FieldData::Distance | FieldData::DestinationDistance | FieldData::CrossTrack,
            ) => self.distance_or_dashes(None),
            Field::Data(
                FieldData::DesiredTrack
                | FieldData::Bearing
                | FieldData::Track
                | FieldData::TrackError,
            ) => angle(None),
            Field::Data(FieldData::Enroute | FieldData::DestinationEnroute) => duration(None),
            _ => DASHES.to_owned(),
        }
    }
}

/// How far to the `right` something is, with so many `PLACES`, its `unit` and the letter of the
/// side, as at the display beside the unit. There is none where only zeros are written.
fn beside<const PLACES: usize>(right: f64, unit: &str) -> String {
    let figures = format!("{:.PLACES$}", right.abs());
    let is_beside = figures.contains(|digit| matches!(digit, '1'..='9'));
    let side = match (is_beside, right > 0.0) {
        (false, _) => "",
        (true, true) => " R",
        (true, false) => " L",
    };
    format!("{figures}{unit}{side}")
}

/// Two numbers with a colon, from their figures in a row.
pub(super) fn sixties(in_a_row: Option<f64>) -> String {
    in_a_row.map_or_else(
        || "__:__".to_owned(),
        |value| format!("{:02}:{:02}", value as u32 / 100, value as u32 % 100),
    )
}

pub(super) fn time_of_day(clock: Option<Clock>) -> String {
    clock.map_or_else(|| DASHES.to_owned(), |clock| clock.to_string())
}

/// Minutes and seconds, and from an hour on hours and minutes (fig. 1-22 and 8-48).
pub(super) fn duration(time: Option<Seconds>) -> String {
    let Some(time) = time else {
        return "__:__".to_owned();
    };
    let seconds = time.get().max(0.0).round() as u64;
    let [large, small] = if seconds < 3_600 {
        [seconds / 60, seconds % 60]
    } else {
        [seconds / 3_600, seconds / 60 % 60]
    };
    format!("{large:02}:{small:02}")
}

/// An amount of fuel, or its flow (sec. 1.6).
pub(super) fn fuel(field: FuelField, value: Option<f64>, unit: FuelUnit) -> String {
    let number = value.map_or_else(|| DASHES.to_owned(), |value| format!("{value:.1}"));
    let hour = match field {
        FuelField::Flow => "/HR",
        FuelField::OnBoard | FuelField::Full | FuelField::Tabs => "",
    };
    format!("{number} {}{hour}", unit.as_str())
}

/// A direction from 1 to 360 degrees.
pub(super) fn degrees(direction: Option<Direction>) -> String {
    let Some(direction) = direction else {
        return "___\u{b0}".to_owned();
    };
    let whole = match direction.get().round() as u32 % 360 {
        0 => 360,
        degrees => degrees,
    };
    format!("{whole:03}\u{b0}")
}

/// An angle with what it is counted from (sec. 16.6.3): nothing stands for the magnetic north.
pub(super) fn angle(angle: Option<Angle>) -> String {
    let from = match angle.map(|angle| angle.from) {
        None | Some(NavAngle::Magnetic) => "",
        Some(NavAngle::True) => "T",
        Some(NavAngle::User) => "u",
    };
    format!("{}{from}", degrees(angle.map(|angle| angle.direction)))
}

/// What is flown on a leg that leads to no waypoint.
pub(super) fn course(flown: &CourseView) -> String {
    format!("{} {}", flown.by.as_str(), angle(flown.angle))
}

/// `words` in two lines if they are long, as the keys of the pages have them. Two names with a
/// stroke between them stay together, three do not (fig. 14-1).
pub(super) fn in_lines(words: &str) -> String {
    const SHORT: usize = 8;
    match words.rsplit_once(' ') {
        Some((first, last)) if words.len() > SHORT && words.matches('/').count() != 1 => {
            format!("{first}\n{last}")
        }
        _ => words.to_owned(),
    }
}
