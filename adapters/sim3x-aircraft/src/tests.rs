//! The flight deck flying the JSBSim Cessna 172 through its own sensors, its flight
//! controller and its servos. The bounds say that the modes are flown, as a passenger
//! would see it; they are not the tuning's.

use avionics_simulate::Electrics;
use glam::{DQuat, DVec3};
use sim_atmosphere::GeoidStandardAtmosphere;
use sim_avionics_bay::{AirData, Attitude, SatelliteFix, SatelliteReceiver, StandbyReadings};
use sim_core::{
    ControlInputs, SimInstant, SourceValidity, StampedReading, TICKS_PER_SECOND, TickSpan,
};
use sim_devices::{AirDataSample, indicated_airspeed_m_s};
use sim_flight_chain::{
    AttitudeServos, C172_RATE_HZ, C172Board, C172Setup, SharedAir, VehicleId, c172_board,
    c172_sensor_suite,
};
use sim_geo::{Geodetic, LocalFrame, UtcTime, ecef_to_geodetic, egm96_undulation_m};
use sim_gnss::{Bounds, Receiver, SatelliteInView, Stage};
use sim_navaids::{Listener, RunwayInUse};
use sim_rf::{RadarSurface, RfScene, SurfaceKind, SurfacePatch};
use sim_scenery::SceneryError;
use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::c172s;
use sim3x_avionics::command::{Command, Select};
use sim3x_avionics::demo::{FIELD, VARIATION_DEG, World};
use sim3x_avionics::earth::{FEET_PER_METRE, LatLon, wrap_180};
use sim3x_avionics::sensed::Yoke;
use sim3x_avionics::suite::afcs::{AfcsKey, ServoCommands};

use crate::{Cockpit, Installation, Readings, servo_demand, servos_told};

mod broadcast;
mod course;
mod data_link;
mod distance;
mod failing;
mod lights;
mod localizers;
mod modes;
mod navigator;
mod power;
mod protection;
mod radials;
mod receiver;
mod reference;
mod second_radio;
mod sensing;
mod shown;
mod silence;
mod standby;
mod standby_display;
mod trim;
mod units;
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
        emitters: &[],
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
    /// The attitude reference repeats what it measured when it fell silent.
    reference_silent: bool,
    /// The air data computer does.
    air_silent: bool,
    /// The satellite receiver does.
    receiver_silent: bool,
    /// The satellite receiver has no fix.
    no_fix: bool,
    /// How much less pitch the reference of the displays reads than that of the servos, degrees.
    reads_less_deg: f64,
}

/// What the units measure at one step.
struct Measured {
    attitude: Option<StampedReading<Attitude>>,
    air: Option<StampedReading<AirData>>,
    standby: Option<StampedReading<StandbyReadings>>,
    fix: Option<SatelliteFix>,
}

/// How well the satellite receiver knows its place, metres.
const BOUNDS: Bounds = Bounds {
    horizontal_m: 2.0,
    vertical_m: 3.0,
};

const fn valid<T>(at: SimInstant, value: T) -> StampedReading<T> {
    StampedReading::new(value, at, SourceValidity::Valid)
}

