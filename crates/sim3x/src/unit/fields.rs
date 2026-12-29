//! The values of the data fields.

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::SpeedUnit;
use sim3x_avionics::calendar::Date;
use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::sensed::Metar;
use sim3x_avionics::suite::flight::total_c;
use sim3x_avionics::suite::fms::GpsGuidance;
use sim3x_avionics::suite::settings::{
    DataField, FlightField, FuelField, PlaceField, PlanField, TimeFormat,
};
use sim3x_avionics::sun::rise_and_set;

use super::leg_name::leg_name;
use super::style::{compass, distance};

/// A value as it is lettered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shown {
    pub(crate) text: String,
    pub(crate) unit: &'static str,
}

/// The time of day, and which clock it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Clock {
    pub(crate) label: &'static str,
    /// Hours, minutes and seconds as they are written, once the time is known.
    hands: Option<[u64; 3]>,
    /// The half of the day, where the hours are those of one.
    half: &'static str,
}

impl Clock {
    /// Hours and minutes, with the half of the day beside them.
    pub(crate) fn shown(&self) -> Shown {
        let text = match (self.hands, self.half) {
            (None, _) => "__:__".to_owned(),
            (Some([hour, minute, _]), "") => format!("{hour:02}:{minute:02}"),
            (Some([hour, minute, _]), _) => format!("{hour}:{minute:02}"),
        };
        Shown {
            text,
            unit: self.half,
        }
    }

    /// The time to the second, as `9:09:13pm`.
    pub(crate) fn to_the_second(&self) -> String {
        let Shown { text, unit } = self.shown();
        match self.hands {
            None => text,
            Some([_, _, second]) => format!("{text}:{second:02}{}", unit.to_lowercase()),
        }
    }
}

fn known(value: Option<f64>, unit: &'static str, write: impl Fn(f64) -> String) -> Shown {
    Shown {
        text: value.map_or_else(|| "___".to_owned(), write),
        unit,
    }
}

/// A magnetic direction, marked so.
fn direction(value: Option<f64>) -> Shown {
    known(value, "°M", compass)
}

/// A true direction turned to the north the pilot steers by.
pub(crate) fn to_magnetic(suite: &Suite, true_deg: f64) -> f64 {
    wrap_360(true_deg - suite.flight.variation_deg)
}

/// A true direction as the pilot reads it: `112°M`.
pub(crate) fn magnetic(suite: &Suite, true_deg: f64) -> String {
    format!("{}°M", compass(to_magnetic(suite, true_deg)))
}

/// A frequency as it is published, and its unit: beacons in kilohertz, navigation
/// stations and radios in megahertz.
pub(crate) fn frequency(khz: u32) -> (String, &'static str) {
    let mhz = f64::from(khz) / 1_000.0;
    if khz < 2_000 {
        (khz.to_string(), "KHZ")
    } else if khz < 118_000 {
        (format!("{mhz:.2}"), "MHZ")
    } else {
        (format!("{mhz:.3}"), "MHZ")
    }
}

fn whole(value: f64) -> String {
    let text = format!("{value:.0}");
    // What is rounded away leaves no sign.
    if text == "-0" { "0".to_owned() } else { text }
}

/// Hours and minutes, or minutes and seconds below an hour.
pub(crate) fn enroute(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    if total >= 3_600 {
        format!("{}+{:02}", total / 3_600, total / 60 % 60)
    } else {
        format!("{:02}:{:02}", total / 60, total % 60)
    }
}

/// Hours and minutes, also below an hour: a time that counts up for the whole flight never
/// changes what its figures mean.
fn hours(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64 / 60;
    format!("{:02}:{:02}", total / 60, total % 60)
}

/// Minutes and seconds, however many.
fn minutes(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    format!("{:02}:{:02}", total / 60, total % 60)
}

/// The local time's offset from universal time, seconds.
pub(crate) fn offset_s(suite: &Suite) -> f64 {
    if let Some(minutes) = suite.settings.time.offset_min {
        return f64::from(minutes) * 60.0;
    }
    // A time zone is fifteen degrees of longitude. The clock does not jump when the
    // position is lost.
    let lon = suite.receiver.last_at.map_or(0.0, |at| at.lon_deg);
    (lon / 15.0).round() * 3_600.0
}

/// The time `utc_s` by a clock that shows `format`.
fn told(suite: &Suite, utc_s: f64, format: TimeFormat) -> Clock {
    let local = format != TimeFormat::Utc;
    let offset = if local { offset_s(suite) } else { 0.0 };
    let day = (utc_s + offset).rem_euclid(86_400.0) as u64;
    let (hour, minute, second) = (day / 3_600, day / 60 % 60, day % 60);
    let (hour, half) = match format {
        TimeFormat::Twelve => {
            let half = if hour < 12 { "AM" } else { "PM" };
            (if hour % 12 == 0 { 12 } else { hour % 12 }, half)
        }
        _ => (hour, ""),
    };
    Clock {
        label: if local { "LCL" } else { "UTC" },
        hands: Some([hour, minute, second]),
        half,
    }
}

