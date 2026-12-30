//! From the simulation variables to the readings of the avionics' own sensors.

mod replies;
mod standby;

use sim3x_avionics::earth::{wrap_180, wrap_360};
use sim3x_avionics::sensed::units::RadioUnits;
use sim3x_avionics::sensed::{
    AirData, Attitude, DataLink, EngineSensors, GpsFix, NavGuidance, NavSignal, Navigator,
    ReceiverState, Sensed, Servos, Traffic,
};

use crate::variables::{Record, receiver};

const FEET_PER_S2_IN_G: f64 = 32.174;
/// The simulator counts pitch positive nose down, and bank positive to the left.
const NOSE_UP: f64 = -1.0;
const RIGHT_WING_DOWN: f64 = -1.0;
/// The slowest air that lifts the vane for the angle of attack, knots.
const VANE_FROM_KT: f64 = 25.0;
/// No wing stalls so soon after it begins to lift, degrees: the aircraft does not tell.
const LEAST_RANGE_DEG: f64 = 3.0;
const GPS_ERROR_FT: f64 = 12.0;
/// From the beginning of the year 1, from which the simulator counts, to that of 1970,
/// seconds.
const TO_1970_S: f64 = 62_135_596_800.0;

/// What the avionics' own sensors read in the frame `record` tells of.
/// `uptime_s` is how long the avionics have been on; `servos` is what those report.
#[must_use]
pub fn sense(record: &Record, servos: Servos, uptime_s: f64) -> Sensed {
    let number = |name| record.flight.number(name);
    Sensed {
        uptime_s,
        utc_s: number("ABSOLUTE TIME").map(|time_s| time_s - TO_1970_S),
        air: air(record),
        attitude: attitude(record),
        standby: standby::standby(record),
        gps: gps(record),
        engine: engine(record),
        navigator: Navigator {
            fix: gps(record),
            ..Navigator::default()
        },
        nav: [0, 1].map(|index| nav(record, index)),
        units: RadioUnits {
            replying: replies::replying(record, uptime_s),
            ..RadioUnits::default()
        },
        // It hears the aircraft the simulator knows of. The ground stations are added to them.
        data_link: DataLink {
            state: ReceiverState::Operating,
            ..DataLink::default()
        },
        traffic: Some(around(record)),
        on_ground: record.flight.flag("SIM ON GROUND"),
        marker: number("MARKER BEACON STATE").and_then(marker),
        servos: Servos {
            available: number("ELEVATOR POSITION").is_some(),
            ..servos
        },
        ..Sensed::default()
    }
}

/// The aircraft around. The simulator tells how high they are, and their transponders the
/// pressure altitude: that is as much more or less as it is where the user's own aircraft is.
fn around(record: &Record) -> Vec<Traffic> {
    let number = |name| record.flight.number(name);
    let more_ft = number("PRESSURE ALTITUDE")
        .zip(number("GPS POSITION ALT"))
        .map(|(pressure, own)| pressure - own);
    let mut around = record.traffic.clone();
    for traffic in &mut around {
        traffic.altitude_ft = traffic
            .altitude_ft
            .zip(more_ft)
            .map(|(its, more)| its + more);
    }
    around
}

fn air(record: &Record) -> Option<AirData> {
    let number = |name| record.flight.number(name);
    Some(AirData {
        ias_kt: number("AIRSPEED INDICATED")?.max(0.0),
        pressure_alt_ft: number("PRESSURE ALTITUDE")?,
        // The simulator's pressure altitude jumps by several feet many times a minute while the
        // aircraft climbs smoothly. Its vertical speed does not, so it is not worked out here.
        vs_fpm: number("VERTICAL SPEED")?,
        oat_c: number("AMBIENT TEMPERATURE"),
        aoa: incidence(record),
    })
}

/// The angle of attack as a part of the stall's, from where the wing gives no lift to where it
/// gives the most. The lift goes with it, as the marks of the gauge take it to.
fn incidence(record: &Record) -> Option<f64> {
    let number = |name| record.flight.number(name);
    let no_lift_deg = number("ZERO LIFT ALPHA")?;
    let range_deg = number("STALL ALPHA")? - no_lift_deg;
    let angle_deg = number("INCIDENCE ALPHA")? - no_lift_deg;
    if range_deg < LEAST_RANGE_DEG {
        return None;
    }
    // Slower than that no air lifts the vane.
    let is_lifted = number("AIRSPEED INDICATED")? >= VANE_FROM_KT;
    let part = if is_lifted {
        angle_deg / range_deg
    } else {
        0.0
    };
    Some(part.clamp(-1.0, 2.0))
}

/// The marker beacon the avionics know as this one of the simulator's, which counts them from
/// one.
fn marker(state: f64) -> Option<u8> {
    [1.0, 2.0, 3.0]
        .iter()
        .zip(0_u8..)
        .find_map(|(known, marker)| (*known == state).then_some(marker))
}

