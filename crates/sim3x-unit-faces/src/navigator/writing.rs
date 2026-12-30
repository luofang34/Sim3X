//! How values are written, in the units that the crew has chosen.

use sim3x_lines::{ComSpacing, Direction, Miles, Seconds};
use sim3x_navigator::{
    AirInput, AltitudeUnit, Amount, AmountView, Angle, Clock, CourseView, DescentNumber,
    DistanceUnit, Field, FieldData, FieldValue, FieldView, Frequency, FuelField, FuelNumber,
    FuelUnit, NavAngle, PressureUnit, Received, Side, TemperatureUnit, Units, UserNumber, View,
};

/// From here on a distance has no decimals.
const WHOLE: f64 = 99.95;
/// What stands where a value is not known.
pub(super) const DASHES: &str = "____";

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
        let distance = self.units.distance;
        let name = match distance {
            DistanceUnit::Nautical => "NM",
            DistanceUnit::Kilometres => "KM",
            DistanceUnit::Statute => "SM",
        };
        (distance.of_a_mile(), name)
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

    /// A distance in whole miles, or whatever the crew counts in, without the unit.
    pub(super) fn whole_miles(&self, miles: Miles) -> String {
        let (one, _) = self.mile();
        format!("{:.0}", miles.get() * one)
    }

    /// The names of the units for heights, speeds and temperatures.
    const fn height_unit(&self) -> &'static str {
        match self.units.altitude {
            AltitudeUnit::Feet => " FT",
            AltitudeUnit::Metres => " M",
        }
    }

    pub(super) const fn speed_unit(&self) -> &'static str {
        match self.units.distance {
            DistanceUnit::Nautical => " KT",
            DistanceUnit::Kilometres => " KPH",
            DistanceUnit::Statute => " MPH",
        }
    }

    const fn temperature_unit(&self) -> &'static str {
        match self.units.temperature {
            TemperatureUnit::Celsius => "\u{b0}C",
            TemperatureUnit::Fahrenheit => "\u{b0}F",
        }
    }

    pub(super) fn height(&self, feet: f64) -> String {
        self.height_or_dashes(Some(feet))
    }

    pub(super) fn height_or_dashes(&self, feet: Option<f64>) -> String {
        let one = self.units.altitude.of_a_foot();
        whole(feet.map(|feet| feet * one), self.height_unit())
    }

    pub(super) fn speed(&self, knots: f64) -> String {
        self.speed_or_dashes(Some(knots))
    }

    pub(super) fn speed_or_dashes(&self, knots: Option<f64>) -> String {
        let one = self.units.distance.of_a_mile();
        whole(knots.map(|knots| knots * one), self.speed_unit())
    }

    /// A value of the page for density altitude, true airspeed and winds, which is in the units
    /// of the crew already. `is_minus` says it for the zero that is entered there.
    pub(super) fn of_air(&self, input: AirInput, value: Option<f64>, is_minus: bool) -> String {
        if matches!(input, AirInput::Track | AirInput::Heading) {
            let direction = value.and_then(|value| Direction::new(value).ok());
            let from = self.units.angle;
            return angle(direction.map(|direction| Angle { direction, from }));
        }
        let unit = self.unit_of_air(input);
        let is_in_inches = self.units.pressure == PressureUnit::Inches;
        let places = if input == AirInput::Setting && is_in_inches {
            2
        } else {
            0
        };
        let Some(value) = value else {
            return format!("{DASHES}{unit}");
        };
        signed(value, places, unit, is_minus)
    }

    pub(super) const fn unit_of_air(&self, input: AirInput) -> &'static str {
        match input {
            AirInput::PressureAltitude | AirInput::IndicatedAltitude => self.height_unit(),
            AirInput::Setting => match self.units.pressure {
                PressureUnit::Inches => " IN",
                PressureUnit::Hectopascals => " HPA",
                PressureUnit::Millibars => " MB",
            },
            AirInput::Airspeed | AirInput::GroundSpeed => self.speed_unit(),
            AirInput::Temperature => self.temperature_unit(),
            AirInput::Track | AirInput::Heading => match self.units.angle {
                NavAngle::Magnetic => "\u{b0}",
                NavAngle::True => "\u{b0}T",
                NavAngle::User => "\u{b0}u",
            },
        }
    }

    const fn rate_unit(&self) -> &'static str {
        match self.units.altitude {
            AltitudeUnit::Feet => " FPM",
            AltitudeUnit::Metres => " MPS",
        }
    }

    /// A vertical speed, feet in a minute, up positive.
    pub(super) fn rate_or_dashes(&self, fpm: Option<f64>) -> String {
        let value = fpm.map(|fpm| fpm * self.units.altitude.of_a_foot_in_a_minute());
        match value {
            Some(value) => self.of_descent(DescentNumber::Rate, value, false),
            None => format!("{DASHES}{}", self.rate_unit()),
        }
    }

    /// A number of the planned descent, which is in the units of the crew already. `is_minus` says
    /// it for the zero that is entered there. Metres in a second need a figure behind the point;
    /// that is assumed.
    pub(super) fn of_descent(&self, number: DescentNumber, value: f64, is_minus: bool) -> String {
        let places = match (number, self.units.altitude) {
            (DescentNumber::Rate, AltitudeUnit::Metres) => 1,
            _ => 0,
        };
        signed(value, places, self.unit_of_descent(number), is_minus)
    }

    pub(super) const fn unit_of_descent(&self, number: DescentNumber) -> &'static str {
        match number {
            DescentNumber::Altitude => self.height_unit(),
            DescentNumber::Rate => self.rate_unit(),
            DescentNumber::Offset => self.distance_unit(),
        }
    }

    pub(super) const fn unit_of_user(&self, number: UserNumber) -> &'static str {
        match number {
            UserNumber::Radial(_) => "\u{b0}",
            UserNumber::Distance => self.distance_unit(),
            UserNumber::Elevation => self.height_unit(),
        }
    }

    const fn distance_unit(&self) -> &'static str {
        match self.units.distance {
            DistanceUnit::Nautical => " NM",
            DistanceUnit::Kilometres => " KM",
            DistanceUnit::Statute => " SM",
        }
    }

    /// A number with which the planning of the fuel begins, in the units of the crew.
    pub(super) fn of_fuel(&self, number: FuelNumber, value: Option<f64>) -> String {
        match number {
            FuelNumber::OnBoard => fuel(FuelField::OnBoard, value, self.units.fuel),
            FuelNumber::Flow => fuel(FuelField::Flow, value, self.units.fuel),
            FuelNumber::GroundSpeed => self.of_speed(value),
        }
    }

    /// A speed in the unit of the crew.
    pub(super) fn of_speed(&self, value: Option<f64>) -> String {
        whole(value, self.speed_unit())
    }

    /// What stands behind the number of a setting on its keypad.
    pub(super) const fn unit_of(&self, amount: Amount, is_minus: bool) -> &'static str {
        match (amount, self.units.altitude) {
            (Amount::LocalOffset, _) => "",
            (Amount::Variation, _) if is_minus => "\u{b0}W",
            (Amount::Variation, _) => "\u{b0}E",
            (Amount::Proximity, _) => " NM",
            (Amount::RunwayLength, AltitudeUnit::Metres) => " M",
            (Amount::RunwayLength | Amount::AltitudeBuffer, _) => " FT",
        }
    }

    pub(super) const fn fuel_unit(&self) -> FuelUnit {
        self.units.fuel
    }

    /// How far one unit of fuel lasts, which is so many nautical miles (fig. 14-28).
    pub(super) fn efficiency(&self, nm: Option<f64>) -> String {
        let (one, mile) = self.mile();
        let far = nm.map_or_else(|| DASHES.to_owned(), |nm| format!("{:.1}", nm * one));
        format!("{far} {mile}/{}", self.units.fuel.as_str())
    }

    fn temperature(&self, celsius: f64) -> String {
        let degrees = self.units.temperature.of_celsius(celsius);
        whole(Some(degrees), self.temperature_unit())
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
            Some(FieldValue::VerticalSpeed(fpm)) => self.rate_or_dashes(Some(fpm)),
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
            Field::Data(
                FieldData::Enroute | FieldData::DestinationEnroute | FieldData::Descent,
            ) => duration(None),
            Field::Data(FieldData::VerticalSpeed) => self.rate_or_dashes(None),
            _ => DASHES.to_owned(),
        }
    }
}