/// `utc_s` as the pilot has set the clock up.
pub(crate) fn time_of_day(suite: &Suite, utc_s: f64) -> Clock {
    told(suite, utc_s, suite.settings.time.format)
}

/// A time of day by the pilot's clock in a field.
fn at_time(suite: &Suite, utc_s: Option<f64>) -> Shown {
    utc_s.map_or_else(
        || known(None, "", whole),
        |utc| time_of_day(suite, utc).shown(),
    )
}

/// The day at `unix_s`, as `07-MAR-19`.
pub(crate) fn dated(unix_s: f64) -> String {
    const MONTHS: [&str; 12] = [
        "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
    ];
    let Date { year, month, day } = Date::of(unix_s);
    let named = usize::from(month).checked_sub(1);
    let month = named.and_then(|index| MONTHS.get(index)).unwrap_or(&"");
    format!("{day:02}-{month}-{:02}", year.rem_euclid(100))
}

/// The day at `utc_s` by the pilot's clock.
pub(crate) fn day(suite: &Suite, utc_s: f64) -> String {
    let universal = suite.settings.time.format == TimeFormat::Utc;
    dated(utc_s + if universal { 0.0 } else { offset_s(suite) })
}

/// The present time.
pub(crate) fn clock(suite: &Suite) -> Clock {
    suite.sensed.utc_s.map_or(
        Clock {
            label: "UTC",
            hands: None,
            half: "",
        },
        |utc| time_of_day(suite, utc),
    )
}

/// The value of `field` now.
pub(crate) fn value(suite: &Suite, field: DataField) -> Shown {
    match field {
        DataField::Plan(field) => plan(suite, field),
        DataField::Flight(field) => flight(suite, field),
        DataField::Fuel(field) => fuel(suite, field),
        DataField::Place(field) => place(suite, field),
        DataField::Emergency => Shown {
            text: String::new(),
            unit: "",
        },
    }
}

/// Distance and time to where the flight ends. None where a leg on the way there cannot be
/// flown: nobody knows how long the way is.
pub(crate) fn to_destination(suite: &Suite) -> Option<(f64, Option<f64>)> {
    let ground_speed = suite.sensed.gps?.ground_speed_kt;
    let landing = suite.fms.landing()?;
    let unflown = suite.unflown_legs(&suite.fms);
    *suite.fms.cumulative(ground_speed, &unflown).get(landing)?
}

fn plan(suite: &Suite, field: PlanField) -> Shown {
    let guidance = suite.fms.guidance;
    let toward = |true_deg: Option<f64>| direction(true_deg.map(|deg| to_magnetic(suite, deg)));
    let destination = || to_destination(suite);
    let arrival = |ete: Option<f64>| {
        let at = suite.sensed.utc_s.zip(ete).map(|(now, ete)| now + ete);
        at_time(suite, at)
    };
    let path = suite.vnav.path;
    match field {
        PlanField::Bearing => toward(guidance.and_then(|g| g.bearing_deg)),
        PlanField::Distance => known(guidance.and_then(|g| g.distance_nm), "NM", distance),
        PlanField::DistanceToDestination => known(destination().map(|(nm, _)| nm), "NM", distance),
        PlanField::DesiredTrack => toward(guidance.map(|g| g.shown_deg)),
        PlanField::CourseToSteer => toward(guidance.map(|g| steer(&g))),
        PlanField::ArrivalTime => arrival(guidance.and_then(|g| g.ete_s)),
        PlanField::ArrivalAtDestination => arrival(destination().and_then(|(_, s)| s)),
        PlanField::TimeEnroute => known(guidance.and_then(|g| g.ete_s), "", enroute),
        PlanField::TimeToDestination => known(destination().and_then(|(_, s)| s), "", enroute),
        PlanField::TimeToProfile => known(path.and_then(|p| p.to_descent_s), "", enroute),
        PlanField::RequiredVerticalSpeed => known(path.map(|p| p.required_fpm), "FPM", |fpm| {
            whole((fpm / 10.0).round() * 10.0)
        }),
        PlanField::RouteSafeAltitude => known(suite.safe.route_ft, "FT", whole),
        PlanField::Waypoint => Shown {
            text: suite
                .fms
                .leg
                .as_ref()
                .map_or_else(|| "____".to_owned(), |leg| leg_name(suite, leg.to.leg())),
            unit: "",
        },
        PlanField::CrossTrack => {
            let across_nm = guidance.and_then(|g| g.across_nm);
            let side = match across_nm {
                Some(nm) if nm > 0.005 => "NM R",
                Some(nm) if nm < -0.005 => "NM L",
                _ => "NM",
            };
            known(across_nm.map(f64::abs), side, |nm| format!("{nm:.2}"))
        }
    }
}

