//! The flight deck flying the JSBSim Cessna 172 through its own sensors, its flight
//! controller and its servos. The bounds say that the modes are flown, as a passenger
//! would see it; they are not the tuning's.

use sim_atmosphere::GeoidStandardAtmosphere;
use sim_core::{ControlInputs, SimInstant, TICKS_PER_SECOND, TickSpan};
use sim_devices::{AirDataSample, indicated_airspeed_m_s};
use sim_flight_chain::{
    AttitudeServos, C172_RATE_HZ, C172Board, C172Setup, SharedAir, VehicleId, c172_board,
    c172_sensor_suite,
};
use sim_geo::{Geodetic, UtcTime, ecef_to_geodetic, egm96_undulation_m};
use sim_navaids::{Listener, RunwayInUse};
use sim_rf::{RadarSurface, RfScene, SurfaceKind, SurfacePatch};
use sim_scenery::SceneryError;
use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::c172s;
use sim3x_avionics::command::{Command, Select};
use sim3x_avionics::demo::{FIELD, World};
use sim3x_avionics::earth::{FEET_PER_METRE, LatLon, wrap_180};
use sim3x_avionics::sensed::Yoke;
use sim3x_avionics::suite::afcs::{AfcsKey, ServoCommands};

use crate::{Cockpit, Installation, Readings, StandbyReadings, servo_demand, servos_told};

mod broadcast;
mod course;
mod data_link;
mod distance;
mod failing;
mod localizers;
mod modes;
mod protection;
mod radials;
mod receiver;
mod sensing;
mod shown;
mod silence;
mod standby;
mod voice;
mod which_way;

/// Cycles of the flight controller between two steps of the avionics.
const CYCLES: u64 = 5;
const STEP_S: f64 = CYCLES as f64 / C172_RATE_HZ as f64;
const START_UNIX_S: f64 = 1_783_000_000.0;
const START_FT: f64 = 3_000.0;
const CRUISE_M_S: f64 = 55.0;
/// Seconds the power has been on when a flight begins: long enough to have aligned.
const WARM_S: f64 = 60.0;

/// Level land as high as the sea, over which every station is in plain sight.
struct LevelLand;

impl RadarSurface for LevelLand {
    fn patch(&self, at: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        Ok(Some(SurfacePatch {
            height_m: egm96_undulation_m(at.lat_rad, at.lon_rad),
            kind: SurfaceKind::Land,
        }))
    }
}

/// The world around the antennas: still air over level land.
fn around(air: &GeoidStandardAtmosphere, utc_s: f64) -> RfScene<'_> {
    RfScene {
        air,
        surface: &LevelLand,
        utc: UtcTime::from_unix_seconds(utc_s),
    }
}

/// What is wrong outside the units.
#[derive(Debug, Clone, Copy, Default)]
struct Broken {
    /// Ice covers the static port of the primary unit.
    static_port: bool,
    /// What the pitot tube loses of the airspeed, metres per second.
    pitot_m_s: f64,
}

/// The aeroplane, its flight deck and its pilot.
struct Flown {
    board: C172Board,
    deck: Installation,
    servos: AttitudeServos,
    yoke: Yoke,
    world: World,
    /// What the pilot holds on the controls.
    hands: ControlInputs,
    asked: ServoCommands,
    air: Option<AirDataSample>,
    broken: Broken,
    /// The ground stations broadcast the weather.
    weather: bool,
    cockpit: Cockpit,
    /// How far out the landing gear is, one being fully, if not where the aeroplane has it.
    gear_out: Option<f64>,
    /// The runway a tower nearby lands its traffic on.
    runway: Option<RunwayInUse>,
    elapsed_s: f64,
}

impl Flown {
    /// In trimmed flight at `at` on the true heading `heading_deg`, the avionics up and the
    /// flight controller ready.
    fn at(at: LatLon, heading_deg: f64) -> Self {
        Self::at_height(at, heading_deg, START_FT)
    }

    /// The same `height_ft` above the sea.
    fn at_height(at: LatLon, heading_deg: f64, height_ft: f64) -> Self {
        let air = SharedAir::new(GeoidStandardAtmosphere::new());
        Self::in_air(at, heading_deg, height_ft, air)
    }

    /// The same in the `air`.
    fn in_air(at: LatLon, heading_deg: f64, height_ft: f64, air: SharedAir) -> Self {
        let geoid_m = egm96_undulation_m(at.lat_deg.to_radians(), at.lon_deg.to_radians());
        let height_m = height_ft / FEET_PER_METRE + geoid_m;
        let position = Geodetic::from_degrees(at.lat_deg, at.lon_deg, height_m);
        let setup = C172Setup {
            vehicle: VehicleId::new(1),
            origin: Geodetic {
                height_m: geoid_m,
                ..position
            },
            position,
            heading_rad: heading_deg.to_radians(),
            speed_m_s: CRUISE_M_S,
            utc: UtcTime::from_unix_seconds(START_UNIX_S),
            decimal_year: 2026.5,
            seed: 11,
        };
        let suite = c172_sensor_suite(2026.5, 11);
        let board = c172_board(&setup, &suite, air).unwrap();
        let hands = board.airframe().trim();
        let mut flown = Self {
            board,
            deck: Installation::new(Suite::new(c172s("N12345")), WARM_S),
            servos: AttitudeServos::default(),
            yoke: Yoke::default(),
            world: World::default(),
            hands,
            asked: ServoCommands::default(),
            air: None,
            broken: Broken::default(),
            weather: false,
            cockpit: Cockpit::default(),
            gear_out: None,
            runway: None,
            elapsed_s: 0.0,
        };
        flown.fly(10.0);
        flown
    }

