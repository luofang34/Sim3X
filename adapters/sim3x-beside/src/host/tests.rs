//! What a simulator that needs to be told so is told: that the controls are the pilot's
//! again, and settings only as long as it has others.

mod ground;
mod light;
mod paced;
mod pictures;
mod pressed;
mod rival;
mod unpowered;
mod weather;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use sim_glass_heights::{Fetch, Heights};
use sim_glass_link::{LinkError, Station, search};
use sim3x_avionics::aircraft::{AudioPanelKind, n642sp};
use sim3x_avionics::command::{Command, Select};
use sim3x_avionics::demo::Flier;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::sensed::failures::PlannedFailure;
use sim3x_avionics::sensed::{Sensed, Yoke};
use sim3x_avionics::suite::afcs::{AfcsKey, ServoCommands};
use sim3x_avionics::suite::updates::DatabaseSlot;
use sim3x_panel::{CrewAction, PROTOCOL, Received, StorageError};
use tempfile::TempDir;

use super::*;
use crate::{Answer, Equipment, Place, Terrain};

const FRAME: Duration = Duration::from_millis(40);
/// How long a busy computer may take.
const AT_LAST: Duration = Duration::from_secs(20);

#[derive(Debug, thiserror::Error)]
enum Failed {
    #[error(transparent)]
    Link(#[from] LinkError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("the simulator is gone")]
    Gone,
}

/// A moment in an aircraft that flies straight and level.
struct Moment {
    clock_s: f64,
    sensed: Sensed,
    disconnect: bool,
    /// Its own autopilot is on.
    rival: bool,
}

/// Servos that move the controls whenever the autopilot asks for anything.
#[derive(Default)]
struct Level;

impl Equipment for Level {
    type Record = Moment;
    type Controls = ();

    fn clock_s(record: &Moment) -> Option<f64> {
        Some(record.clock_s)
    }

    fn at(record: &Moment) -> Option<LatLon> {
        record.sensed.gps.as_ref().map(|gps| gps.at)
    }

    fn yoke(record: &Moment) -> Yoke {
        Yoke {
            disconnect: record.disconnect,
            trim: 0,
        }
    }

    fn has_rival(record: &Moment) -> bool {
        record.rival
    }

    fn sense(&mut self, record: &Moment, yoke: Yoke, uptime_s: f64, _: f64) -> Sensed {
        let mut sensed = record.sensed.clone();
        sensed.uptime_s = uptime_s;
        sensed.servos.available = true;
        sensed.servos.disconnect_held = yoke.disconnect;
        sensed.servos.trim_switch = yoke.trim != 0;
        sensed
    }

    fn drive(
        &mut self,
        _: &Moment,
        asked: &ServoCommands,
        yoke: Yoke,
        _: &Sensed,
        _: f64,
    ) -> Option<()> {
        asked.follow.filter(|_| !yoke.disconnect).map(|_| ())
    }
}

/// What the simulator was told, and what it will say.
#[derive(Default)]
struct Said {
    next: VecDeque<Heard<Moment>>,
    is_gone: bool,
    /// Whether the controls were sent, once for every time they were taken or given back.
    controls: Vec<bool>,
    /// How often its own autopilot was turned off.
    turned_off: u32,
    /// The altimeter settings sent, and that which the simulator tells it has.
    baro_inhg: Vec<f64>,
    has_baro_inhg: Option<f64>,
    /// Where it was asked for its air, and what it answers.
    asked: VecDeque<Place>,
    tells: Option<fn(Place) -> Answer>,
}

#[derive(Clone, Default)]
struct Fake(Rc<RefCell<Said>>);

impl Simulator for Fake {
    const NAME: &'static str = "Fake";
    type Equipment = Level;
    type Settings = f64;
    type Error = Failed;

    fn next_blocking(&mut self, _: Instant, _: bool) -> Result<Heard<Moment>, Failed> {
        let mut said = self.0.borrow_mut();
        if said.is_gone {
            return Err(Failed::Gone);
        }
        Ok(said.next.pop_front().unwrap_or(Heard::Nothing))
    }