/// A value without decimals. A zero has no sign.
fn whole(value: Option<f64>, unit: &str) -> String {
    let figures = value.map(|value| format!("{:.0}", value.round() + 0.0));
    format!("{}{unit}", figures.as_deref().unwrap_or(DASHES))
}

/// A value with so many `places`. That it is below zero is written, but not of one of which only
/// zeros are, unless the crew says it with `is_minus`.
fn signed(value: f64, places: usize, unit: &str, is_minus: bool) -> String {
    let figures = format!("{:.places$}", value.abs());
    let is_below = value < 0.0 && figures.contains(|digit| matches!(digit, '1'..='9'));
    let sign = if is_minus || is_below { "-" } else { "" };
    format!("{sign}{figures}{unit}")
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

/// Hours, minutes and seconds. Less than none has a sign.
pub(super) fn lasting(seconds: Option<f64>) -> String {
    let Some(seconds) = seconds else {
        return "__:__:__".to_owned();
    };
    let whole = seconds.abs().round() as u64;
    let sign = if seconds < 0.0 && whole > 0 { "-" } else { "" };
    let [hours, minutes, seconds] = [whole / 3_600, whole / 60 % 60, whole % 60];
    format!("{sign}{hours:02}:{minutes:02}:{seconds:02}")
}

/// An amount of fuel, or its flow (sec. 1.6).
pub(super) fn fuel(field: FuelField, value: Option<f64>, unit: FuelUnit) -> String {
    // A capacity has no tenths (fig. 1-14).
    let places = usize::from(matches!(field, FuelField::OnBoard | FuelField::Flow));
    let number = value.map_or_else(|| DASHES.to_owned(), |value| format!("{value:.places$}"));
    format!("{number}{}", unit_of_fuel(field, unit))
}

pub(super) fn unit_of_fuel(field: FuelField, unit: FuelUnit) -> String {
    let hour = match field {
        FuelField::Flow => "/HR",
        FuelField::OnBoard | FuelField::Full | FuelField::Tabs => "",
    };
    format!(" {}{hour}", unit.as_str())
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
    let from = angle.map_or("", |angle| north(angle.from));
    format!("{}{from}", degrees(angle.map(|angle| angle.direction)))
}

const fn north(from: NavAngle) -> &'static str {
    match from {
        NavAngle::Magnetic => "",
        NavAngle::True => "T",
        NavAngle::User => "u",
    }
}

/// A radial, which has one decimal (fig. 7-21 and 7-26).
pub(super) fn radial(radial: Option<Angle>) -> String {
    let Some(Angle { direction, from }) = radial else {
        return "___._\u{b0}".to_owned();
    };
    let tenths = match (direction.get() * 10.0).round() as u32 % 3_600 {
        0 => 3_600,
        tenths => tenths,
    };
    format!("{:03}.{}\u{b0}{}", tenths / 10, tenths % 10, north(from))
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
