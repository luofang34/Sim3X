//! The avionics and the units wired to them.

mod standby;
mod supplied;
mod units;

use std::time::Duration;

use avionics_simulate::{Electrics, Sensors, instant};
use sim_atmosphere::AtmosphereField;
use sim_core::AirframeArticulation;
use sim_geo::{Geodetic, egm96_undulation_m};
use sim_navaids::Listener;
use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::SpeedMarks;
use sim3x_avionics::calendar::Date;
use sim3x_avionics::command::Command;
use sim3x_avionics::earth::{FEET_PER_METRE, LatLon};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::failures::Failures;
use sim3x_avionics::sensed::power::{Power, Supply};
use sim3x_avionics::sensed::units::RadioUnits;
use sim3x_avionics::sensed::{
    Ages, AirData, Attitude, Fault, FaultKind, GpsFix, Navigator, Satellite, Sensed, Servos,
    Traffic, Unit, Weather, Yoke,
};
use sim3x_avionics::step::Clock;
use sim3x_avionics::suite::afcs::ServoCommands;
use sim3x_avionics::suite::engine::EngineCommand;
use sim3x_avionics::time::Time;
use sim3x_stack::{SecondStations, Stack, Stations, ToStandby, Told};
use sim3x_stations::{Ground, on_the_panel_lux};

use crate::alignment::Alignment;
use crate::data_link::{self, DataLink};
use crate::failing::taken_in;
use crate::lights::{Following, LightWiring};
use crate::radio::Receivers;
use crate::reference::ServoReference;
use crate::standby::StandbyInstrument;
use crate::transponder::Answering;
use crate::voice::{Cockpit, Outside, VoiceRadios};
use crate::{cabin, engine, measured, satellites};

/// How far out the landing gear is when it is locked down, one being fully.
const GEAR_LOCKED: f64 = 0.999;

/// The last year the databases' model of the Earth's magnetic field is made for.
const FIELD_MODEL_UNTIL: i32 = 2029;

/// What there is for the units of the deck at one moment.
#[derive(Clone)]
pub struct Readings<'a> {
    /// What the aircraft's sensors measured, each at its own instant, and the world around its
    /// antennas.
    pub sensors: sim_avionics_bay::Readings<'a>,
    /// The other aircraft the traffic receiver hears; absent when it does not work.
    pub traffic: Option<Vec<Traffic>>,
    /// The weather the ground stations of the data link observe; absent when they send none.
    pub ground_weather: Option<&'a dyn AtmosphereField>,
    /// The autopilot's servos.
    pub servos: Servos,
    /// What the crew works beside the displays, and who is on the air.
    pub cockpit: Cockpit,
    /// What the aircraft gives the avionics to live on.
    pub electrics: Electrics,
}

/// The flight deck in its aircraft.
#[derive(Debug, Clone, PartialEq)]
pub struct Installation {
    /// The avionics.
    pub suite: Suite,
    /// The units that have failed. The avionics are not told: they notice what is missing.
    pub failures: Failures,
    /// Which units are wired to a dimmer of the cockpit's lights.
    pub lights: LightWiring,
    /// The primary units.
    units: Option<Sensors>,
    alignment: Alignment,
    standby: StandbyInstrument,
    /// The units beside the display that the aircraft has.
    stack: Stack,
    /// What the databases last told the navigator.
    stations: Stations,
    /// What they last told the second radio.
    second_stations: SecondStations,
    receivers: Receivers,
    answering: Answering,
    data_link: DataLink,
    ground: Ground,
    voice: VoiceRadios,
    power: Power,
    following: Following,
    has_started: bool,
    servo_reference: ServoReference,
    uptime_s: f64,
    /// How long the standby instrument has been on, seconds.
    standby_on_s: f64,
    /// The instant of the last step.
    now: Time,
    clock: Clock,
    /// The time of day that the satellites last told, and when they did.
    told_time: Option<(Time, f64)>,
}