/// The course that meets the leg again half way to its end, or the heading of one without a
/// line.
fn steer(guidance: &GpsGuidance) -> f64 {
    let ahead = (guidance.distance_nm.unwrap_or(0.0) / 2.0).max(0.5);
    let across_nm = guidance.across_nm.unwrap_or(0.0);
    let correction = across_nm.atan2(ahead).to_degrees();
    wrap_360(guidance.shown_deg - correction)
}

/// The temperature in the pilot's unit.
pub(crate) fn temperature(suite: &Suite, celsius: Option<f64>) -> Shown {
    if suite.settings.units.fahrenheit {
        known(celsius, "°F", |c| whole(c * 1.8 + 32.0))
    } else {
        known(celsius, "°C", whole)
    }
}

fn flight(suite: &Suite, field: FlightField) -> Shown {
    let (air, fix) = (suite.sensed.air, suite.sensed.gps);
    let oat = air.and_then(|a| a.oat_c);
    let mach = oat.and_then(|oat| suite.flight.mach(oat));
    let climb = air.zip(fix).and_then(|(air, fix)| {
        (fix.ground_speed_kt > 20.0).then_some(air.vs_fpm / (fix.ground_speed_kt / 60.0))
    });
    match field {
        FlightField::AboveGround => {
            let least = suite.aircraft.least_height_ft;
            let height = suite.flight.above_ground_ft;
            known(height.filter(|ft| *ft >= least), "FT", whole)
        }
        FlightField::CabinAltitude => known(suite.sensed.cabin.map(|c| c.altitude_ft), "FT", whole),
        FlightField::CarbonMonoxide => known(suite.sensed.cabin.map(|c| c.co_ppm), "", whole),
        FlightField::ClimbPerMile => known(climb, "FT/NM", whole),
        FlightField::ClimbPercent => {
            let percent = climb.map(|ft| ft / sim3x_avionics::earth::FEET_PER_NM * 100.0);
            known(percent, "%", |p| format!("{p:.1}"))
        }
        FlightField::DensityAltitude => known(suite.flight.density_alt_ft, "FT", whole),
        FlightField::FlightLevel => known(air.map(|a| a.pressure_alt_ft / 100.0), "", |level| {
            format!("FL{:03.0}", level.max(0.0))
        }),
        FlightField::Load => known(suite.sensed.attitude.map(|a| a.normal_g), "G", |g| {
            format!("{g:+.1}")
        }),
        FlightField::GpsAltitude => known(fix.and_then(|f| f.altitude_ft), "FT", whole),
        FlightField::GlideRatio => {
            let ratio = climb
                .filter(|ft| *ft < -20.0)
                .map(|ft| -sim3x_avionics::earth::FEET_PER_NM / ft);
            known(ratio, ":1", |r| format!("{:.1}", r.min(999.9)))
        }
        FlightField::GroundSpeed => known(fix.map(|f| f.ground_speed_kt), "KT", whole),
        FlightField::StandardDeviation => {
            let standard = air.map(|a| 15.0 - a.pressure_alt_ft * 0.001_981_2);
            known(oat.zip(standard).map(|(oat, isa)| oat - isa), "°C", |d| {
                format!("{d:+.0}")
            })
        }
        FlightField::Mach => known(mach, "M", |m| format!("{m:.2}")),
        FlightField::AirTemperature => temperature(suite, oat),
        FlightField::RamTemperature => {
            temperature(suite, oat.zip(mach).map(|(oat, mach)| total_c(oat, mach)))
        }
        FlightField::Track => direction(suite.flight.track_deg),
        FlightField::VerticalSpeed => known(fix.and_then(|f| f.vertical_fpm), "FPM", |fpm| {
            whole((fpm / 10.0).round() * 10.0 + 0.0)
        }),
    }
}

/// Fuel flow below which the distance flown on a gallon says nothing, gallons per hour.
const LEAST_FLOW_GPH: f64 = 0.5;

/// How far the aircraft gets over the ground on a gallon, statute miles. Every other distance
/// is in nautical ones.
pub(crate) fn economy_mpg(suite: &Suite) -> Option<f64> {
    let flow = suite.engine.flow_gph(&suite.sensed.engine)?;
    let speed_kt = suite.sensed.gps?.ground_speed_kt;
    (flow > LEAST_FLOW_GPH).then(|| SpeedUnit::MilesPerHour.of_kt(speed_kt) / flow)
}

