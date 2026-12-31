//! Real Flightbag AIRAC 2613 (`~/Library/Application Support/Simulate/navdata/`) end-to-end
//! flight and manual-state verification suite.
//!
//! Automatically runs when the local AIRAC 2613 directory is present; skips cleanly in CI.

use std::path::PathBuf;
use std::sync::OnceLock;

use sim3x_avionics::command::{Command, NavCommand, RadioCommand, TunerId};
use sim3x_avionics::demo::Flier;
use sim3x_avionics::earth::{FEET_PER_NM, LatLon, wrap_360};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::{
    Ages, AirData, Attitude, DataLink, EngineSensors, GpsFix, NavGuidance, NavSignal,
    ReceiverState, Sensed, Standby,
};
use sim3x_avionics::suite::Suite;
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::fms::{PlanCommand, PlanSource};
use sim3x_avionics::suite::nav::NavSource;
use sim3x_navdata::Sim3xNavDb;

mod airac_2613_e2e {
    mod direct_and_hold;
    mod manual_states;
    mod nav_db;
    mod procedures;
}

const STEP_S: f64 = 0.05;

fn navdata_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let path = PathBuf::from(home).join("Library/Application Support/Simulate/navdata");
    path.is_dir().then_some(path)
}

fn db() -> Option<&'static Sim3xNavDb> {
    static DB: OnceLock<Option<Sim3xNavDb>> = OnceLock::new();
    DB.get_or_init(|| {
        let dir = navdata_dir()?;
        Some(Sim3xNavDb::open(&[dir]))
    })
    .as_ref()
}

/// Minimal synthetic localizer/glideslope or VOR emitter bound to a real airport/navaid.
#[derive(Clone)]
struct RadioBeacon {
    khz: u32,
    ident: String,
    kind: BeaconKind,
}

#[derive(Clone)]
enum BeaconKind {
    Localizer {
        threshold: LatLon,
        threshold_ft: f64,
        course_true_deg: f64,
        variation_deg: f64,
        gs_deg: Option<f64>,
    },
    Vor {
        at: LatLon,
        variation_deg: f64,
    },
}

/// Closed-loop kinematic aircraft driving the real `Suite` + `Sim3xNavDb` + `Afcs` servos.
struct Rig<'a> {
    db: &'a Sim3xNavDb,
    suite: Suite,
    at: LatLon,
    altitude_ft: f64,
    heading_true_deg: f64,
    tas_kt: f64,
    roll_deg: f64,
    pitch_deg: f64,
    vs_fpm: f64,
    uptime_s: f64,
    utc_s: f64,
    beacons: Vec<RadioBeacon>,
    servos: sim3x_avionics::sensed::Servos,
    standby_ok: bool,
    ahrs_failed: bool,
}

impl<'a> Rig<'a> {
    fn new(db: &'a Sim3xNavDb, at: LatLon, altitude_ft: f64, heading_true_deg: f64) -> Self {
        let touring = Flier::touring();
        let mut suite = touring.suite;
        suite
            .command(
                Command::Plan(PlanCommand::Source(PlanSource::Navigator)),
                db,
            )
            .ok();
        suite.command(Command::Plan(PlanCommand::Clear), db).ok();
        let mut rig = Self {
            db,
            suite,
            at,
            altitude_ft,
            heading_true_deg: wrap_360(heading_true_deg),
            tas_kt: 110.0,
            roll_deg: 0.0,
            pitch_deg: 2.0,
            vs_fpm: 0.0,
            uptime_s: 0.0,
            // 2026-12-30T18:00:00Z — inside AIRAC 2613 (2026-12-24..2027-01-21)
            utc_s: 1_798_653_600.0,
            beacons: Vec::new(),
            servos: touring.servos,
            standby_ok: true,
            ahrs_failed: false,
        };
        rig.fly(0.5);
        rig
    }

    fn variation_deg(&self) -> f64 {
        self.db.variation_deg(self.at)
    }

    fn heading_mag_deg(&self) -> f64 {
        wrap_360(self.heading_true_deg - self.variation_deg())
    }

    fn engage_ap_nav_alt(&mut self) {
        for key in [AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude] {
            self.suite.command(Command::Afcs(key), self.db).ok();
        }
    }

    fn send(&mut self, cmd: Command) {
        let res = self.suite.command(cmd, self.db);
        assert!(res.is_ok(), "command refused: {res:?}");
    }

    fn plan_cmd(&mut self, cmd: PlanCommand) {
        self.send(Command::Plan(cmd));
    }

    fn active_ident(&self) -> Option<&str> {
        self.suite
            .fms
            .leg
            .as_ref()
            .and_then(|l| l.to.ends_at())
            .map(|p| p.ident.as_str())
    }

    fn is_holding(&self) -> bool {
        self.suite
            .fms
            .hold_outbound(self.sensed().gps.as_ref())
            .is_some()
    }

    fn set_source(&mut self, source: NavSource) {
        self.send(Command::Nav(NavCommand::Source(source)));
    }

    fn tune_nav1(&mut self, khz: u32) {
        self.send(Command::Radio(RadioCommand::Active(TunerId::Nav(0), khz)));
    }