fn attitude(record: &Record) -> Option<Attitude> {
    let number = |name| record.flight.number(name);
    let pitch_deg = number("PLANE PITCH DEGREES")? * NOSE_UP;
    let roll_deg = number("PLANE BANK DEGREES")? * RIGHT_WING_DOWN;
    // The simulator tells how the aircraft is accelerated; an accelerometer is held up against
    // gravity besides.
    let accelerated = number("ACCELERATION BODY X").unwrap_or_default() / FEET_PER_S2_IN_G;
    let gravity = roll_deg.to_radians().sin() * pitch_deg.to_radians().cos();
    Some(Attitude {
        pitch_deg,
        roll_deg,
        heading_deg: number("PLANE HEADING DEGREES MAGNETIC").map(wrap_360),
        heading_doubtful: false,
        turn_rate_dps: number("TURN INDICATOR RATE").unwrap_or_default(),
        lateral_g: accelerated - gravity,
        normal_g: number("G FORCE").unwrap_or(1.0),
    })
}

fn gps(record: &Record) -> Option<GpsFix> {
    let number = |name| record.flight.number(name);
    Some(GpsFix {
        at: record.at()?,
        altitude_ft: Some(number("GPS POSITION ALT")?),
        ground_speed_kt: number("GPS GROUND SPEED")?.max(0.0),
        track_deg: wrap_360(number("GPS GROUND TRUE TRACK")?),
        vertical_fpm: Some(number("VELOCITY WORLD Y")? * 60.0),
        accuracy_ft: GPS_ERROR_FT,
        height_accuracy_ft: None,
        augmented: true,
        integrity_lost: false,
    })
}

fn engine(record: &Record) -> EngineSensors {
    let number = |name| record.flight.number(name);
    EngineSensors {
        rpm: number("GENERAL ENG RPM:1"),
        manifold_inhg: number("ENG MANIFOLD PRESSURE:1"),
        fuel_flow_gph: number("ENG FUEL FLOW GPH:1"),
        fuel_psi: number("GENERAL ENG FUEL PRESSURE:1"),
        oil_psi: number("ENG OIL PRESSURE:1"),
        oil_f: number("ENG OIL TEMPERATURE:1"),
        // It has one temperature for all of them.
        cht_f: [number("ENG CYLINDER HEAD TEMPERATURE:1"); 4],
        egt_f: [number("ENG EXHAUST GAS TEMPERATURE:1"); 4],
        fuel_left_gal: number("FUEL LEFT QUANTITY"),
        fuel_right_gal: number("FUEL RIGHT QUANTITY"),
        volts: number("ELECTRICAL BUS VOLTAGE:1"),
        amps: number("ELECTRICAL BATTERY LOAD").map(into_the_battery),
        flaps_deg: number("TRAILING EDGE FLAPS LEFT ANGLE"),
        pitch_trim: trim(record),
    }
}

/// The amperes into the battery, as the panel shows them: below zero while it is drained. The
/// simulator tells the `load` on it, which is what is drawn from it.
fn into_the_battery(load: f64) -> f64 {
    // Taken from zero, as the minus of a zero is a zero with a sign.
    0.0 - load
}

/// The elevator trim as a share of its travel to that side, nose up positive.
pub(crate) fn trim(record: &Record) -> Option<f64> {
    let is = record.flight.number("ELEVATOR TRIM POSITION")?;
    Some((is / trim_limit(record, is)?).clamp(-1.0, 1.0))
}

/// How far the elevator trim goes to the side that `toward` has the sign of, degrees.
pub(crate) fn trim_limit(record: &Record, toward: f64) -> Option<f64> {
    let limit = record.flight.number(if toward < 0.0 {
        "ELEVATOR TRIM DOWN LIMIT"
    } else {
        "ELEVATOR TRIM UP LIMIT"
    })?;
    Some(limit.abs()).filter(|limit| *limit > 0.0)
}

fn nav(record: &Record, index: usize) -> Option<NavSignal> {
    let number = |name| record.flight.number(&receiver(index, name));
    let flag = |name| record.flight.flag(&receiver(index, name));
    if !flag("NAV HAS NAV") {
        return None;
    }
    let guidance = if flag("NAV HAS LOCALIZER") {
        let right_deg = number("NAV RADIAL ERROR")?;
        // Behind the station there is a beam too, but none of the avionics' is flown by it.
        if wrap_180(right_deg).abs() > 90.0 {
            return None;
        }
        NavGuidance::Localizer {
            course_deg: wrap_360(number("NAV LOCALIZER")?),
            right_deg,
            // The simulator says how far the aircraft is above the beam.
            up_deg: number("NAV GLIDE SLOPE ERROR")
                .filter(|_| flag("NAV GS FLAG"))
                .map(|above_deg| -above_deg),
        }
    } else {
        NavGuidance::Vor {
            radial_deg: wrap_360(number("NAV RADIAL")?),
        }
    };
    let ident = record.names.word(&receiver(index, "NAV IDENT"));
    Some(NavSignal {
        khz: number("NAV ACTIVE FREQUENCY")?.round() as u32,
        ident: ident.unwrap_or_default().to_owned(),
        guidance,
        dme_nm: number("NAV DME").filter(|_| flag("NAV HAS DME")),
    })
}
