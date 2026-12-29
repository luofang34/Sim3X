//! The standby instrument: gyroscopes, a magnetometer and pressure sensors of its own,
//! apart from the primary units and each a little off in its own way.

use avionics_base::laws::{Climb, Lie, airspeed, load_factor, side_force};
use avionics_base::readings::Quantity;
use avionics_simulate::instant;
use glam::{DQuat, DVec3};
use sim_avionics_bay::{AirData as Ports, StandbyReadings};
use sim_core::{SimInstant, StampedReading, VehicleState};
use sim_geo::{LocalFrame, ecef_to_geodetic};
use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::{AirData, Attitude, Standby};
use sim3x_avionics::suite::selections::STANDARD_INHG;

/// How far the instrument's level lies from the aircraft's, degrees of pitch and bank.
const LEVEL_OFF_DEG: [f64; 2] = [0.3, -0.4];
/// Deviation of its magnetometer, degrees.
const HEADING_OFF_DEG: f64 = 1.5;
/// Error of its airspeed, knots.
const AIRSPEED_OFF_KT: f64 = -1.0;
/// Error of its altitude, feet.
const ALTITUDE_OFF_FT: f64 = 15.0;

/// The instrument's memory.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StandbyInstrument {
    climb: Climb,
    /// The setting of its altimeter, inches of mercury.
    baro_inhg: f64,
}

impl Default for StandbyInstrument {
    fn default() -> Self {
        Self {
            climb: Climb::default(),
            baro_inhg: STANDARD_INHG,
        }
    }
}

impl StandbyInstrument {
    /// Sets its altimeter to `inhg` inches of mercury, as its own knob and the flight
    /// display do.
    pub(crate) fn set_baro(&mut self, inhg: f64) {
        self.baro_inhg = inhg;
    }

    /// What it shows of what there was for it to measure. While it is not `aligned` it has no
    /// attitude, and nothing at all where its reading is not to be used.
    pub(crate) fn step(
        &mut self,
        reading: &StampedReading<StandbyReadings>,
        aligned: bool,
        db: &dyn NavDb,
    ) -> Option<Standby> {
        if !reading.validity.is_usable() {
            self.climb = Climb::default();
            return None;
        }
        let StandbyReadings {
            motion,
            specific_force_m_s2: force,
            air,
        } = &reading.value;
        let lie = lie(motion, db);
        let upward_m_s2 = lie.zip(*force);
        let upward_m_s2 = upward_m_s2.and_then(|(lie, force)| lie.upward_m_s2(force.to_array()));
        let attitude = lie.filter(|_| aligned);
        let attitude = attitude.map(|lie| {
            let mut attitude = shown(lie, motion.angular_rate_body, *force);
            let [pitch, roll] = LEVEL_OFF_DEG;
            attitude.pitch_deg += pitch;
            attitude.roll_deg += roll;
            attitude.heading_deg = attitude
                .heading_deg
                .map(|heading| wrap_360(heading + HEADING_OFF_DEG));
            attitude
        });
        Some(Standby {
            air: self.air(reading.timestamp, air.as_ref(), upward_m_s2),
            attitude,
            baro_inhg: Some(self.baro_inhg),
            bugs: None,
        })
    }

    /// Its air data, of the pressures at its `ports`. It has neither a temperature probe nor one
    /// for the angle of attack.
    fn air(
        &mut self,
        at: SimInstant,
        ports: Option<&Ports>,
        upward_m_s2: Option<f64>,
    ) -> Option<AirData> {
        let static_pa = ports.and_then(|ports| ports.static_pa);
        self.climb.measure(instant(at), static_pa, upward_m_s2);
        let ias_kt = airspeed(ports?.impact_pa?)?.value();
        let climb_fpm = self.climb.vertical_speed().map(Quantity::value);
        Some(AirData {
            ias_kt: (ias_kt + AIRSPEED_OFF_KT).max(0.0),
            pressure_alt_ft: self.climb.pressure_altitude()?.value() + ALTITUDE_OFF_FT,
            // It takes half a second to know a climb.
            vs_fpm: climb_fpm.unwrap_or(0.0),
            oat_c: None,
            aoa: None,
        })
    }
}

/// How an aircraft that moves so lies to the level and to magnetic north.
pub(crate) fn lie(motion: &VehicleState, db: &dyn NavDb) -> Option<Lie> {
    let place = ecef_to_geodetic(motion.position_ecef);
    let at = LatLon::new(place.lat_rad.to_degrees(), place.lon_rad.to_degrees());
    let turned = to_level(motion, db.variation_deg(at));
    Lie::of([turned.w, turned.x, turned.y, turned.z])
}

/// The rotation from the axes of an aircraft that moves so to level ones, the first toward
/// magnetic north, which lies `variation_deg` east of true north.
pub(crate) fn to_level(motion: &VehicleState, variation_deg: f64) -> DQuat {
    let place = ecef_to_geodetic(motion.position_ecef);
    let level = DQuat::from_mat3(&LocalFrame::at(&place).ned_to_ecef());
    let to_magnetic = DQuat::from_rotation_z(-variation_deg.to_radians());
    (to_magnetic * level.conjugate() * motion.attitude).normalize()
}

/// The attitude of an aircraft that lies so, turns at `rates_rad_s` and feels the `force`.
pub(crate) fn shown(lie: Lie, rates_rad_s: DVec3, force: Option<DVec3>) -> Attitude {
    let turn = lie.turn(rates_rad_s.to_array());
    let g = |of: fn(f64) -> Option<_>, m_s2: Option<f64>| m_s2.and_then(of).map(Quantity::value);
    Attitude {
        pitch_deg: lie.pitch().0,
        roll_deg: lie.bank().0,
        heading_deg: Some(lie.heading().0),
        heading_doubtful: false,
        turn_rate_dps: turn.map_or(0.0, Quantity::value),
        lateral_g: g(side_force, force.map(|force| force.y)).unwrap_or(0.0),
        // Without accelerometers it is taken to fly level.
        normal_g: g(load_factor, force.map(|force| force.z)).unwrap_or(1.0),
    }
}
