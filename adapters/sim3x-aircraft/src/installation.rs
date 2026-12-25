//! The avionics and the units wired to them.

use glam::DVec3;
use sim_atmosphere::AtmosphereField;
use sim_core::{AirframeArticulation, VehicleState};
use sim_geo::{Geodetic, LocalFrame, ecef_to_geodetic, egm96_undulation_m};
use sim_navaids::Listener;
use sim_rf::RfScene;
use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::SpeedMarks;
use sim3x_avionics::calendar::Date;
use sim3x_avionics::command::Command;
use sim3x_avionics::earth::{FEET_PER_METRE, LatLon, METRES_PER_NM, wrap_360};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::failures::Failures;
use sim3x_avionics::sensed::units::RadioUnits;
use sim3x_avionics::sensed::{
    Ages, Attitude, Fault, FaultKind, GpsFix, Navigator, Sensed, Servos, Traffic, Unit, Weather,
};
use sim3x_avionics::suite::afcs::ServoCommands;
use sim3x_avionics::suite::engine::EngineCommand;

use crate::air_data::{AirDataComputer, Pressures, in_g, upward};
use crate::alignment::{ALIGN_S, Alignment};
use crate::data_link::{self, DataLink, Ground};
use crate::failing::taken_in;
use crate::radio::Receivers;
use crate::standby::{StandbyInstrument, StandbyReadings};
use crate::transponder::Answering;
use crate::voice::{Cockpit, Outside, VoiceRadios};
use crate::{cabin, daylight, engine, satellites};

const SECONDS_PER_HOUR: f64 = 3_600.0;
/// Horizontal error the receiver estimates for itself with corrections in use, feet.
const FIX_ACCURACY_FT: f64 = 6.0;
/// How far out the landing gear is when it is locked down, one being fully.
const GEAR_LOCKED: f64 = 0.999;
/// Slower than this over the ground a track means nothing, knots.
const LEAST_TRACK_KT: f64 = 1.0;

/// The last year the databases' model of the Earth's magnetic field is made for.
const FIELD_MODEL_UNTIL: i32 = 2029;

/// What the aircraft's sensors give at one moment.
#[derive(Clone)]
pub struct Readings<'a> {
    /// Coordinated universal time, seconds since 1970.
    pub utc_s: f64,
    /// The navigation solution of the attitude reference and the satellite receiver.
    pub solution: Option<VehicleState>,
    /// The attitude reference works.
    pub reference: bool,
    /// The satellite receiver has a fix.
    pub fix: bool,
    /// Specific force at the accelerometers, body axes, metres per second squared.
    pub specific_force_m_s2: Option<DVec3>,
    /// Indicated airspeed, metres per second.
    pub indicated_m_s: Option<f64>,
    /// Pressure at the static port, pascals.
    pub static_pa: Option<f64>,
    /// What the standby instrument measures; absent when it does not work.
    pub standby: Option<StandbyReadings>,
    /// Temperature of the outside air, kelvin.
    pub outside_air_k: Option<f64>,
    /// The engine, the tanks, the surfaces and the wheels.
    pub airframe: &'a AirframeArticulation,
    /// Where the radio antennas are and how they lie, and the runway in use.
    pub antenna: Listener,
    /// The world the antennas are in.
    pub around: RfScene<'a>,
    /// The other aircraft the traffic receiver hears; absent when it does not work.
    pub traffic: Option<Vec<Traffic>>,
    /// The weather the ground stations of the data link observe; absent when they send none.
    pub ground_weather: Option<&'a dyn AtmosphereField>,
    /// The autopilot's servos.
    pub servos: Servos,
    /// What the crew works beside the displays, and who is on the air.
    pub cockpit: Cockpit,
}

/// The flight deck in its aircraft.
#[derive(Debug, Clone, PartialEq)]
pub struct Installation {
    /// The avionics.
    pub suite: Suite,
    /// The units that have failed. The avionics are not told: they notice what is missing.
    pub failures: Failures,
    air: AirDataComputer,
    alignment: Alignment,
    standby: StandbyInstrument,
    receivers: Receivers,
    answering: Answering,
    data_link: DataLink,
    ground: Ground,
    voice: VoiceRadios,
    uptime_s: f64,
}

