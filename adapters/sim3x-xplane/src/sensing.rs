//! From X-Plane's datarefs to the readings of the avionics' own sensors.

mod nav;
mod standby;
mod time;

use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::sensed::units::RadioUnits;
use sim3x_avionics::sensed::{
    AirData, Attitude, Climb, DataLink, EngineSensors, GpsFix, Navigator, ReceiverState, Sensed,
    Servos, Traffic,
};
use sim3x_avionics::suite::flight as marks;

use crate::datarefs::{
    ADC_FAILED, AHRS_FAILED, AIRCRAFT, AIRSPEED, ALTITUDE, ALTITUDE_SETTING, AMPS, BUSES, CLIMB,
    CORRECTIONS_FAILED, DIMMER, ELEVATION, EXHAUSTS, FLAPS, FUEL_FLOW, FUEL_PRESSURE, GROUND_SPEED,
    HEADING, HEADS, INCIDENCE, INOPERATIVE, MAGNETOMETER_FAILED, MANIFOLD, MARKERS, NORMAL_G,
    OIL_IN_CELSIUS, OIL_PRESSURE, OIL_TEMPERATURE, ON_GROUND, OUTSIDE_AIR, PITCH, PITCH_RATE,
    RECEIVER_FAILED, RECEIVING, REPLYING, ROLL, RPM, SIDE_G, STALL_WARNING, TANKS, TRACK, TRAFFIC,
    TRANSMITTING, TRIM, VANE_FAILED, YAW_RATE, target,
};
use crate::record::Record;
use nav::Receiver;

const FEET_PER_M: f64 = 1.0 / 0.3048;
const KT_PER_M_S: f64 = 3_600.0 / 1_852.0;
/// A gallon of aviation gasoline weighs six pounds, kilograms.
const KG_PER_GAL: f64 = 6.0 * 0.453_592_37;
/// X-Plane lets a marker's light blink; between two blinks it is still received.
const BLINK_S: f64 = 0.6;
/// Flaps of a Cessna 172 fully down, degrees.
const FULL_FLAPS_DEG: f64 = 30.0;
/// The slowest air that lifts the vane for the angle of attack, knots.
const VANE_FROM_KT: f64 = 25.0;
/// The most lift of a light aircraft's wing with its flaps up, as a coefficient, and how much of
/// it a degree gives: what textbooks take for any such wing, not for one aircraft.
const MOST_LIFT: f64 = 1.5;
const LIFT_PER_DEG: f64 = 0.08;
/// How far off a position is with the corrections for a wide area and without, feet. X-Plane
/// does not tell: its own positions have no error.
const GPS_ERROR_FT: f64 = 12.0;
const UNCORRECTED_FT: f64 = 32.0;

/// The sensors' memory between two frames.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sensing {
    climb: Climb,
    standby: standby::Instrument,
    /// The marker last lit, and for how long it has not been, seconds.
    marker: Option<(u8, f64)>,
    receivers: [Receiver; 2],
}

impl Sensing {
    /// What the sensors read in the frame `record` tells of, `dt_s` after the one before.
    /// `uptime_s` is how long the avionics have been on; `servos` is what those report.
    pub fn sense(&mut self, record: &Record, servos: Servos, uptime_s: f64, dt_s: f64) -> Sensed {
        let [first, second] = &mut self.receivers;
        let nav = [
            first.receive(record, 0, dt_s),
            second.receive(record, 1, dt_s),
        ];
        Sensed {
            uptime_s,
            utc_s: time::utc_s(record),
            air: self.air(record, dt_s),
            attitude: attitude(record, [PITCH, ROLL, HEADING])
                .filter(|_| !has_failed(record, AHRS_FAILED)),
            standby: self.standby.read(record, dt_s),
            gps: gps(record),
            engine: engine(record),
            navigator: Navigator {
                fix: gps(record),
                ..Navigator::default()
            },
            nav,
            com_receiving: RECEIVING.map(|path| record.flag(path)),
            com_transmitting: TRANSMITTING.map(|path| record.flag(path)),
            units: RadioUnits {
                replying: record.flag(REPLYING),
                ..RadioUnits::default()
            },
            // It hears the aircraft X-Plane knows of. The ground stations are added to them.
            data_link: DataLink {
                state: ReceiverState::Operating,
                ..DataLink::default()
            },
            traffic: Some(around(record)),
            on_ground: record.flag(ON_GROUND),
            marker: self.marker(record, dt_s),
            servos,
            light_bus: record
                .number(DIMMER)
                .map(|share| share.clamp(0.0, 1.0) as f32),
            ..Sensed::default()
        }
    }