    fn send_controls(&mut self, (): &()) {
        let mut said = self.0.borrow_mut();
        if said.controls.last() != Some(&true) {
            said.controls.push(true);
        }
    }

    fn release_controls(&mut self) {
        self.0.borrow_mut().controls.push(false);
    }

    fn turn_rival_off(&mut self) {
        self.0.borrow_mut().turned_off += 1;
    }

    fn settings(suite: &Suite) -> f64 {
        suite.selections.baro_inhg
    }

    fn wants(&self, settings: &f64, sent_ago: Option<Duration>) -> bool {
        let differs = self.0.borrow().has_baro_inhg != Some(*settings);
        differs && sent_ago.is_none_or(|ago| ago >= Duration::from_secs(1))
    }

    fn send_settings(&mut self, settings: &f64) {
        self.0.borrow_mut().baro_inhg.push(*settings);
    }

    fn ask_air(&mut self, place: Place) {
        self.0.borrow_mut().asked.push_back(place);
    }

    fn air(&mut self) -> Option<Answer> {
        let mut said = self.0.borrow_mut();
        let tells = said.tells?;
        said.asked.pop_front().map(tells)
    }
}

struct Bench {
    host: Host<Fake>,
    fake: Fake,
    sensed: Sensed,
    clock_s: f64,
    /// The simulator's own autopilot is on.
    rival: bool,
    now: Instant,
    folder: TempDir,
}

impl Bench {
    fn new() -> Self {
        Self::at("127.0.0.1:0".parse().unwrap())
    }

    /// With `failures` that begin at their moment.
    fn failing(failures: Vec<PlannedFailure>) -> Self {
        Self::with("127.0.0.1:0".parse().unwrap(), failures)
    }

    /// With the panel shown to those who can reach it `at` an address.
    fn at(panel: SocketAddr) -> Self {
        Self::open(panel, None, Vec::new())
    }

    /// Over ground that `fetch` gets.
    fn over(fetch: Option<Box<dyn Fetch>>) -> Self {
        Self::open("127.0.0.1:0".parse().unwrap(), fetch, Vec::new())
    }

    /// At an address, with something that fails.
    fn with(panel: SocketAddr, failures: Vec<PlannedFailure>) -> Self {
        Self::open(panel, None, failures)
    }

    fn open(
        panel: SocketAddr,
        fetch: Option<Box<dyn Fetch>>,
        failures: Vec<PlannedFailure>,
    ) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let fake = Fake::default();
        let setup = Setup {
            panel,
            folder: folder.path().join("unit"),
            navdata: vec![folder.path().join("no data")],
            terrain: Terrain {
                offline: true,
                ..Terrain::default()
            },
            failures,
        };
        let host = match fetch {
            Some(_) => {
                let heights = Heights::open(folder.path().join("tiles"), fetch).unwrap();
                let heights = Some(Arc::new(heights));
                Host::with_heights_blocking(fake.clone(), setup, heights)
            }
            None => Host::open_blocking(fake.clone(), setup),
        };
        Self {
            host: host.unwrap(),
            fake,
            sensed: Flier::at(270.0, 20.0, 90.0).suite.sensed.clone(),
            clock_s: 10.0,
            rival: false,
            now: Instant::now(),
            folder,
        }
    }

    /// With the autopilot flying.
    fn engaged() -> Self {
        Self::new().engage()
    }

    fn engage(self) -> Self {
        let mut bench = self;
        // The servos test themselves first.
        bench.fly(11.0);
        assert!(bench.controls().is_empty());
        bench.command(Command::Afcs(AfcsKey::Autopilot));
        bench.fly(1.0);
        assert!(bench.host.suite().afcs.is_engaged());
        assert_eq!(bench.controls(), [true]);
        bench
    }

    /// Waits until the unit knows what is on its card, which it reads beside the flight.
    fn read_card(&mut self) {
        let began = Instant::now();
        while self.host.suite().updates.slot == DatabaseSlot::Unknown {
            assert!(began.elapsed() < AT_LAST, "the card was never read");
            self.host.step_blocking(self.now).unwrap();
            std::thread::yield_now();
        }
    }

    fn command(&mut self, command: Command) {
        self.host.deck.work(CrewAction::Command(command));
    }