impl Installation {
    /// `suite` as its power comes on, `uptime_s` seconds ago.
    #[must_use]
    pub fn new(suite: Suite, uptime_s: f64) -> Self {
        Self {
            suite,
            failures: Failures::default(),
            air: AirDataComputer::default(),
            alignment: Alignment::new(uptime_s),
            standby: StandbyInstrument::default(),
            receivers: Receivers::default(),
            answering: Answering::default(),
            data_link: DataLink::default(),
            ground: Ground::default(),
            voice: VoiceRadios::default(),
            uptime_s,
        }
    }

    /// Steps the avionics by `dt_s` on `readings`, and gives what the servos are to do.
    pub fn step(&mut self, readings: Readings<'_>, db: &dyn NavDb, dt_s: f64) -> ServoCommands {
        self.uptime_s += dt_s;
        // Airports read out their weather on the radio, whatever has failed of the data link.
        let field = readings.ground_weather;
        let readings = taken_in(&self.failures, self.uptime_s, readings);
        let mut sensed = self.sense(readings, field, db, dt_s);
        self.failures.apply(&mut sensed);
        self.fuelled(&sensed, db);
        self.suite.step(sensed, dt_s, db);
        if let Some(inhg) = self.suite.baro_sync.asked() {
            self.standby.set_baro(inhg);
        }
        self.suite.afcs.servo_commands()
    }

    /// Turns the altimeter setting of the standby instrument to `inhg` inches of mercury, as
    /// its own knob does.
    pub fn set_standby_baro(&mut self, inhg: f64) {
        self.standby.set_baro(inhg);
    }

    /// Tells a fuel computer that was never set what is in the tanks, as whoever filled them
    /// did.
    fn fuelled(&mut self, sensed: &Sensed, db: &dyn NavDb) {
        let engine = &sensed.engine;
        let tanks = engine.fuel_left_gal.zip(engine.fuel_right_gal);
        if let (false, Some((left, right))) = (self.suite.engine.fuel_set, tanks) {
            let filled = EngineCommand::FuelRemaining(left + right);
            self.suite.command(Command::Engine(filled), db).ok();
        }
    }

    /// What the data link receives of `readings` at a place and an altitude, feet above the
    /// sea.
    fn receive(&mut self, readings: &Readings<'_>, height: (LatLon, f64), db: &dyn NavDb) -> Link {
        let (place, utc_s) = (height.0, readings.utc_s);
        self.ground.look(place, utc_s, db);
        let stations = self.ground.heard(height);
        // Where no station is known to stand, one is taken to be in reach.
        let in_reach = stations.as_ref().is_none_or(|heard| !heard.is_empty());
        let air = readings.ground_weather.filter(|_| in_reach);
        let traffic = readings.traffic.clone();
        Link {
            receiver: data_link::receiver(
                traffic.is_some(),
                readings.fix,
                air.is_some(),
                stations.unwrap_or_default(),
            ),
            traffic: traffic
                .map(|heard| data_link::transponding(heard, utc_s, readings.ground_weather)),
            weather: self.data_link.listen(place, utc_s, air, db),
        }
    }

    /// Whether the transponder begins to answer a radar.
    fn replying(&mut self, readings: &Readings<'_>, on_ground: bool) -> bool {
        let operation = self.suite.radios.transponder.operation(on_ground);
        self.answering
            .begins(operation, &readings.antenna, readings.around)
    }

