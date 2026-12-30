//! The host beside a stand-in for X-Plane, over the sockets they really have.

mod broken_off;
mod flown;
mod held_up;
mod pushed;

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use sim_glass_link::Station;
use sim3x_avionics::Suite;
use sim3x_avionics::command::{Command, RadioCommand, Select, TunerId};
use sim3x_avionics::earth::wrap_180;
use sim3x_avionics::sensed::Yoke;
use sim3x_avionics::suite::afcs::{AfcsKey, Vertical};
use sim3x_beside::Terrain;
use sim3x_panel::{CrewAction, PROTOCOL, Received};
use tempfile::TempDir;

use super::*;
use crate::stand_in::{BUTTONS, OVERRIDE, PITCH, ROLL, SETTING_2, StandIn, TRIM};

/// The time between two frames of X-Plane.
const FRAME_S: f64 = 0.04;
/// Longer than anything takes, even on a busy computer.
const PATIENCE: Duration = Duration::from_secs(20);
/// The servos test themselves for a while after the power comes on.
const TEST_S: f64 = 11.0;

/// X-Plane, the host and a crew at a device, on a clock of their own: a busy computer makes
/// the test slower and nothing else.
struct Together {
    host: Option<Host>,
    xplane: StandIn,
    station: Station<Received, CrewAction>,
    now: Instant,
    arguments: Arguments,
    _folder: TempDir,
}