impl Installation {
    /// `suite` as its power comes on, `uptime_s` seconds ago.
    #[must_use]
    pub fn new(suite: Suite, uptime_s: f64) -> Self {
        Self {
            suite,
            failures: Failures::default(),
            lights: LightWiring::NONE,
            units: measured::units(),
            alignment: Alignment::new(uptime_s),
            standby: StandbyInstrument::default(),
            stack: Stack::default(),
            stations: Stations::default(),
            second_stations: SecondStations::default(),
            receivers: Receivers::default(),
            answering: Answering::default(),
            data_link: DataLink::default(),
            ground: Ground::default(),
            voice: VoiceRadios::default(),
            power: Power::default(),
            following: Following::default(),
            has_started: false,
            servo_reference: ServoReference::default(),
            uptime_s,
            standby_on_s: uptime_s,
            now: Time::START,
            clock: Clock::new(),
            told_time: None,
        }
    }

    /// Steps the avionics by `dt_s` on `readings`, and gives what the servos are to do.
    pub fn step(&mut self, readings: Readings<'_>, db: &dyn NavDb, dt_s: f64) -> ServoCommands {
        self.standby_on_s += dt_s;
        self.has_started = false;
        let standby = self.stand_by(&readings, db);
        // All units are taken to be on this one bus: which breaker feeds which is not known.
        let volts = readings.electrics.avionics_bus.map(|volts| volts.0);
        let supply = self.power.follow(volts, dt_s);
        match supply {
            Supply::Fails => {
                self.starve(units::feeds(volts), standby, &readings, dt_s);
                self.darken(is_on_ground(&readings.sensors), db);
                return supplied::nothing();
            }
            Supply::Returns => self.start_again(),
            Supply::Works | Supply::Dips => {}
        }
        self.uptime_s += dt_s;
        self.following.step(&self.lights, &readings.electrics, dt_s);
        self.stack.work_plan(&mut self.suite, &self.stations, db);
        // Airports read out their weather on the radio, whatever has failed of the data link.
        let field = readings.ground_weather;
        let readings = self.received(taken_in(&self.failures, self.uptime_s, readings));
        let (mut sensed, heard) = self.sense(readings, standby, field, db, dt_s);
        self.failures.apply(&mut sensed);
        let told = Told {
            feeds: units::feeds(volts),
            ..heard
        };
        self.stack.step(&told, &self.failures, &mut sensed, dt_s);
        sensed.servos.available &= supply != Supply::Dips;
        self.fuelled(&sensed, db);
        self.go_on(sensed, db, dt_s);
        self.cross_fill();
        let mut asked = if supply == Supply::Dips {
            supplied::nothing()
        } else {
            self.suite.afcs.servo_commands()
        };
        let shown = self.suite.sensed.attitude;
        asked.follow = self.servo_reference.asks(asked.follow, shown, dt_s);
        asked
    }

    /// What comes through to the servos of the buttons the `hands` hold on the yoke.
    #[must_use]
    pub fn yoke(&self, hands: Yoke) -> Yoke {
        self.failures.yoke(hands, self.uptime_s)
    }

    /// Whether a `command` of the crew reaches the avionics.
    #[must_use]
    pub fn lets_through(&self, command: &Command) -> bool {
        self.power.is_on() && self.failures.lets_through(command, self.uptime_s)
    }

    /// Steps the avionics on what is `sensed`. The simulator steps this deck as often as the
    /// avionics are to step, so there are no frames to cut.
    fn go_on(&mut self, sensed: Sensed, db: &dyn NavDb, dt_s: f64) {
        let gone_by = Duration::try_from_secs_f64(dt_s).unwrap_or_default();
        self.now = self.now.after(gone_by);
        match self.clock.tick(self.now) {
            Ok(tick) => self.suite.tick_with(sensed, &tick, db, &mut self.stack),
            // No time has gone by: they only look again.
            Err(_) => self.suite.step_with(sensed, 0.0, db, &mut self.stack),
        }
    }

    /// Tells a fuel computer that was never set what is in the tanks, as whoever filled them
    /// did.
    fn fuelled(&mut self, sensed: &Sensed, db: &dyn NavDb) {
        let engine = &sensed.engine;
        let tanks = engine.fuel_left_gal.zip(engine.fuel_right_gal);
        if let (false, Some((left, right))) = (self.suite.engine.fuel_set, tanks) {
            let filled = EngineCommand::FuelRemaining(left + right);
            self.command(Command::Engine(filled), db).ok();
        }
    }