/// The impact pressure of an airspeed that is `lost_m_s` less than that of `impact_pa`.
fn losing(impact_pa: f64, lost_m_s: f64) -> f64 {
    let m_s = indicated_airspeed_m_s(impact_pa);
    if m_s <= lost_m_s {
        return 0.0;
    }
    impact_pa * ((m_s - lost_m_s) / m_s).powi(2)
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
    /// The satellite receiver, which tells how far it is with each satellite.
    receiver: Receiver,
    /// What it says of them instead.
    says_of_them: Option<Vec<SatelliteInView>>,
    broken: Broken,
    /// What the aeroplane tells of its buses.
    electrics: Electrics,
    /// The ground stations broadcast the weather.
    weather: bool,
    cockpit: Cockpit,
    /// How far out the landing gear is, one being fully, if not where the aeroplane has it.
    gear_out: Option<f64>,
    /// The wheels bear weight, though the aeroplane flies.
    on_wheels: bool,
    /// The scenery gives its heights over the ellipsoid and knows no sea.
    without_a_sea: bool,
    /// The runway a tower nearby lands its traffic on.
    runway: Option<RunwayInUse>,
    elapsed_s: f64,
    /// The hour the user has chosen for the sky, in place of the flight's own.
    chosen_sky_s: Option<f64>,
    /// The hour at which the weather is held, in place of the flight's own.
    held_hour_s: Option<f64>,
    /// When the units that are silent fell so.
    fell_silent: SimInstant,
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
            receiver: Receiver::default(),
            says_of_them: None,
            broken: Broken::default(),
            electrics: Electrics::default(),
            weather: false,
            cockpit: Cockpit::default(),
            gear_out: None,
            on_wheels: false,
            without_a_sea: false,
            runway: None,
            elapsed_s: 0.0,
            chosen_sky_s: None,
            held_hour_s: None,
            fell_silent: SimInstant::START,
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
        let mut airframe = self.board.airframe().fdm().articulation();
        airframe.gear_pos_norm = self.gear_out.unwrap_or(airframe.gear_pos_norm);
        if self.on_wheels {
            airframe.gear_wow.fill(true);
        }
        let sky = GeoidStandardAtmosphere::new();
        let measured = self.measured();
        let satellites = self.satellites(&sky);
        let receivers = [SatelliteReceiver {
            fix: measured.fix,
            satellites: &satellites,
        }];
        let readings = Readings {
            sensors: sim_avionics_bay::Readings {
                now: self.now(),
                receivers: &receivers,
                attitudes: &[measured.attitude],
                air: &[measured.air],
                standby: &[measured.standby],
                airframe: &airframe,
                airframe_at: self.now(),
                antenna: self.antenna(),
                around: around(
                    &sky,
                    self.held_hour_s.unwrap_or(START_UNIX_S + self.elapsed_s),
                ),
                traffic: &[],
                weather: &sky,
                sky: UtcTime::from_unix_seconds(
                    self.chosen_sky_s.unwrap_or(START_UNIX_S + self.elapsed_s),
                ),
                servos: self.servos.report(&self.board),
                signals: &[],
                signals_at: None,
            },
            traffic: Some(Vec::new()),
            ground_weather: self.weather.then_some(&sky),
            servos: servos_told(self.servos.report(&self.board), self.yoke),
            cockpit: self.cockpit.clone(),
            electrics: self.electrics,
        };
        self.asked = self.deck.step(readings, &self.world, STEP_S);
    }

    /// The satellites as the receiver has them now. One that is silent tells of none, and one
    /// without a fix uses none.
    fn satellites(&mut self, sky: &GeoidStandardAtmosphere) -> Vec<SatelliteInView> {
        let state = self.board.true_state();
        let position = ecef_to_geodetic(state.position_ecef);
        let back = state.attitude * DVec3::NEG_Z;
        let scene = around(sky, START_UNIX_S + self.elapsed_s);
        self.receiver
            .advance(self.now(), &position, back, scene)
            .unwrap();
        if let Some(told) = &self.says_of_them {
            return told.clone();
        }
        let mut in_view = self.receiver.in_view().to_vec();
        if self.broken.receiver_silent {
            in_view.clear();
        }
        for one in in_view.iter_mut().filter(|_| self.broken.no_fix) {
            one.corrected = false;
            if one.stage == Stage::Used {
                one.stage = Stage::Ready;
            }
        }
        in_view
    }

    /// What the units of the aeroplane measure now, with what is broken outside them.
    fn measured(&self) -> Measured {
        let avionics = self.board.avionics();
        let force = avionics.specific_force_body_m_s2;
        let stamped = |silent: bool| if silent { self.fell_silent } else { self.now() };
        let ports = self.air.map(|air| AirData {
            static_pa: Some(air.static_pressure_pa),
            impact_pa: air.differential_pressure_pa,
            temperature_k: Some(air.static_temperature_k),
        });
        let broken = self.broken;
        let primary = ports.map(|ports| AirData {
            static_pa: ports.static_pa.filter(|_| !broken.static_port),
            impact_pa: ports
                .impact_pa
                .map(|impact_pa| losing(impact_pa, broken.pitot_m_s)),
            ..ports
        });
        let estimate = avionics.estimate;
        Measured {
            attitude: estimate.map(|state| {
                let less = DQuat::from_rotation_y(-broken.reads_less_deg.to_radians());
                let attitude = Attitude {
                    body_to_level: crate::standby::to_level(&state, VARIATION_DEG) * less,
                    rates_body_rad_s: state.angular_rate_body,
                    specific_force_m_s2: force,
                };
                valid(stamped(broken.reference_silent), attitude)
            }),
            air: primary.map(|air| valid(stamped(broken.air_silent), air)),
            standby: Some(valid(
                self.now(),
                StandbyReadings {
                    motion: self.board.true_state(),
                    specific_force_m_s2: force,
                    air: ports,
                },
            )),
            fix: estimate.filter(|_| !broken.no_fix).map(|state| {
                let position = ecef_to_geodetic(state.position_ecef);
                let frame = LocalFrame::at(&position);
                SatelliteFix {
                    at: stamped(broken.receiver_silent),
                    utc: UtcTime::from_unix_seconds(START_UNIX_S + self.elapsed_s),
                    position,
                    velocity_ned_m_s: frame.ecef_to_ned_vector(state.velocity_ecef),
                    accuracy: BOUNDS,
                    protection: Some(BOUNDS),
                    corrected: true,
                    height_held: false,
                }
            }),
        }
    }

    /// The instant of the last step.
    fn now(&self) -> SimInstant {
        let ticks = (self.elapsed_s * TICKS_PER_SECOND as f64) as u64;
        SimInstant::START.advanced(TickSpan::from_ticks(ticks))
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
        Listener {
            at: self.now(),
            position,
            velocity_ecef_m_s: state.velocity_ecef,
            geoid_m: if self.without_a_sea {
                0.0
            } else {
                egm96_undulation_m(position.lat_rad, position.lon_rad)
            },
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
        assert!(self.deck.suite.afcs.is_engaged(), "the autopilot engaged");
    }
}