fn fuel(suite: &Suite, field: FuelField) -> Shown {
    let sensors = &suite.sensed.engine;
    let engine = &suite.engine;
    let flow = engine.flow_gph(sensors);
    let tenth = |gal: f64| format!("{gal:.1}");
    match field {
        FuelField::Economy => known(economy_mpg(suite), "MPG", tenth),
        FuelField::Endurance => {
            let left = engine.endurance_h(sensors).map(|h| h * 3_600.0);
            known(left, "", enroute)
        }
        FuelField::OverDestination => {
            let burnt = to_destination(suite)
                .and_then(|(_, s)| s)
                .zip(flow)
                .map(|(s, flow)| s / 3_600.0 * flow);
            known(
                engine
                    .fuel_remaining()
                    .zip(burnt)
                    .map(|(left, gal)| left - gal),
                "GAL",
                tenth,
            )
        }
        FuelField::FlightTime => known(Some(suite.timers.flight_s), "", hours),
        FuelField::Flow => known(flow, "GPH", tenth),
        FuelField::Remaining => known(engine.fuel_remaining(), "GAL", tenth),
        FuelField::Used => known(engine.fuel_used(), "GAL", tenth),
        FuelField::TankTimer => known(Some(suite.tanks.elapsed_s), "", minutes),
    }
}

/// The nearest station whose report gives a value.
fn reported(suite: &Suite, given: impl Fn(&Metar) -> bool) -> Option<&Metar> {
    let here = suite.sensed.gps?.at;
    let weather = suite.sensed.weather.as_ref()?;
    let given = weather.metars.iter().filter(|metar| given(metar));
    given.min_by(|a, b| {
        let reach = |metar: &Metar| metar.at.distance_nm(here);
        reach(a).total_cmp(&reach(b))
    })
}

/// A value of the nearest report that has it.
fn reported_value(suite: &Suite, value: fn(&Metar) -> Option<f64>) -> Option<f64> {
    reported(suite, |metar| value(metar).is_some()).and_then(value)
}

/// Relative humidity from the temperature and the dew point, percent.
fn humidity(metar: &Metar) -> Option<f64> {
    // Magnus's formula for the pressure of water vapour over water.
    let vapour = |celsius: f64| (17.625 * celsius / (243.04 + celsius)).exp();
    let (air, dew) = metar.temperature_c.zip(metar.dewpoint_c)?;
    Some((vapour(dew) / vapour(air) * 100.0).min(100.0))
}

/// When the sun rises or sets here today, by the pilot's clock.
fn sun(suite: &Suite, choose: fn([f64; 2]) -> f64) -> Shown {
    let here = suite.sensed.gps.map(|fix| fix.at);
    let times = here
        .zip(suite.sensed.utc_s)
        .and_then(|(at, now)| rise_and_set(at, now));
    at_time(suite, times.map(choose))
}

/// The present time in a field whose clock shows `format`.
fn clocked(suite: &Suite, format: TimeFormat) -> Shown {
    suite.sensed.utc_s.map_or_else(
        || known(None, "", whole),
        |utc| told(suite, utc, format).shown(),
    )
}

fn place(suite: &Suite, field: PlaceField) -> Shown {
    match field {
        PlaceField::Local => {
            let format = match suite.settings.time.format {
                TimeFormat::Twelve => TimeFormat::Twelve,
                TimeFormat::TwentyFour | TimeFormat::Utc => TimeFormat::TwentyFour,
            };
            clocked(suite, format)
        }
        PlaceField::Universal => clocked(suite, TimeFormat::Utc),
        PlaceField::SafeAltitude => known(suite.safe.around_ft, "FT", whole),
        PlaceField::ReportedAltimeter => {
            let inhg = reported_value(suite, |metar| metar.altimeter_inhg);
            known(inhg, "IN", |inhg| format!("{inhg:.2}"))
        }
        PlaceField::ReportedWind => {
            let wind = reported(suite, |_| true).map(|metar| {
                let from = metar
                    .wind_deg
                    .map_or_else(|| "VRB".to_owned(), |deg| format!("{deg:03.0}°"));
                format!("{from}/{:.0}", metar.wind_kt)
            });
            Shown {
                text: wind.unwrap_or_else(|| "___".to_owned()),
                unit: "KT",
            }
        }
        PlaceField::ReportedDewPoint => {
            temperature(suite, reported_value(suite, |metar| metar.dewpoint_c))
        }
        PlaceField::ReportedHumidity => known(reported_value(suite, humidity), "%", whole),
        PlaceField::ReportedTemperature => {
            temperature(suite, reported_value(suite, |metar| metar.temperature_c))
        }
        PlaceField::Sunrise => sun(suite, |[rise, _]| rise),
        PlaceField::Sunset => sun(suite, |[_, set]| set),
        PlaceField::Accuracy => known(suite.sensed.gps.map(|fix| fix.accuracy_ft), "FT", whole),
    }
}