impl Together {
    /// X-Plane runs, and the host has just been started.
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let xplane = StandIn::start();
        let any = "127.0.0.1:0".parse().unwrap();
        let arguments = Arguments {
            xplane: xplane.address(),
            // Nobody is there, and a plugin that runs on this computer is not asked.
            air: "127.0.0.1:9".parse().unwrap(),
            panel: any,
            folder: Some(folder.path().join("unit")),
            navdata: vec![folder.path().join("no data")],
            terrain: Terrain {
                offline: true,
                ..Terrain::default()
            },
            failures: Vec::new(),
        };
        let (host, station) = opened(&arguments);
        Self {
            host: Some(host),
            xplane,
            station,
            now: Instant::now(),
            arguments,
            _folder: folder,
        }
    }

    /// The same after the servos' test, with the autopilot holding heading and altitude.
    fn engaged() -> Self {
        let mut together = Self::new();
        together.listen();
        together.fly(TEST_S);
        for command in [
            Command::Select(Select::HeadingToCurrent),
            Command::Afcs(AfcsKey::Autopilot),
            Command::Afcs(AfcsKey::Heading),
            Command::Afcs(AfcsKey::Altitude),
        ] {
            together.press(command);
        }
        together.until(5, |suite| suite.afcs.vertical() == Some(Vertical::Altitude));
        together.fly(1.0);
        assert_eq!(together.xplane.get(OVERRIDE), 1.0);
        together
    }

    /// The device calls the host again, as a tablet does whose link has ended.
    fn call_again(&mut self) {
        let address = self.host().panel_address();
        self.station = calling(address);
    }

    /// Starts the host again.
    fn start_host(&mut self) {
        let (host, station) = opened(&self.arguments);
        self.host = Some(host);
        self.station = station;
    }

    fn host(&mut self) -> &mut Host {
        self.host.as_mut().unwrap()
    }

    fn suite(&mut self) -> &Suite {
        self.host().suite()
    }

    /// One turn of the host's loop, with X-Plane's clock where it is, which takes what came.
    fn turn(&mut self) -> Stepped {
        self.xplane.send();
        let now = self.now;
        let stepped = self.host().step_blocking(now).unwrap();
        self.xplane.take();
        stepped
    }

    /// One turn while nothing comes from X-Plane, which takes what came.
    fn turn_alone(&mut self) {
        let now = self.now;
        assert_eq!(self.host().step_blocking(now).unwrap(), Stepped::Alone);
        self.xplane.take();
    }

    /// Lets a tenth of a second go by in which X-Plane draws no frame.
    fn stand_still(&mut self) {
        self.now += Duration::from_millis(100);
        self.turn_alone();
    }

    /// Whether the device is shown avionics now, within `patience`, while no time goes by for them.
    fn is_shown_within(&mut self, patience: Duration) -> bool {
        // What was sent before is of no interest.
        while self
            .station
            .latest_blocking(Duration::from_millis(100))
            .is_some()
        {}
        let began = Instant::now();
        while began.elapsed() < patience {
            if self.station.ended().is_some() {
                self.call_again();
            }
            self.turn_alone();
            let shown = self.station.latest_blocking(Duration::from_millis(40));
            if shown.is_some() {
                return true;
            }
        }
        false
    }

    /// Turns until the avionics hear X-Plane.
    fn listen(&mut self) {
        let began = Instant::now();
        while began.elapsed() < PATIENCE {
            if self.turn() != Stepped::Alone {
                return;
            }
            self.now += Duration::from_millis(100);
        }
        panic!("X-Plane was never heard")
    }

    /// Flies, a frame at a time, each of which the host takes.
    fn fly(&mut self, seconds: f64) {
        for _ in 0..(seconds / FRAME_S).round() as u32 {
            self.xplane.fly(FRAME_S);
            self.now += Duration::from_secs_f64(FRAME_S);
            self.xplane.send();
            let began = Instant::now();
            let now = self.now;
            while self.host().step_blocking(now).unwrap() == Stepped::Alone {
                assert!(began.elapsed() < PATIENCE, "the record never came");
            }
            self.xplane.take();
        }
    }

    /// Flies for at most `seconds` until the avionics are `as_wanted`.
    fn until(&mut self, seconds: u32, as_wanted: impl Fn(&Suite) -> bool) {
        for _ in 0..seconds {
            self.fly(1.0);
            if as_wanted(self.suite()) {
                return;
            }
        }
        panic!("that never was: {:#?}", self.suite().afcs)
    }

    /// The crew does `actions` at the device, and the host has them when this returns. The
    /// flight stands still meanwhile, or it would depend on the computer how far it went. Behind
    /// them comes one that shows when it is there: the passengers' intercom is of no interest
    /// here.
    fn act(&mut self, actions: &[CrewAction]) {
        let volume = |suite: &Suite| suite.radios.audio.intercom_volume[2];
        let other = if volume(self.suite()) == 0.25 {
            0.75
        } else {
            0.25
        };
        let last = CrewAction::Command(Command::Radio(RadioCommand::Intercom(2, other)));
        let began = Instant::now();
        let (mut said, mut is_new) = (false, false);
        while volume(self.suite()) != other {
            assert!(began.elapsed() < PATIENCE, "the host never heard the crew");
            if self.station.ended().is_some() {
                // The crew does it again, unless the avionics now shown have it already.
                self.call_again();
                said = false;
                is_new = true;
            }
            if is_new {
                is_new = self
                    .station
                    .latest_blocking(Duration::from_millis(40))
                    .is_none();
            } else if !said {
                let mut all = actions.iter().chain([&last]);
                said = all.all(|action| self.station.send(action).is_ok());
            }
            let now = self.now;
            self.host().step_blocking(now).unwrap();
        }
    }

    fn press(&mut self, command: Command) {
        self.act(&[CrewAction::Command(command)]);
    }

    /// Holds the disconnect button on the yoke, and flies the frame in which that takes the
    /// autopilot off. X-Plane tells of the servos one frame longer.
    fn disconnect(&mut self) {
        let held = Yoke {
            disconnect: true,
            trim: 0,
        };
        self.act(&[CrewAction::Hold(held)]);
        self.fly(FRAME_S);
        assert!(!self.suite().afcs.is_engaged(), "the button did not work");
    }

    /// X-Plane's servos: whether they are let, and what they hold.
    fn servos(&self) -> [f32; 3] {
        [OVERRIDE, ROLL, PITCH].map(|path| self.xplane.get(path))
    }
}

fn opened(arguments: &Arguments) -> (Host, Station<Received, CrewAction>) {
    let host = Host::open_blocking(arguments).unwrap();
    let station = calling(host.panel_address());
    (host, station)
}

/// A device that calls the host at `address` until it answers, as a real one does: on a busy
/// computer the first call may be given up before that.
fn calling(address: SocketAddr) -> Station<Received, CrewAction> {
    let began = Instant::now();
    loop {
        match Station::connect_blocking(address, PROTOCOL, PATIENCE) {
            Err(_) if began.elapsed() < PATIENCE => {}
            answered => return answered.unwrap(),
        }
    }
}
