//! The flight deck beside the real simulator, with a light aircraft already in the air in
//! it, flying level some 3,000 feet or more above the ground:
//!
//! `cargo test -p sim3x-msfs-host live -- --ignored --nocapture`
//!
//! It takes about nine minutes, with full throttle, and flies the aircraft. `SIM3X_LIVE` names a folder for the
//! record of the flight, and `SIMCONNECT` the simulator's address where it is another than
//! usual.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use sim3x_avionics::command::Select;
use sim3x_avionics::earth::wrap_180;
use tracing::{error, info};

use super::*;

/// The time between two lines of the record, seconds.
const EVERY_S: f64 = 0.2;

struct Flight {
    host: Host,
    station: Station<Received, CrewAction>,
    began: Instant,
    /// The record of the flight, as text with commas.
    record: String,
    written_s: f64,
    /// How long the host stands still every three seconds, as in a stutter.
    stutter: Duration,
    stutters_at: Instant,
    /// The aircraft is no longer flown: it banks or pitches far, or is slow.
    lost: bool,
    /// Frames heard, and those in which the controls were moved.
    frames: [u32; 2],
}

impl Flight {
    fn begin(folder: &Path) -> Self {
        let mut arguments = Arguments {
            panel: "127.0.0.1:0".parse().unwrap(),
            folder: Some(folder.join("unit")),
            navdata: vec![folder.join("no data")],
            terrain: Terrain {
                offline: true,
                ..Terrain::default()
            },
            ..Arguments::default()
        };
        if let Ok(address) = std::env::var("SIMCONNECT") {
            arguments.simconnect = address.parse().unwrap();
        }
        let host = Host::open_blocking(&arguments).unwrap();
        let station = Station::connect_blocking(host.panel_address(), PROTOCOL, PATIENCE).unwrap();
        Self {
            host,
            station,
            began: Instant::now(),
            record: "s,heading,roll,pitch,ias,altitude,vs,turn,lateral_g,engaged,phase\n".into(),
            written_s: f64::NEG_INFINITY,
            stutter: Duration::ZERO,
            stutters_at: Instant::now(),
            lost: false,
            frames: [0; 2],
        }
    }

    fn suite(&self) -> &Suite {
        self.host.suite()
    }

    fn press(&self, command: Command) {
        self.station.send(&CrewAction::Command(command)).unwrap();
    }

    /// Runs for at most `seconds`, until `done`. Tells whether it was.
    fn run(&mut self, phase: &str, seconds: f64, done: impl Fn(&Suite) -> bool) -> bool {
        let until = Instant::now() + Duration::from_secs_f64(seconds);
        while Instant::now() < until && !self.lost {
            if self.stutters_at.elapsed() > Duration::from_secs(3) {
                self.stutters_at = Instant::now();
                std::thread::sleep(self.stutter);
            }
            let stepped = self.host.step_blocking(Instant::now()).unwrap();
            let heard = u32::from(stepped != Stepped::Alone);
            let moved = u32::from(stepped == Stepped::Moved);
            self.frames = [self.frames[0] + heard, self.frames[1] + moved];
            // What the device is shown is taken, so that the link does not fill up.
            drop(self.station.latest_blocking(Duration::ZERO));
            self.write(phase);
            if done(self.suite()) {
                return true;
            }
        }
        false
    }

    fn write(&mut self, phase: &str) {
        let at_s = self.began.elapsed().as_secs_f64();
        if at_s - self.written_s < EVERY_S {
            return;
        }
        let sensed = &self.host.suite().sensed;
        let (Some(attitude), Some(air)) = (sensed.attitude, sensed.air) else {
            return;
        };
        self.written_s = at_s;
        let far = attitude.roll_deg.abs() > 45.0 || attitude.pitch_deg.abs() > 20.0;
        self.lost |= self.host.suite().afcs.is_engaged() && (far || air.ias_kt < 75.0);
        writeln!(
            self.record,
            "{at_s:.2},{:.2},{:.2},{:.2},{:.1},{:.1},{:.0},{:.2},{:.3},{},{phase}",
            attitude.heading_deg.unwrap_or(f64::NAN),
            attitude.roll_deg,
            attitude.pitch_deg,
            air.ias_kt,
            air.pressure_alt_ft,
            air.vs_fpm,
            attitude.turn_rate_dps,
            attitude.lateral_g,
            self.host.suite().afcs.is_engaged(),
        )
        .unwrap();
    }

    /// The largest errors in heading and altitude over `seconds`.
    fn hold(&mut self, phase: &str, seconds: f64, heading_deg: f64, altitude_ft: f64) -> [f64; 2] {
        let mut worst = [0.0_f64; 2];
        let began = Instant::now();
        while began.elapsed().as_secs_f64() < seconds && !self.lost {
            self.run(phase, 0.2, |_| false);
            let off_deg = wrap_180(heading(self.suite()) - heading_deg).abs();
            let off_ft = (altitude(self.suite()) - altitude_ft).abs();
            worst = [worst[0].max(off_deg), worst[1].max(off_ft)];
        }
        let [deg, ft] = worst;
        info!("{phase}: at most {deg:.1} degrees and {ft:.0} feet off in {seconds} s");
        worst
    }
}