    fn send(&mut self, command: Command) {
        self.deck.suite.command(command, &self.world).unwrap();
    }

    fn press(&mut self, key: AfcsKey) {
        self.send(Command::Afcs(key));
    }

    /// One step of the avionics and the cycles of the flight controller before it.
    fn step(&mut self) {
        self.board.airframe_mut().set_pilot_controls(self.hands);
        let demand = servo_demand(&self.asked, self.yoke);
        self.servos.drive(&mut self.board, &demand, STEP_S);
        for _ in 0..CYCLES {
            self.board.step().unwrap();
            self.air = self.board.last_samples().air_data.or(self.air);
        }
        self.elapsed_s += STEP_S;
        let avionics = self.board.avionics();
        let mut airframe = self.board.airframe().fdm().articulation();
        airframe.gear_pos_norm = self.gear_out.unwrap_or(airframe.gear_pos_norm);
        let broken = self.broken;
        let indicated_m_s = self
            .air
            .and_then(|air| air.differential_pressure_pa)
            .map(indicated_airspeed_m_s);
        let static_pa = self.air.map(|air| air.static_pressure_pa);
        let sky = GeoidStandardAtmosphere::new();
        let readings = Readings {
            utc_s: START_UNIX_S + self.elapsed_s,
            solution: avionics.estimate,
            reference: true,
            fix: true,
            specific_force_m_s2: avionics.specific_force_body_m_s2,
            indicated_m_s: indicated_m_s.map(|m_s| m_s - broken.pitot_m_s),
            static_pa: static_pa.filter(|_| !broken.static_port),
            standby: Some(StandbyReadings {
                motion: self.board.true_state(),
                specific_force_m_s2: avionics.specific_force_body_m_s2,
                indicated_m_s,
                static_pa,
            }),
            outside_air_k: self.air.map(|air| air.static_temperature_k),
            airframe: &airframe,
            antenna: self.antenna(),
            around: around(&sky, START_UNIX_S + self.elapsed_s),
            traffic: Some(Vec::new()),
            ground_weather: self.weather.then_some(&sky),
            servos: servos_told(self.servos.report(&self.board), self.yoke),
            cockpit: self.cockpit.clone(),
        };
        self.asked = self.deck.step(readings, &self.world, STEP_S);
    }

    fn fly(&mut self, seconds: f64) {
        self.watch(seconds, |_| {});
    }

    fn watch(&mut self, seconds: f64, mut each: impl FnMut(&Self)) {
        for _ in 0..(seconds / STEP_S).round() as usize {
            self.step();
            each(self);
        }
    }

    fn position(&self) -> Geodetic {
        ecef_to_geodetic(self.board.true_state().position_ecef)
    }

    /// Its antennas. Only a direction finder, which it has not, would feel how they lie.
    fn antenna(&self) -> Listener {
        let state = self.board.true_state();
        let position = self.position();
        let ticks = (self.elapsed_s * TICKS_PER_SECOND as f64) as u64;
        Listener {
            at: SimInstant::START.advanced(TickSpan::from_ticks(ticks)),
            position,
            velocity_ecef_m_s: state.velocity_ecef,
            geoid_m: egm96_undulation_m(position.lat_rad, position.lon_rad),
            heading_rad: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
            runway: self.runway,
        }
    }

    /// Where the aeroplane truly is.
    fn place(&self) -> LatLon {
        let position = self.position();
        LatLon::new(position.lat_rad.to_degrees(), position.lon_rad.to_degrees())
    }

    /// Its true height above mean sea level, feet.
    fn height_ft(&self) -> f64 {
        let position = self.position();
        let geoid_m = egm96_undulation_m(position.lat_rad, position.lon_rad);
        (position.height_m - geoid_m) * FEET_PER_METRE
    }

    /// Its bank and pitch as the displays show them, degrees.
    fn bank_pitch(&self) -> [f64; 2] {
        let attitude = self.deck.suite.sensed.attitude.unwrap();
        [attitude.roll_deg, attitude.pitch_deg]
    }

    fn heading_deg(&self) -> f64 {
        self.deck
            .suite
            .sensed
            .attitude
            .unwrap()
            .heading_deg
            .unwrap()
    }

    /// The pilot sets the throttle for `kt` indicated, looking at the airspeed tape.
    fn throttle_for(&mut self, kt: f64) {
        const LEVEL: f64 = 0.62;
        const PER_KT: f64 = 0.03;
        let shown = self.deck.suite.sensed.air.unwrap().ias_kt;
        self.hands.throttle = (LEVEL + PER_KT * (kt - shown)).clamp(0.0, 1.0);
    }

    /// Engages the autopilot in level flight, holding the altitude it is at.
    fn engage_level(&mut self) {
        self.send(Command::Select(Select::HeadingToCurrent));
        self.press(AfcsKey::Autopilot);
        self.press(AfcsKey::Heading);
        self.press(AfcsKey::Altitude);
        self.step();
        assert!(self.deck.suite.afcs.engaged, "the autopilot engaged");
    }
}
