//! The standby instrument beside the primary sensors.
//!
//! The attitude is that of the simulator's gyro horizon and directional gyro, which are
//! instruments and err as such, while the primary one is that of the aircraft. For the air the
//! simulator has a single airspeed indicator and altimeter. The standby has a tube and a port
//! of its own here: it reckons with the air the aircraft flies in, and ice in the tube of the
//! first does not mislead it.

use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::sensed::{AirData, Attitude, Standby};

use super::{NOSE_UP, RIGHT_WING_DOWN};
use crate::variables::Record;

/// The standard atmosphere at sea level: inches of mercury, and kelvin.
const SEA_LEVEL: [f64; 2] = [29.921_26, 288.15];
const KELVIN: f64 = 273.15;

/// What the instrument shows in the frame `record` tells of.
///
/// It has no altimeter setting to share: the simulator's order that sets one by its number is
/// not among those spoken here.
pub(super) fn standby(record: &Record) -> Option<Standby> {
    let (air, attitude) = (air(record), attitude(record));
    let is_there = air.is_some() || attitude.is_some();
    is_there.then_some(Standby {
        air,
        attitude,
        baro_inhg: None,
        bugs: None,
    })
}

fn air(record: &Record) -> Option<AirData> {
    let number = |name| record.flight.number(name);
    let [sea_inhg, sea_k] = SEA_LEVEL;
    let pressure = number("AMBIENT PRESSURE").filter(|inhg| *inhg > 0.0)? / sea_inhg;
    let kelvin = number("AMBIENT TEMPERATURE")? + KELVIN;
    let density = pressure * sea_k / kelvin.max(1.0);
    Some(AirData {
        // The indicator is right in the air at sea level. How the air is pressed together adds
        // less than a knot at the speeds of a light aircraft.
        ias_kt: number("AIRSPEED TRUE")?.max(0.0) * density.sqrt(),
        pressure_alt_ft: 145_366.45 * (1.0 - pressure.powf(0.190_284)),
        vs_fpm: number("VELOCITY WORLD Y")? * 60.0,
        oat_c: None,
        aoa: None,
    })
}

fn attitude(record: &Record) -> Option<Attitude> {
    let number = |name| record.flight.number(name);
    Some(Attitude {
        pitch_deg: number("ATTITUDE INDICATOR PITCH DEGREES")? * NOSE_UP,
        roll_deg: number("ATTITUDE INDICATOR BANK DEGREES")? * RIGHT_WING_DOWN,
        heading_deg: number("HEADING INDICATOR").map(wrap_360),
        // It feels the same turns and pushes as the first.
        ..super::attitude(record)?
    })
}