fn heading(suite: &Suite) -> f64 {
    let attitude = suite.sensed.attitude.expect("an attitude");
    attitude.heading_deg.expect("a heading")
}

fn altitude(suite: &Suite) -> f64 {
    suite.flight.altitude_ft.expect("an altitude")
}

#[test]
#[ignore = "flies the aircraft in a simulator that is running"]
fn the_deck_flies_the_simulators_aircraft() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    let kept = tempfile::tempdir().unwrap();
    let folder = std::env::var_os("SIM3X_LIVE").map_or(kept.path().into(), PathBuf::from);
    std::fs::create_dir_all(&folder).unwrap();
    let mut flight = Flight::begin(&folder);
    let flying = |suite: &Suite| suite.sensed.attitude.is_some() && !suite.sensed.on_ground;
    let found = flight.run("wait", 120.0, flying);
    assert!(found, "no aircraft is in the air in the simulator");
    let failed = checks(&mut flight);
    let record = folder.join("live.csv");
    std::fs::write(&record, &flight.record).unwrap();
    info!("the record is {}", record.display());
    flight.host.run_blocking(&AtomicBool::new(true)).unwrap();
    assert!(failed.is_empty(), "{failed:?}");
}

/// Climbs or descends to `to_ft` with the vertical speed `clicks` ask for, and tells how far
/// off it is there over a minute.
fn level_change(
    flight: &mut Flight,
    phase: &str,
    clicks: i32,
    to_ft: f64,
    heading_deg: f64,
) -> f64 {
    flight.press(Command::Select(Select::Altitude(to_ft)));
    flight.press(Command::Afcs(AfcsKey::VerticalSpeed));
    flight.press(Command::Afcs(AfcsKey::Wheel(clicks)));
    flight.run(phase, 120.0, |suite| (altitude(suite) - to_ft).abs() < 20.0);
    flight.run("level", 15.0, |_| false);
    let [_, off_ft] = flight.hold("levelled", 60.0, heading_deg, to_ft);
    off_ft
}

/// Flies, and tells what did not go as it should.
fn checks(flight: &mut Flight) -> Vec<&'static str> {
    let mut failed = Vec::new();
    let mut check = |what: &'static str, is: bool| {
        if is {
            info!("ok: {what}");
        } else {
            error!("not so: {what}");
            failed.push(what);
        }
    };
    flight.run("settle", 12.0, |_| false);
    let begun_deg = heading(flight.suite()).round();
    for command in [
        Command::Select(Select::Heading(begun_deg)),
        Command::Afcs(AfcsKey::Autopilot),
        Command::Afcs(AfcsKey::Heading),
        Command::Afcs(AfcsKey::Altitude),
    ] {
        flight.press(command);
    }
    let engaged = flight.run("engage", 5.0, |suite| suite.afcs.is_engaged());
    check("the autopilot engages", engaged);
    flight.run("settle", 20.0, |_| false);
    let held_ft = altitude(flight.suite());
    let [off_deg, off_ft] = flight.hold("hold", 60.0, begun_deg, held_ft);
    check("it holds the heading within 3 degrees", off_deg < 3.0);
    check("it holds the altitude within 50 feet", off_ft < 50.0);

    let turned_deg = (begun_deg + 60.0).rem_euclid(360.0);
    flight.press(Command::Select(Select::Heading(turned_deg)));
    flight.run("turn", 60.0, |suite| {
        wrap_180(heading(suite) - turned_deg).abs() < 1.0
    });
    let [off_deg, _] = flight.hold("turned", 60.0, turned_deg, held_ft);
    check("it turns 60 degrees and stays there", off_deg < 3.0);

    let above_ft = (held_ft / 100.0).round() * 100.0 + 500.0;
    let off_ft = level_change(flight, "climb", 4, above_ft, turned_deg);
    check("it climbs 500 feet and levels off", off_ft < 50.0);
    let off_ft = level_change(flight, "descend", -5, above_ft - 500.0, turned_deg);
    check("it descends 500 feet and levels off", off_ft < 50.0);

    flight.stutter = Duration::from_millis(500);
    let [off_deg, off_ft] = flight.hold("stutter", 60.0, turned_deg, above_ft - 500.0);
    flight.stutter = Duration::ZERO;
    check("it holds through stutters", off_deg < 3.0 && off_ft < 50.0);
    check("the aircraft is flown all the time", !flight.lost);
    flight.lost = false;

    flight.press(Command::Afcs(AfcsKey::Disconnect));
    let off = flight.run("release", 5.0, |suite| !suite.afcs.is_engaged());
    let moved = flight.frames[1];
    flight.run("released", 3.0, |_| false);
    let [heard, moved_since] = flight.frames;
    check("it lets go of the controls", off && moved_since == moved);
    info!("{heard} frames came, and the controls were moved in {moved_since}");
    failed
}