    /// What the data link receives of `readings` at a place and an altitude, feet above the
    /// sea.
    fn receive(
        &mut self,
        readings: &Readings<'_>,
        has_fix: bool,
        height: (LatLon, f64),
        db: &dyn NavDb,
    ) -> Link {
        // The stations have clocks of their own.
        let (place, utc_s) = (height.0, readings.sensors.around.utc.unix_seconds());
        self.ground.look(place, utc_s, db);
        let stations = self.ground.heard(height);
        // Where no station is known to stand, one is taken to be in reach.
        let in_reach = stations.as_ref().is_none_or(|heard| !heard.is_empty());
        let air = readings.ground_weather.filter(|_| in_reach);
        let traffic = readings.traffic.clone();
        Link {
            receiver: data_link::receiver(
                traffic.is_some(),
                has_fix,
                air.is_some(),
                stations.unwrap_or_default(),
            ),
            traffic: traffic
                .map(|heard| data_link::transponding(heard, utc_s, readings.ground_weather)),
            weather: self.data_link.listen(place, utc_s, air, db),
        }
    }

    /// What the primary units say at the step `now` is of.
    fn primary(&mut self, sensors: &sim_avionics_bay::Readings<'_>, db: &dyn NavDb) -> Primary {
        let now = instant(sensors.now);
        let stall_kt = stall_kt(&self.suite.aircraft.speeds, sensors.airframe);
        let Some(units) = &mut self.units else {
            return Primary::default();
        };
        // The simulator says how far its own scenery puts the sea over the ellipsoid, which is
        // nothing where the scenery knows no sea. A receiver goes by its own table.
        let place = &sensors.antenna.position;
        let antenna = Listener {
            geoid_m: egm96_undulation_m(place.lat_rad, place.lon_rad),
            ..sensors.antenna
        };
        let sensors = &sim_avionics_bay::Readings {
            antenna,
            ..*sensors
        };
        let said = units.sense(sensors);
        // A reference that has failed says nothing, and what it said before is not to stand.
        let works = !sensors.attitudes.is_empty();
        let readings = said.readings();
        let utc_s = measured::utc_s(said, now);
        self.told_time = utc_s.map(|utc_s| (now, utc_s)).or(self.told_time);
        let told_time = self.told_time;
        // Before it was ever told, the receiver has the time that it kept with the power off.
        let clock_utc_s = told_time.map_or(sensors.around.utc.unix_seconds(), |(at, utc_s)| {
            utc_s + measured::since_s(at, now)
        });
        Primary {
            attitude: measured::attitude(said, now).filter(|_| works),
            air: measured::air(said, now, stall_kt),
            speaks: measured::speaks(said, now),
            fix: measured::fix(said, now, |at| db.variation_deg(at)),
            utc_s,
            clock_utc_s: Some(clock_utc_s),
            satellites: satellites::told(said, now),
            ages: Ages {
                air_s: measured::age_s(readings.air, now),
                attitude_s: measured::age_s(readings.attitude, now),
                gps_s: measured::age_s(readings.position, now),
                ..ages(sensors)
            },
        }
    }

