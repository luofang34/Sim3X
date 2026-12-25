//! A display that finds a simulator, loses it and finds it again.

use std::path::Path;
use std::time::{Duration, Instant};

use sim_glass_link::{Heard, Host, Protocol};
use sim3x_avionics::command::{Command, Select};
use sim3x_avionics::demo::Flier;
use sim3x_navdata::{Parts, demo};
use sim3x_panel::{CrewAction, PROTOCOL, Published, Survey};

use super::{Session, Status, Whose};
use crate::arguments::Arguments;

const PATIENCE: Duration = Duration::from_secs(20);

struct Simulator {
    host: Host<CrewAction>,
    flier: Flier,
    survey: Survey,
    /// The time its avionics know.
    utc_s: Option<f64>,
}

impl Simulator {
    fn on(address: &str) -> Self {
        Self {
            host: Host::listen(address.parse().unwrap(), "a flight", PROTOCOL).unwrap(),
            flier: Flier::at(0.0, 5.0, 90.0),
            survey: Survey::default(),
            utc_s: Some(1.8e9),
        }
    }

    fn step(&mut self) {
        self.flier.fly(0.05);
        self.survey.go_on(self.flier.at, |_| Some(1_234.0));
        for heard in self.host.heard() {
            if let Heard::Action(_, CrewAction::Command(command)) = heard {
                self.flier.send(command);
            }
        }
        self.flier.suite.sensed.utc_s = self.utc_s;
        let (suite, ground) = (&self.flier.suite, self.survey.ground());
        self.host.publish(&Published { suite, ground }).unwrap();
    }
}

fn until(
    session: &mut Session,
    mut beside: impl FnMut(),
    reached: impl Fn(&Session) -> bool,
) -> Duration {
    let began = Instant::now();
    while !reached(session) {
        assert!(began.elapsed() < PATIENCE, "{:?}", session.status());
        beside();
        session.step();
        std::thread::yield_now();
    }
    began.elapsed()
}

fn is_linked(session: &Session) -> bool {
    matches!(session.status(), Status::Linked { .. }) && session.shown().is_some()
}

fn begin(folder: &Path, port: u16) -> Session {
    Session::begin(folder.to_owned(), port, Arguments::default())
}

#[test]
fn it_finds_the_simulator_and_works_it() {
    let folder = tempfile::tempdir().unwrap();
    let mut simulator = Simulator::on("127.0.0.1:0");
    let port = simulator.host.address().port();
    let mut session = begin(folder.path(), port);
    assert_eq!(session.status(), Status::Looking);
    until(&mut session, || simulator.step(), is_linked);
    let turn = Command::Select(Select::Altitude(7_500.0));
    session.work(CrewAction::Command(turn));
    let climbing = |session: &Session| {
        session
            .shown()
            .is_some_and(|(suite, _)| suite.selections.altitude_ft == Some(7_500.0))
    };
    until(&mut session, || simulator.step(), climbing);
    let here = simulator.flier.at;
    let on_the_ground = |session: &Session| {
        session
            .shown()
            .is_some_and(|(_, db)| db.terrain_ft(here) == Some(1_234.0))
    };
    until(&mut session, || simulator.step(), on_the_ground);
}

#[test]
fn it_calls_again_when_the_simulator_is_back() {
    let folder = tempfile::tempdir().unwrap();
    let mut simulator = Simulator::on("127.0.0.1:0");
    let address = simulator.host.address();
    let mut session = begin(folder.path(), address.port());
    until(&mut session, || simulator.step(), is_linked);
    drop(simulator);
    until(
        &mut session,
        || {},
        |session| session.status() == Status::Lost(address),
    );
    assert!(
        session.shown().is_none(),
        "nothing old is shown as if it flew"
    );
    let mut simulator = Simulator::on(&address.to_string());
    until(&mut session, || simulator.step(), is_linked);

    // The next time it calls the same one without looking.
    drop(session);
    let mut session = begin(folder.path(), 1);
    assert_eq!(session.status(), Status::Calling(address));
    until(&mut session, || simulator.step(), is_linked);
}