    fn hear(&mut self, heard: Heard<Moment>) -> Stepped {
        self.fake.0.borrow_mut().next.push_back(heard);
        self.now += FRAME;
        self.host.step_blocking(self.now).unwrap()
    }

    fn record(&self, disconnect: bool) -> Heard<Moment> {
        Heard::Record(Moment {
            clock_s: self.clock_s,
            sensed: self.sensed.clone(),
            disconnect,
            rival: self.rival,
        })
    }

    fn fly(&mut self, seconds: f64) {
        for _ in 0..(seconds / FRAME.as_secs_f64()).round() as u32 {
            self.clock_s += FRAME.as_secs_f64();
            self.hear(self.record(false));
        }
    }

    fn controls(&self) -> Vec<bool> {
        self.fake.0.borrow().controls.clone()
    }
}

#[test]
fn the_pilot_has_the_controls_back_when_the_servos_let_go() {
    let mut bench = Bench::engaged();
    bench.clock_s += FRAME.as_secs_f64();
    assert_eq!(bench.hear(bench.record(true)), Stepped::Heard);
    bench.fly(1.0);
    assert!(!bench.host.suite().afcs.is_engaged());
    assert_eq!(bench.controls(), [true, false], "and is told so once");
}

/// The servos are wired to the switch past the avionics.
#[test]
fn a_dead_disconnect_switch_leaves_the_servos_at_work() {
    let mut bench = Bench::failing(vec!["disconnect-dead".parse().unwrap()]).engage();
    for _ in 0..5 {
        bench.clock_s += FRAME.as_secs_f64();
        bench.hear(bench.record(true));
    }
    assert!(bench.host.suite().afcs.is_engaged());
    assert_eq!(bench.controls(), [true], "nobody lets go");
}

#[test]
fn a_shorted_disconnect_switch_gives_the_pilot_the_controls() {
    let mut bench = Bench::failing(vec!["disconnect-shorted@14".parse().unwrap()]).engage();
    bench.fly(4.0);
    assert_eq!(bench.controls(), [true, false]);
    bench.command(Command::Afcs(AfcsKey::Autopilot));
    bench.fly(1.0);
    assert!(!bench.host.suite().afcs.is_engaged(), "and it stays off");
    assert_eq!(bench.controls(), [true, false]);
}

#[test]
fn a_pause_that_is_told_of_stops_the_avionics_and_fails_no_sensor() {
    let mut bench = Bench::engaged();
    bench.read_card();
    let before = bench.host.suite().clone();
    for _ in 0..100 {
        assert_eq!(bench.hear(Heard::Paused), Stepped::Alone);
    }
    assert_eq!(*bench.host.suite(), before);
    assert_eq!(bench.controls(), [true, false]);
    bench.fly(1.0);
    assert!(
        bench.host.suite().afcs.is_engaged(),
        "it goes on where it was"
    );
    assert_eq!(bench.controls(), [true, false, true]);
}

#[test]
fn a_pause_does_not_bring_back_sensors_that_were_silent() {
    let mut bench = Bench::engaged();
    for _ in 0..100 {
        bench.hear(Heard::Nothing);
    }
    assert!(bench.host.suite().sensed.attitude.is_none());
    bench.hear(Heard::Paused);
    assert!(bench.host.suite().sensed.attitude.is_none());
    bench.fly(0.1);
    assert!(bench.host.suite().sensed.attitude.is_some());
}

#[test]
fn a_silence_gives_the_controls_back_and_a_hitch_does_not() {
    let mut bench = Bench::engaged();
    for _ in 0..20 {
        bench.hear(Heard::Nothing);
    }
    assert_eq!(bench.controls(), [true]);
    for _ in 0..20 {
        bench.hear(Heard::Nothing);
    }
    assert_eq!(bench.controls(), [true, false]);
}

#[test]
fn another_flight_begins_with_the_controls_at_the_pilot() {
    let mut bench = Bench::engaged();
    bench.clock_s = 1.0;
    bench.fly(1.0);
    assert!(!bench.host.suite().afcs.is_engaged());
    assert_eq!(bench.controls(), [true, false]);
}