    fn sense(
        &mut self,
        readings: Readings<'_>,
        field: Option<&dyn AtmosphereField>,
        db: &dyn NavDb,
        dt_s: f64,
    ) -> Sensed {
        let motion = readings
            .solution
            .map(|state| Motion::of(&state, readings.specific_force_m_s2));
        let on_ground = readings.airframe.gear_wow.iter().any(|on| *on);
        let stall_kt = stall_kt(&self.suite.aircraft.speeds, readings.airframe);
        let pressures = pressures(&readings, motion);
        let antenna = readings.antenna.position;
        let place = LatLon::new(antenna.lat_rad.to_degrees(), antenna.lon_rad.to_degrees());
        let height = (place, above_the_sea_ft(&antenna));
        let link = self.receive(&readings, height, db);
        let outside = Outside {
            place: height,
            utc_s: readings.utc_s,
            field,
            db,
        };
        let voices = self
            .voice
            .step(&readings.cockpit, &self.suite, &outside, dt_s);
        let reference = motion.filter(|_| readings.reference);
        let measured = reference.map(|m| m.attitude(db));
        let (attitude, aligning) = self.alignment.step(measured, dt_s);
        let standby_level = self.uptime_s >= ALIGN_S;
        let standby = readings
            .standby
            .map(|standby| self.standby.step(standby, standby_level, db, dt_s));
        let utc_s = readings.fix.then_some(readings.utc_s);
        let fix = motion.filter(|_| readings.fix).map(|m| m.fix());
        let units = RadioUnits {
            com: voices.faults,
            replying: self.replying(&readings, on_ground),
            ..RadioUnits::default()
        };
        Sensed {
            uptime_s: self.uptime_s,
            utc_s,
            air: self.air.step(pressures, stall_kt, dt_s),
            attitude,
            aligning,
            standby,
            gps: fix,
            satellites: satellites::in_view(antenna, readings.utc_s, readings.fix),
            engine: engine::sense(readings.airframe),
            cabin: cabin::sense(&self.suite.aircraft, &readings.around, &antenna),
            lights_controller: self.suite.aircraft.fitted.lights_controller,
            gear_down: readings.airframe.gear_pos_norm >= GEAR_LOCKED,
            navigator: navigator(fix),
            nav: self
                .receivers
                .receive(&self.suite, &readings.antenna, readings.around),
            com_receiving: voices.receiving,
            broadcasts: voices.broadcasts,
            com_transmitting: voices.transmitting,
            data_link: link.receiver,
            units,
            traffic: link.traffic,
            weather: link.weather,
            on_ground,
            marker: self.receivers.marker(&self.suite, &readings.antenna, dt_s),
            servos: readings.servos,
            light_bus: readings.cockpit.light_bus,
            devices: readings.cockpit.devices.clone(),
            cockpit_lux: Some(daylight::on_the_panel_lux(antenna, readings.utc_s)),
            faults: faults(reference.is_none(), utc_s),
            terrain_failed: false,
            display_unpowered: false,
            databases_expired: false,
            demonstration: false,
            // The host samples every unit for this very step.
            ages: Ages::default(),
        }
    }
}

/// The external navigator, which finds the same position as the display's own receiver.
fn navigator(fix: Option<GpsFix>) -> Navigator {
    Navigator {
        fix,
        ..Navigator::default()
    }
}

/// The speed the wing stalls at with its flaps as they are, knots.
fn stall_kt(speeds: &SpeedMarks, airframe: &AirframeArticulation) -> f64 {
    let flaps = (airframe.flap_deg / FULL_FLAPS_DEG).clamp(0.0, 1.0);
    speeds.stall_clean_kt + flaps * (speeds.stall_flaps_kt - speeds.stall_clean_kt)
}

/// What the air data computer measures, and how the aircraft moves meanwhile.
fn pressures(readings: &Readings<'_>, motion: Option<Motion>) -> Option<Pressures> {
    readings.static_pa.map(|static_pa| Pressures {
        indicated_m_s: readings.indicated_m_s.unwrap_or(0.0),
        static_pa,
        temperature_k: readings.outside_air_k,
        upward_m_s2: motion.and_then(|m| m.upward_m_s2),
        normal_g: motion.and_then(|m| m.force_g).map(|force| -force.z),
    })
}

/// What the data link gives.
struct Link {
    receiver: sim3x_avionics::sensed::DataLink,
    traffic: Option<Vec<Traffic>>,
    weather: Option<Weather>,
}

/// The height of `at` above mean sea level, feet.
fn above_the_sea_ft(at: &Geodetic) -> f64 {
    (at.height_m - egm96_undulation_m(at.lat_rad, at.lon_rad)) * FEET_PER_METRE
}

/// Flap angle of the landing stall speed, degrees.
const FULL_FLAPS_DEG: f64 = 30.0;

