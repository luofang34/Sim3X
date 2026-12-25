//! The host between a stand-in for FlightGear and a device whose crew works the panel, over
//! the sockets they really have.

mod broken_off;
mod dated;
mod flown;
mod updated;

use std::sync::Arc;
use std::time::{Duration, Instant};

use sim_glass_link::Station;
use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::sensed::failures::PlannedFailure;
use sim3x_panel::{CrewAction, PROTOCOL, Received};
use tempfile::TempDir;

use super::*;
use crate::stand_in::{Inputs, PATIENCE, StandIn};
use crate::{command_line, install_blocking};

/// The time between two records.
const FRAME_S: f64 = 0.04;

/// FlightGear, the host and a device, on a clock of their own: a busy computer makes the
/// test slower and nothing else.
struct Together {
    host: Host,
    flightgear: StandIn,
    station: Station<Received, CrewAction>,
    now: Instant,
    /// Frames in which the host moved the controls.
    moved: u32,
    inputs: Arc<Inputs>,
    arguments: Arguments,
    folder: TempDir,
}

impl Together {
    fn new() -> Self {
        Self::in_folder(tempfile::tempdir().unwrap())
    }

    /// With the unit's disk in the folder `unit` of `folder`.
    fn in_folder(folder: TempDir) -> Self {
        Self::failing(folder, Vec::new())
    }

    /// The same, with an aircraft in which these fail.
    fn failing(folder: TempDir, failures: Vec<PlannedFailure>) -> Self {
        let inputs = Arc::new(Inputs::on_any_port());
        let arguments = Arguments {
            failures,
            ..arguments(&folder, &inputs)
        };
        let host = Host::open_blocking(&arguments).unwrap();
        let station = Station::connect_blocking(host.panel_address(), PROTOCOL, PATIENCE).unwrap();
        let arguments = Arguments {
            records: host.records_address(),
            ..arguments
        };
        Self {
            flightgear: started(&folder, &arguments, &inputs),
            host,
            station,
            now: Instant::now(),
            moved: 0,
            inputs,
            arguments,
            folder,
        }
    }

    /// The device calls the host again, as a tablet does that was let go.
    fn call_again(&mut self) {
        let address = self.host.panel_address();
        self.station = Station::connect_blocking(address, PROTOCOL, PATIENCE).unwrap();
    }

    /// Starts FlightGear anew, with the same command.
    fn start_flightgear(&mut self) {
        self.flightgear = started(&self.folder, &self.arguments, &self.inputs);
    }

    /// Lets `seconds` go by in which nothing comes.
    fn wait(&mut self, seconds: f64) {
        let until = self.now + Duration::from_secs_f64(seconds);
        while self.now < until {
            self.now += Duration::from_millis(250);
            assert_eq!(self.host.step_blocking(self.now).unwrap(), Stepped::Alone);
        }
    }

    /// Has the host take the record that is on its way.
    fn step(&mut self) -> Stepped {
        self.now += Duration::from_secs_f64(FRAME_S);
        let began = Instant::now();
        while began.elapsed() < PATIENCE {
            let stepped = self.host.step_blocking(self.now).unwrap();
            if stepped != Stepped::Alone {
                return stepped;
            }
        }
        panic!("the record never came")
    }

    /// One frame of FlightGear.
    fn frame(&mut self) {
        self.flightgear.fly(FRAME_S);
        self.flightgear.send();
        if self.step() == Stepped::Moved {
            self.moved = self.moved.wrapping_add(1);
            self.flightgear.take_controls_blocking();
        }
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

    /// What the device shows once it shows the avionics as they are, with nothing more
    /// coming from FlightGear.
    fn shown(&mut self) -> Box<Suite> {
        let began = Instant::now();
        while began.elapsed() < PATIENCE {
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

    fn press(&self, command: Command) {
        self.station.send(&CrewAction::Command(command)).unwrap();
    }
}

fn arguments(folder: &TempDir, inputs: &Inputs) -> Arguments {
    let [servos_port, settings_port] = inputs.ports();
    let any = "127.0.0.1:0".parse().unwrap();
    let nowhere = folder.path().join("no data");
    Arguments {
        records: any,
        servos_port,
        settings_port,
        panel: any,
        folder: Some(folder.path().join("unit")),
        navdata: vec![nowhere],
        install: None,
        failures: Vec::new(),
    }
}

/// FlightGear as a user starts it, with the files and the command this program gives.
fn started(folder: &TempDir, arguments: &Arguments, inputs: &Arc<Inputs>) -> StandIn {
    let data = folder.path().join("for-flightgear");
    install_blocking(&data).unwrap();
    StandIn::start(&command_line(&data, arguments), Arc::clone(inputs))
}