    fn air(&mut self, record: &Record, dt_s: f64) -> Option<AirData> {
        let read = || Some((record.number(AIRSPEED)?, pressure_altitude_ft(record)?));
        let Some((ias_kt, pressure_alt_ft)) = read() else {
            self.climb = Climb::default();
            return None;
        };
        let satellites = gps(record).and_then(|fix| fix.vertical_fpm);
        let vs_fpm = self.climb.follow(pressure_alt_ft, dt_s, satellites);
        if has_failed(record, ADC_FAILED) {
            return None;
        }
        Some(AirData {
            ias_kt: ias_kt.max(0.0),
            pressure_alt_ft,
            vs_fpm,
            oat_c: record.number(OUTSIDE_AIR),
            aoa: incidence(record, ias_kt),
        })
    }

    fn marker(&mut self, record: &Record, dt_s: f64) -> Option<u8> {
        let lit = (0_u8..).zip(MARKERS).find(|(_, path)| record.flag(path));
        self.marker = match (lit, self.marker) {
            (Some((marker, _)), _) => Some((marker, 0.0)),
            (None, Some((marker, dark_s))) if dark_s + dt_s < BLINK_S => {
                Some((marker, dark_s + dt_s))
            }
            (None, _) => None,
        };
        self.marker.map(|(marker, _)| marker)
    }
}

/// The pressure altitude where the aircraft is, whether or not its air data computer works.
fn pressure_altitude_ft(record: &Record) -> Option<f64> {
    let indicated_ft = record.number(ALTITUDE)?;
    Some(indicated_ft + standard_ft(record.number(ALTITUDE_SETTING)?)?)
}

/// How high the pressure `inhg` is in the standard atmosphere, feet: what an altimeter with
/// that setting reads less than the pressure altitude.
fn standard_ft(inhg: f64) -> Option<f64> {
    let share = inhg / 29.921_26;
    (share > 0.0).then(|| 145_366.45 * (1.0 - share.powf(0.190_284)))
}

/// The angle of attack as a part of the stall's, for which X-Plane gives the angle at which
/// the aircraft's stall warning comes on. There the gauge warns of the stall too.
///
/// The marks of the gauge are shares of the lift, so it counts from where the wing gives none.
/// The vane's own zero is along the fuselage, where the wing already lifts. X-Plane does not tell
/// that angle: it is as far below the warning as a wing takes to give that much lift. The airspeed
/// has no part in it, or a blocked tube would mislead this gauge as well.
fn incidence(record: &Record, ias_kt: f64) -> Option<f64> {
    let warned_deg = record.number(STALL_WARNING).filter(|deg| *deg > 0.0)?;
    let angle_deg = record.number(INCIDENCE)?;
    if has_failed(record, VANE_FAILED) {
        return None;
    }
    // Slower than that no air lifts the vane.
    if ias_kt < VANE_FROM_KT {
        return Some(0.0);
    }
    let part = marks::INCIDENCE.stall + (angle_deg - warned_deg) * LIFT_PER_DEG / MOST_LIFT;
    Some(part.clamp(-1.0, 2.0))
}

/// Whether what the dataref at `path` is of has failed.
fn has_failed(record: &Record, path: &str) -> bool {
    record.number(path) == Some(INOPERATIVE)
}

/// The attitude by the reference whose pitch, roll and heading are at `paths`.
fn attitude(record: &Record, paths: [&str; 3]) -> Option<Attitude> {
    let number = |path| record.number(path);
    let [pitch, roll, heading] = paths;
    let (pitch_deg, roll_deg) = (number(pitch)?, number(roll)?);
    // The gyros are fixed to the aircraft: in a bank part of the turn is felt as pitching.
    let (pitch, roll) = (pitch_deg.to_radians(), roll_deg.to_radians());
    let (up, right) = (number(PITCH_RATE)?, number(YAW_RATE)?);
    Some(Attitude {
        pitch_deg,
        roll_deg,
        heading_deg: number(heading)
            .filter(|_| !has_failed(record, MAGNETOMETER_FAILED))
            .map(wrap_360),
        heading_doubtful: false,
        turn_rate_dps: (up * roll.sin() + right * roll.cos()) / pitch.cos().max(0.1),
        lateral_g: number(SIDE_G).unwrap_or_default(),
        normal_g: number(NORMAL_G).unwrap_or(1.0),
    })
}