/// What the units report about themselves.
fn faults(reference_silent: bool, utc_s: Option<f64>) -> Vec<Fault> {
    let mut faults = Vec::new();
    if reference_silent {
        faults.push(Fault {
            unit: Unit::Adahrs,
            kind: FaultKind::Hardware,
        });
    }
    if utc_s.is_some_and(|utc| Date::of(utc).year > FIELD_MODEL_UNTIL) {
        faults.push(Fault {
            unit: Unit::Adahrs,
            kind: FaultKind::FieldModelOutOfDate,
        });
    }
    faults
}

/// The navigation solution in the terms the displays use.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Motion {
    position: Geodetic,
    /// Velocity north, east and down, metres per second.
    velocity: DVec3,
    /// Roll, pitch and true heading, radians.
    angles: DVec3,
    rates: DVec3,
    force_g: Option<DVec3>,
    upward_m_s2: Option<f64>,
}

impl Motion {
    pub(crate) fn of(state: &VehicleState, specific_force_m_s2: Option<DVec3>) -> Self {
        let position = ecef_to_geodetic(state.position_ecef);
        let frame = LocalFrame::at(&position);
        let axis = |body: DVec3| frame.ecef_to_ned_vector(state.attitude * body);
        let (nose, right, down) = (axis(DVec3::X), axis(DVec3::Y), axis(DVec3::Z));
        Self {
            position,
            velocity: frame.ecef_to_ned_vector(state.velocity_ecef),
            angles: DVec3::new(
                right.z.atan2(down.z),
                (-nose.z).clamp(-1.0, 1.0).asin(),
                nose.y.atan2(nose.x),
            ),
            rates: state.angular_rate_body,
            force_g: specific_force_m_s2
                .map(|force| DVec3::new(in_g(force.x), in_g(force.y), in_g(force.z))),
            upward_m_s2: specific_force_m_s2.map(|force| upward(axis(force).z)),
        }
    }

    fn at(&self) -> LatLon {
        LatLon::new(
            self.position.lat_rad.to_degrees(),
            self.position.lon_rad.to_degrees(),
        )
    }

    /// Acceleration upward, gravity removed, metres per second squared.
    pub(crate) const fn upward_m_s2(&self) -> Option<f64> {
        self.upward_m_s2
    }

    pub(crate) fn attitude(&self, db: &dyn NavDb) -> Attitude {
        let (roll, pitch) = (self.angles.x, self.angles.y);
        let turn = (self.rates.y * roll.sin() + self.rates.z * roll.cos()) / pitch.cos().max(0.1);
        let force = self.force_g.unwrap_or(DVec3::new(0.0, 0.0, -1.0));
        let heading_true = self.angles.z.to_degrees();
        Attitude {
            pitch_deg: pitch.to_degrees(),
            roll_deg: roll.to_degrees(),
            heading_deg: Some(wrap_360(heading_true - db.variation_deg(self.at()))),
            heading_doubtful: false,
            turn_rate_dps: turn.to_degrees(),
            lateral_g: force.y,
            normal_g: -force.z,
        }
    }

    fn fix(&self) -> GpsFix {
        let geoid_m = egm96_undulation_m(self.position.lat_rad, self.position.lon_rad);
        let ground_speed_kt =
            self.velocity.x.hypot(self.velocity.y) * SECONDS_PER_HOUR / METRES_PER_NM;
        let track = if ground_speed_kt < LEAST_TRACK_KT {
            self.angles.z
        } else {
            self.velocity.y.atan2(self.velocity.x)
        };
        GpsFix {
            at: self.at(),
            altitude_ft: (self.position.height_m - geoid_m) * FEET_PER_METRE,
            ground_speed_kt,
            track_deg: wrap_360(track.to_degrees()),
            vertical_fpm: -self.velocity.z * FEET_PER_METRE * 60.0,
            accuracy_ft: FIX_ACCURACY_FT,
            augmented: true,
            integrity_lost: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_model_older_than_its_time_is_reported() {
        let in_year = |year| {
            let day = Date {
                year,
                month: 7,
                day: 1,
            };
            let utc_s = Some(day.begins_s().unwrap());
            let faults = faults(false, utc_s);
            faults.first().map(|fault| fault.text())
        };
        assert_eq!(in_year(2029), None);
        let told = in_year(2030);
        assert_eq!(told.as_deref(), Some("AHRS IGRF data out of date"));
    }
}