/// The clock of the device is right for one of the two cycles at most, and its files are read
/// before the avionics in the aircraft are told the time.
#[test]
fn it_reads_its_files_for_the_day_of_the_flight_it_shows() {
    let (folder, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    demo::write_blocking(data.path(), demo::AIRPORT_THEN).unwrap();
    let mut simulator = Simulator::on("127.0.0.1:0");
    simulator
        .host
        .offer(&Parts::files(&[data.path().to_owned()]));
    simulator.utc_s = None;
    let mut session = begin(folder.path(), simulator.host.address().port());
    let has = |session: &Session, coverage: &str| {
        let editions = session.shown().map(|(_, db)| db.editions());
        let mut editions = editions.into_iter().flatten();
        let one = editions.find(|one| one.coverage == coverage);
        one.map(|one| one.effective)
    };
    let has_read = |session: &Session| has(session, "Procedures and Airways").is_some();
    until(&mut session, || simulator.step(), has_read);
    let then = Some(demo::FIRST_DAY.to_owned());
    assert_ne!(has(&session, "Airports and Runways"), then);
    simulator.utc_s = Some(demo::WITHIN_UTC_S as f64);
    until(
        &mut session,
        || simulator.step(),
        |session| has(session, "Airports and Runways") == then,
    );
}

#[test]
fn the_demonstration_flies_without_anyone() {
    let folder = tempfile::tempdir().unwrap();
    let mut session = begin(folder.path(), 1);
    session.demonstrate();
    let distance = |session: &Session| {
        let (suite, _) = session.shown().unwrap();
        suite.sensed.uptime_s
    };
    let before = distance(&session);
    until(&mut session, || {}, |session| distance(session) > before);
}

#[test]
fn a_fault_from_the_command_line_begins_the_demonstration_and_comes_in_its_time() {
    let folder = tempfile::tempdir().unwrap();
    let planned = ["standby", "attitude@0.3"].map(|written| written.parse().unwrap());
    let arguments = Arguments {
        failures: planned.to_vec(),
        ..Arguments::default()
    };
    let mut session = Session::begin(folder.path().to_owned(), 1, arguments);
    assert_eq!(session.status(), Status::Demonstration);
    let attitude = |session: &Session| {
        let (suite, _) = session.shown().unwrap();
        suite.sensed.attitude.is_some()
    };
    assert!(attitude(&session));
    until(&mut session, || {}, |session| !attitude(session));
}

#[test]
fn the_demonstration_is_flown_in_the_aircraft_that_was_asked_for() {
    for emergency_glide in [false, true] {
        let folder = tempfile::tempdir().unwrap();
        let arguments = Arguments {
            emergency_glide,
            ..Arguments::default()
        };
        let mut session = Session::begin(folder.path().to_owned(), 1, arguments);
        if !emergency_glide {
            assert_ne!(session.status(), Status::Demonstration);
            session.demonstrate();
        }
        let (suite, _) = session.shown().unwrap();
        let glide = suite.aircraft.navigators.emergency_glide;
        assert_eq!(glide.is_fitted(), emergency_glide);
    }
}

#[test]
fn it_tells_whose_avionics_are_to_be_heard_and_when_they_are_others() {
    let folder = tempfile::tempdir().unwrap();
    let mut simulator = Simulator::on("127.0.0.1:0");
    let mut session = begin(folder.path(), simulator.host.address().port());
    assert!(session.heard().is_none());
    until(&mut session, || simulator.step(), is_linked);
    let first = session.heard().unwrap();
    assert_eq!(first.whose, Whose::Simulator);
    let mut numbers = vec![first.number];
    for _ in 0..2 {
        session.demonstrate();
        let heard = session.heard().unwrap();
        assert_eq!(heard.whose, Whose::Demonstration);
        assert!(!numbers.contains(&heard.number));
        numbers.push(heard.number);
    }
}

#[test]
fn the_demonstration_says_that_it_is_one_and_has_a_card() {
    let folder = tempfile::tempdir().unwrap();
    let mut session = begin(folder.path(), 1);
    std::fs::write(folder.path().join("card/WEEKEND.fpl"), "").unwrap();
    session.demonstrate();
    let told = |session: &Session| {
        let (suite, _) = session.shown().unwrap();
        let mut messages = suite.alerts.messages.iter();
        messages.any(|message| message.text.starts_with("Demo Mode"))
    };
    until(&mut session, || {}, told);
    let on_card = |session: &Session| {
        let (suite, _) = session.shown().unwrap();
        suite.fms.card.plans().eq(["WEEKEND.fpl"])
    };
    until(&mut session, || {}, on_card);
}

#[test]
fn what_is_no_address_is_said_to_be_none() {
    let folder = tempfile::tempdir().unwrap();
    let mut session = begin(folder.path(), 1);
    session.call("300.1");
    assert!(matches!(session.status(), Status::Idle(why) if why.contains("300.1")));
    session.call("127.0.0.1");
    assert_eq!(
        session.status(),
        Status::Calling("127.0.0.1:1".parse().unwrap())
    );
}

#[test]
fn it_says_so_when_the_simulator_has_another_panel() {
    let folder = tempfile::tempdir().unwrap();
    let other = Protocol::new("another", 1);
    let host = Host::<CrewAction>::listen("127.0.0.1:0".parse().unwrap(), "a flight", other);
    let port = host.as_ref().unwrap().address().port();
    let mut session = begin(folder.path(), port);
    let says_why = |session: &Session| matches!(session.status(), Status::Idle(why) if why.contains("another panel"));
    until(&mut session, || {}, says_why);
}