    fn receive(&self, receiver: usize) -> Option<NavSignal> {
        let khz = self.suite.radios.nav.get(receiver)?.active_khz;
        let beacon = self.beacons.iter().find(|b| b.khz == khz)?;
        let guidance = match &beacon.kind {
            BeaconKind::Localizer {
                threshold,
                threshold_ft,
                course_true_deg,
                variation_deg,
                gs_deg,
            } => {
                let antenna = threshold.moved(*course_true_deg, 1.5);
                let place = self.at.about(antenna, *course_true_deg);
                let right_deg = place
                    .across_nm
                    .atan2((-place.along_nm).max(0.05))
                    .to_degrees();
                let out_nm = self.at.distance_nm(*threshold).max(0.05);
                let up_deg = gs_deg.map(|gs| {
                    let elev_deg = ((self.altitude_ft - threshold_ft - 50.0)
                        / (out_nm * FEET_PER_NM))
                        .atan()
                        .to_degrees();
                    gs - elev_deg
                });
                NavGuidance::Localizer {
                    course_deg: wrap_360(*course_true_deg - *variation_deg),
                    right_deg,
                    up_deg,
                }
            }
            BeaconKind::Vor { at, variation_deg } => NavGuidance::Vor {
                radial_deg: wrap_360(at.course_deg(self.at) - *variation_deg),
            },
        };
        Some(NavSignal {
            khz,
            ident: beacon.ident.clone(),
            guidance,
            dme_nm: None,
        })
    }

    fn sensed(&self) -> Sensed {
        let air = AirData {
            ias_kt: self.tas_kt,
            pressure_alt_ft: self.altitude_ft,
            vs_fpm: self.vs_fpm,
            oat_c: Some(15.0 - 0.002 * self.altitude_ft),
            aoa: Some(0.3),
        };
        let attitude = (!self.ahrs_failed).then_some(Attitude {
            roll_deg: self.roll_deg,
            pitch_deg: self.pitch_deg,
            heading_deg: Some(self.heading_mag_deg()),
            heading_doubtful: false,
            turn_rate_dps: self.turn_rate(),
            lateral_g: 0.0,
            normal_g: 1.0 / self.roll_deg.to_radians().cos().max(0.2),
        });
        let fix = GpsFix {
            at: self.at,
            track_deg: self.heading_true_deg,
            ground_speed_kt: self.tas_kt,
            altitude_ft: Some(self.altitude_ft),
            vertical_fpm: Some(self.vs_fpm),
            accuracy_ft: 10.0,
            height_accuracy_ft: None,
            augmented: true,
            integrity_lost: false,
        };
        let mut sensed = Sensed {
            uptime_s: self.uptime_s,
            utc_s: Some(self.utc_s),
            air: Some(air),
            attitude,
            gps: Some(fix),
            nav: [self.receive(0), self.receive(1)],
            engine: EngineSensors::default(),
            data_link: DataLink {
                state: ReceiverState::Operating,
                ..DataLink::default()
            },
            traffic: Some(Vec::new()),
            servos: self.servos,
            ages: Ages::default(),
            ..Sensed::default()
        };
        sensed.navigator.fix = Some(fix);
        sensed.standby = self.standby_ok.then_some(Standby {
            air: Some(air),
            attitude: Some(Attitude {
                roll_deg: self.roll_deg,
                pitch_deg: self.pitch_deg,
                heading_deg: Some(self.heading_mag_deg()),
                heading_doubtful: false,
                turn_rate_dps: self.turn_rate(),
                lateral_g: 0.0,
                normal_g: 1.0 / self.roll_deg.to_radians().cos().max(0.2),
            }),
            baro_inhg: None,
            bugs: None,
        });
        sensed
    }

    fn turn_rate(&self) -> f64 {
        1_091.0 * self.roll_deg.to_radians().tan() / self.tas_kt.max(40.0)
    }

    fn step(&mut self) {
        self.uptime_s += STEP_S;
        self.utc_s += STEP_S;
        let sensed = self.sensed();
        self.suite.step(sensed, STEP_S, self.db);
        let asked = self.suite.afcs.servo_commands().follow;
        let [roll, pitch] = match asked {
            Some(cmd) => [
                cmd.roll_deg.clamp(-30.0, 30.0),
                cmd.pitch_deg.clamp(-15.0, 20.0),
            ],
            None => [self.roll_deg, self.pitch_deg],
        };
        let parts = 4;
        let dt = STEP_S / f64::from(parts);
        for _ in 0..parts {
            self.roll_deg += (roll - self.roll_deg) * dt / 0.5;
            self.pitch_deg += (pitch - self.pitch_deg) * dt / 0.5;
            let incidence = 3.0 * (105.0 / self.tas_kt.max(50.0)).powf(2.0) - 1.0;
            let climb = (self.pitch_deg - incidence).to_radians();
            let wanted = self.tas_kt * climb.sin() * FEET_PER_NM / 60.0;
            self.vs_fpm += (wanted - self.vs_fpm) * dt / 0.6;
            self.altitude_ft += self.vs_fpm / 60.0 * dt;
            self.heading_true_deg = wrap_360(self.heading_true_deg + self.turn_rate() * dt);
            let nm = self.tas_kt * dt / 3_600.0;
            self.at = self.at.moved(self.heading_true_deg, nm);
        }
    }

    fn fly(&mut self, seconds: f64) {
        let steps = (seconds / STEP_S).round() as u32;
        for _ in 0..steps {
            self.step();
        }
    }

    fn fly_until(&mut self, seconds: f64, mut done: impl FnMut(&Self) -> bool) -> bool {
        let steps = (seconds / STEP_S).round() as u32;
        for _ in 0..steps {
            if done(self) {
                return true;
            }
            self.step();
        }
        done(self)
    }
}