    /// What the sensors and the receivers give, with that of the `standby`, and what else of it
    /// reaches the units beside the display.
    fn sense(
        &mut self,
        readings: Readings<'_>,
        standby: ToStandby,
        field: Option<&dyn AtmosphereField>,
        db: &dyn NavDb,
        dt_s: f64,
    ) -> (Sensed, Told) {
        let sensors = &readings.sensors;
        let primary = self.primary(sensors, db);
        let (reference, fix, utc_s) = (primary.attitude, primary.fix, primary.utc_s);
        let on_ground = is_on_ground(sensors);
        let (antenna, place) = (sensors.antenna.position, place_of(sensors));
        let height = (place, above_the_sea_ft(&antenna));
        let link = self.receive(&readings, fix.is_some(), height, db);
        let outside = Outside {
            place: height,
            // The stations go by the world's time, whatever the aircraft knows of it.
            utc_s: sensors.around.utc.unix_seconds(),
            field,
            db,
        };
        let tuned = self.tuned();
        let voices = self
            .voice
            .step(&readings.cockpit, (&self.suite, tuned), &outside, dt_s);
        let told = Told {
            standby,
            ..self.told(&readings, voices.talk, &primary, db)
        };
        let (attitude, aligning) = self.alignment.step(reference, dt_s);
        let units = RadioUnits {
            com: voices.faults,
            ..self.other_units(&readings, on_ground, primary.speaks)
        };
        let sensed = Sensed {
            uptime_s: self.uptime_s,
            utc_s,
            air: primary.air,
            attitude,
            aligning,
            gps: fix,
            standby: standby.measured,
            satellites: primary.satellites,
            engine: engine::sense(sensors.airframe, &readings.electrics),
            cabin: cabin::sense(&self.suite.aircraft, &sensors.around, &antenna),
            lights_controller: self.suite.aircraft.fitted.lights_controller,
            gear_down: sensors.airframe.gear_pos_norm >= GEAR_LOCKED,
            navigator: navigator(fix),
            nav: self.receivers.receive(
                tuned.map(|tuned| tuned.listening.nav_khz),
                &sensors.antenna,
                sensors.around,
            ),
            com_receiving: voices.receiving,
            broadcasts: voices.broadcasts,
            com_transmitting: voices.transmitting,
            audio: [None, None],
            data_link: link.receiver,
            units,
            traffic: link.traffic,
            weather: link.weather,
            on_ground,
            marker: self.receivers.marker(&self.suite, &sensors.antenna, dt_s),
            servos: readings.servos,
            light_bus: self.following.displays(),
            devices: readings.cockpit.devices.clone(),
            cockpit_lux: Some(cockpit_lux(sensors)),
            faults: faults(reference.is_none(), utc_s),
            terrain_failed: false,
            display_unpowered: false,
            databases_expired: false,
            demonstration: false,
            ages: primary.ages,
        };
        (sensed, told)
    }
}

/// Whether a wheel of the aircraft bears weight.
fn is_on_ground(sensors: &sim_avionics_bay::Readings<'_>) -> bool {
    sensors.airframe.gear_wow.iter().any(|on| *on)
}

/// What the primary units give.
#[derive(Default)]
struct Primary {
    attitude: Option<Attitude>,
    air: Option<AirData>,
    /// The air data and attitude unit gives anything at all.
    speaks: bool,
    fix: Option<GpsFix>,
    utc_s: Option<f64>,
    /// What the clock of the satellite receiver shows, which has a battery and goes on without a
    /// fix.
    clock_utc_s: Option<f64>,
    /// What the receiver says of those that it knows to be over the horizon.
    satellites: Vec<Satellite>,
    ages: Ages,
}

/// Where its antennas are.
fn place_of(sensors: &sim_avionics_bay::Readings<'_>) -> LatLon {
    let antenna = sensors.antenna.position;
    LatLon::new(antenna.lat_rad.to_degrees(), antenna.lon_rad.to_degrees())
}

/// The light on the panel, lux, from the sky that is drawn around the aircraft: its hour can be
/// another than the one of the flight.
fn cockpit_lux(sensors: &sim_avionics_bay::Readings<'_>) -> f32 {
    on_the_panel_lux(place_of(sensors), sensors.sky.unix_seconds())
}

/// How old what the other units measured is. The radio receivers listen at the step itself.
fn ages(sensors: &sim_avionics_bay::Readings<'_>) -> Ages {
    let since = |at| measured::since_s(instant(at), instant(sensors.now));
    let standby = sensors.standby.first().and_then(Option::as_ref);
    Ages {
        standby_s: standby.map_or(0.0, |given| since(given.timestamp)),
        engine_s: since(sensors.airframe_at),
        // An aircraft with systems moves the servos with them.
        servos_s: since(sensors.signals_at.unwrap_or(sensors.airframe_at)),
        ..Ages::default()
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
