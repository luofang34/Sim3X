//! The host between a stand-in for the simulator and a device whose crew works the panel,
//! over the sockets they really have.

mod broken_off;
mod flown;
mod live;
mod own_key;
mod pushed;

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use sim_glass_link::Station;
use sim3x_avionics::Suite;
use sim3x_avionics::command::{Command, RadioCommand};
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::updates::DatabaseSlot;
use sim3x_beside::Terrain;
use sim3x_panel::{CrewAction, PROTOCOL, Received};
use tempfile::TempDir;

use super::*;
use crate::stand_in::{PATIENCE, StandIn};

/// The avionics take a simulator that is silent for one that has failed before this.
const TOLD: Duration = Duration::from_secs(25);
/// The time between two frames.
const FRAME_S: f64 = 0.04;

/// The simulator, the host and a device, on a clock of their own: a busy computer makes the
/// test slower and nothing else.
struct Together {
    host: Host,
    msfs: StandIn,
    station: Station<Received, CrewAction>,
    now: Instant,
    _folder: TempDir,
}

impl Together {
    fn new() -> Self {
        let msfs = StandIn::start();
        let folder = tempfile::tempdir().unwrap();
        let arguments = Arguments {
            simconnect: msfs.address(),
            panel: "127.0.0.1:0".parse().unwrap(),
            folder: Some(folder.path().join("unit")),
            navdata: vec![folder.path().join("no data")],
            terrain: Terrain {
                offline: true,
                ..Terrain::default()
            },
            failures: Vec::new(),
        };
        let host = Host::open_blocking(&arguments).unwrap();
        let station = calling(host.panel_address());
        let mut together = Self {
            host,
            msfs,
            station,
            now: Instant::now(),
            _folder: folder,
        };
        together.connect();
        together
    }

    /// Flies until the autopilot is engaged and moves the controls. The press may come after
    /// the last frame of a second, and then nothing has moved yet.
    fn with_the_autopilot() -> Self {
        let mut together = Self::new();
        together.fly(10.0);
        together.press(Command::Afcs(AfcsKey::Autopilot));
        together.until(5, |suite| suite.afcs.is_engaged());
        let moved = (0..5).any(|_| together.frame() == Stepped::Moved);
        assert!(moved, "the servos never moved");
        together
    }

    /// Has the host find the simulator, while no time goes by for the avionics.
    fn connect(&mut self) {
        let began = Instant::now();
        while !self.msfs.is_asked() {
            assert!(began.elapsed() < PATIENCE, "the host never called");
            self.host.step_blocking(self.now).unwrap();
            self.msfs.attend();
        }
    }

    /// The device calls the host again, as a tablet does whose link has ended.
    fn call_again(&mut self) {
        let address = self.host.panel_address();
        self.station = calling(address);
    }

    /// Lets `seconds` go by in which no frame comes.
    fn wait(&mut self, seconds: f64) {
        let until = self.now + Duration::from_secs_f64(seconds);
        while self.now < until {
            self.now += Duration::from_millis(250);
            assert_eq!(self.host.step_blocking(self.now).unwrap(), Stepped::Alone);
            self.msfs.attend();
        }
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
            self.host.step_blocking(self.now).unwrap();
            let shown = self.station.latest_blocking(Duration::from_millis(40));
            if shown.is_some() {
                return true;
            }
        }
        false
    }

    /// Sends nothing until the avionics are `as_wanted`.
    fn keep_silent_until(&mut self, as_wanted: impl Fn(&Suite) -> bool) {
        let now = self.now;
        while !as_wanted(self.host.suite()) {
            assert!(self.now - now < TOLD, "nobody was told");
            self.now += Duration::from_millis(100);
            assert_eq!(self.host.step_blocking(self.now).unwrap(), Stepped::Alone);
            self.msfs.attend();
        }
    }

    /// Has the host take the frame that is on its way.
    fn step(&mut self) -> Stepped {
        self.now += Duration::from_secs_f64(FRAME_S);
        let began = Instant::now();
        while began.elapsed() < PATIENCE {
            let stepped = self.host.step_blocking(self.now).unwrap();
            if stepped != Stepped::Alone {
                return stepped;
            }
        }
        panic!("the frame never came")
    }

    /// One frame of the simulator, after which it has the controls that came of it.
    fn frame(&mut self) -> Stepped {
        self.msfs.fly(FRAME_S);
        let set = self.msfs.set;
        let stepped = self.step();
        let began = Instant::now();
        self.msfs.attend();
        while stepped == Stepped::Moved && self.msfs.set == set {
            assert!(began.elapsed() < PATIENCE, "no controls came");
            self.msfs.attend();
        }
        stepped
    }

    fn fly(&mut self, seconds: f64) {
        for _ in 0..(seconds / FRAME_S).round() as u32 {
            self.frame();
        }
    }

    /// Flies for at most `seconds` until the device shows avionics that are `as_wanted`. The
    /// flight waits for the device every second, or it would be over before that has looked.
    fn until(&mut self, seconds: u32, as_wanted: impl Fn(&Suite) -> bool) -> Box<Suite> {
        for _ in 0..seconds {
            self.fly(1.0);
            let shown = self.shown();
            if as_wanted(&shown) {
                return shown;
            }
        }
        panic!(
            "the device never showed that: {:#?}",
            self.host.suite().afcs
        )
    }

    /// What the device shows once it shows the avionics as they are. A device whose link has
    /// ended, because the computer had no time for it, calls again as a real one does.
    fn shown(&mut self) -> Box<Suite> {
        let began = Instant::now();
        while began.elapsed() < PATIENCE {
            if self.station.ended().is_some() {
                self.call_again();
            }
            self.host.step_blocking(self.now).unwrap();
            let shown = self.station.latest_blocking(Duration::from_millis(40));
            if let Some(shown) = shown.filter(|shown| *shown.suite == *self.host.suite()) {
                return shown.suite;
            }
        }
        panic!(
            "the device never showed the avionics as they are: {:?}",
            self.station.ended()
        )
    }

    /// Waits until the unit knows what is on its card, which it reads beside the flight.
    fn read_card(&mut self) {
        let began = Instant::now();
        while self.host.suite().updates.slot == DatabaseSlot::Unknown {
            assert!(began.elapsed() < PATIENCE, "the card was never read");
            self.host.step_blocking(self.now).unwrap();
        }
    }

    /// The crew does `actions` at the device, and the host has them when this returns. The
    /// flight stands still meanwhile, or it would depend on the computer how far it went. Behind
    /// them comes one that shows when it is there: the passengers' intercom is of no interest
    /// here.
    fn act(&mut self, actions: &[CrewAction]) {
        let volume = |suite: &Suite| suite.radios.audio.intercom_volume[2];
        let other = if volume(self.host.suite()) == 0.25 {
            0.75
        } else {
            0.25
        };
        let last = CrewAction::Command(Command::Radio(RadioCommand::Intercom(2, other)));
        let began = Instant::now();
        let (mut said, mut is_new) = (false, false);
        while volume(self.host.suite()) != other {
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
            self.host.step_blocking(self.now).unwrap();
        }
    }

    fn press(&mut self, command: Command) {
        self.act(&[CrewAction::Command(command)]);
    }

    /// A variable of the simulator.
    fn is(&self, name: &str) -> f64 {
        self.msfs.variables[name]
    }

    /// Takes orders until the `wanted` has been done.
    fn attend_until(&mut self, wanted: impl Fn(&StandIn) -> bool) {
        let began = Instant::now();
        while !wanted(&self.msfs) {
            assert!(began.elapsed() < PATIENCE, "it was not done");
            self.msfs.attend();
        }
    }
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