fn gps(record: &Record) -> Option<GpsFix> {
    let number = |path| record.number(path);
    if has_failed(record, RECEIVER_FAILED) {
        return None;
    }
    let augmented = !has_failed(record, CORRECTIONS_FAILED);
    Some(GpsFix {
        at: record.at()?,
        altitude_ft: Some(number(ELEVATION)? * FEET_PER_M),
        ground_speed_kt: number(GROUND_SPEED)?.max(0.0) * KT_PER_M_S,
        track_deg: wrap_360(number(TRACK)?),
        vertical_fpm: Some(number(CLIMB)? * FEET_PER_M * 60.0),
        accuracy_ft: if augmented {
            GPS_ERROR_FT
        } else {
            UNCORRECTED_FT
        },
        height_accuracy_ft: None,
        augmented,
        integrity_lost: false,
    })
}

fn engine(record: &Record) -> EngineSensors {
    let number = |path| record.number(path);
    let gallons = |path| record.number(path).map(|kg| kg / KG_PER_GAL);
    let hot = |path| record.number(path).map(fahrenheit);
    let oil = number(OIL_TEMPERATURE);
    let oil_f = if record.flag(OIL_IN_CELSIUS) {
        oil.map(fahrenheit)
    } else {
        oil
    };
    let [left, right] = TANKS;
    EngineSensors {
        rpm: number(RPM),
        manifold_inhg: number(MANIFOLD),
        fuel_flow_gph: number(FUEL_FLOW).map(|kg_s| kg_s * 3_600.0 / KG_PER_GAL),
        fuel_psi: number(FUEL_PRESSURE),
        oil_psi: number(OIL_PRESSURE),
        oil_f,
        cht_f: HEADS.map(hot),
        egt_f: EXHAUSTS.map(hot),
        fuel_left_gal: gallons(left),
        fuel_right_gal: gallons(right),
        // Of the bus that the avionics live on.
        volts: BUSES.into_iter().filter_map(number).reduce(f64::max),
        amps: number(AMPS),
        flaps_deg: number(FLAPS).map(|share| share * FULL_FLAPS_DEG),
        pitch_trim: number(TRIM),
    }
}

fn fahrenheit(celsius: f64) -> f64 {
    celsius * 1.8 + 32.0
}

/// The aircraft around. X-Plane tells how high they are, and their transponders the pressure
/// altitude: that is as much more or less as it is where the pilot's own aircraft is.
fn around(record: &Record) -> Vec<Traffic> {
    let own_ft = record.number(ELEVATION).map(|m| m * FEET_PER_M);
    let more_ft = pressure_altitude_ft(record)
        .zip(own_ft)
        .map(|(pressure, own)| pressure - own);
    (1..=TRAFFIC)
        .filter_map(|index| traffic(record, index, more_ft))
        .collect()
}

/// The aircraft numbered `index`, whose pressure altitude is `more_ft` above its height.
fn traffic(record: &Record, index: usize, more_ft: Option<f64>) -> Option<Traffic> {
    let number = |name| record.number(&target(index, name));
    // The pilot's own is counted with them, and is the first.
    if index as f64 >= record.number(AIRCRAFT)? {
        return None;
    }
    Some(Traffic {
        ident: format!("{:06X}", number("modeS_id").unwrap_or_default() as u32),
        at: LatLon::new(number("position/lat")?, number("position/lon")?),
        altitude_ft: number("position/ele")
            .zip(more_ft)
            .map(|(m, more_ft)| m * FEET_PER_M + more_ft),
        vs_fpm: number("position/vertical_speed").unwrap_or_default(),
        track_deg: number("position/hpath").map(wrap_360),
        ground_speed_kt: number("position/V_msc").unwrap_or_default() * KT_PER_M_S,
        on_ground: record.flag(&target(index, "position/weight_on_wheels")),
        ..Traffic::default()
    })
}