#[test]
fn the_controls_are_given_back_before_the_program_ends() {
    let bench = Bench::engaged();
    let Bench { host, fake, .. } = bench;
    host.run_blocking(&AtomicBool::new(true)).unwrap();
    assert_eq!(fake.0.borrow().controls, [true, false]);

    let bench = Bench::engaged();
    bench.fake.0.borrow_mut().is_gone = true;
    let Bench { host, fake, .. } = bench;
    let ended = host.run_blocking(&AtomicBool::new(false));
    assert!(matches!(ended, Err(Failed::Gone)));
    assert_eq!(fake.0.borrow().controls, [true, false]);
}

#[test]
fn settings_are_sent_until_the_simulator_has_them() {
    let mut bench = Bench::new();
    let standard = bench.host.suite().selections.baro_inhg;
    bench.fake.0.borrow_mut().has_baro_inhg = Some(standard);
    bench.fly(3.0);
    assert!(bench.fake.0.borrow().baro_inhg.is_empty());
    bench.command(Command::Select(Select::Baro(30.12)));
    bench.fly(2.5);
    assert_eq!(bench.fake.0.borrow().baro_inhg, [30.12; 3], "every second");
    bench.fake.0.borrow_mut().has_baro_inhg = Some(30.12);
    bench.fly(3.0);
    assert_eq!(bench.fake.0.borrow().baro_inhg.len(), 3);
}

#[test]
fn only_records_tell_how_fast_the_simulators_frames_come() {
    let mut bench = Bench::new();
    let after = |bench: &mut Bench, millis, heard| {
        bench.fake.0.borrow_mut().next.push_back(heard);
        bench.now += Duration::from_millis(millis);
        bench.host.step_blocking(bench.now).unwrap();
    };
    // A record every 21 ms, with turns between them that have none.
    for _ in 0..100 {
        after(&mut bench, 7, Heard::Nothing);
        after(&mut bench, 7, Heard::Nothing);
        bench.clock_s += 0.021;
        let record = bench.record(false);
        after(&mut bench, 7, record);
    }
    assert!(bench.host.link.has_slow_frames());
    // One every 16 ms, and pauses that are too short for a standstill.
    for frame in 0..200 {
        if frame % 5 == 4 {
            after(&mut bench, 70, Heard::Paused);
        }
        bench.clock_s += 0.016;
        let record = bench.record(false);
        after(&mut bench, 16, record);
    }
    assert!(!bench.host.link.has_slow_frames());
}

#[test]
fn a_display_on_this_computer_finds_the_panel_and_joins() {
    let own = SocketAddr::new(Setup::this_computer().ip(), 0);
    let bench = Bench::at(own);
    let address = bench.host.panel_address();
    // This computer is asked first, whatever else the network has.
    let found = search(address.port()).recv_timeout(AT_LAST).unwrap();
    assert_eq!((found.address, found.name.as_str()), (address, Fake::NAME));
    assert!(found.speaks(PROTOCOL));
    Station::<Received, CrewAction>::connect_blocking(found.address, PROTOCOL, AT_LAST).unwrap();
}

#[test]
fn a_receiver_with_a_position_hears_the_satellites_that_give_it() {
    let mut bench = Bench::new();
    bench.sensed.satellites.clear();
    bench.sensed.utc_s = Some(1_798_113_600.0);
    bench.fly(1.0);
    let used = |bench: &Bench| {
        let heard = &bench.host.suite().sensed.satellites;
        heard.iter().filter(|heard| heard.gives_distance()).count()
    };
    assert!(used(&bench) >= 5, "{}", used(&bench));
    bench.sensed.gps = None;
    bench.fly(1.0);
    assert_eq!(used(&bench), 0);
}

#[test]
fn the_display_is_the_one_of_n642sp() {
    let bench = Bench::new();
    let suite = bench.host.suite();
    let mut expected = n642sp();
    // The keys of its own audio panel are in a cockpit that is not here. The box of the panel
    // needs room on the bar.
    expected.fitted.audio_panel = AudioPanelKind::Remote;
    expected.data_bar.most_fields = 3;
    assert_eq!(suite.aircraft, expected);
    assert_eq!(suite.settings.data_bar.fields, n642sp().data_bar.fields);
}
