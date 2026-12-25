//! Flights on other days than today.

use std::path::PathBuf;

use sim3x_avionics::sensed::failures::{Failure, SatelliteFailure};
use sim3x_avionics::suite::fms::{FlightPlan, PlanCommand, PlanEdit, StoredCommand};
use sim3x_navdata::demo;

use super::*;

const IN_2040: &str = "2040-02-01";
const TODAY: &str = "2026-12-30";

/// The first day of the airports, as the avionics fly with them.
fn effective(together: &Together) -> String {
    let editions = together.host.deck.database().editions();
    let airports = editions
        .into_iter()
        .find(|one| one.coverage == "Airports and Runways");
    airports.unwrap().effective
}

/// A folder with the airports of 2040 and an arrival that only they lead to.
fn with_2040() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("no data");
    std::fs::create_dir_all(&data).unwrap();
    demo::write_blocking(&data, demo::AIRPORT_THEN).unwrap();
    folder
}

/// Starts FlightGear anew for a flight on `day`.
fn begin(together: &mut Together, day: &'static str) {
    together.wait(5.0);
    together.start_flightgear();
    together.flightgear.aircraft.clock_s = 0.5;
    together.flightgear.aircraft.day = day;
    together.fly(0.2);
    // With other airports the unit has let its devices go.
    if together.station.ended().is_some() {
        together.call_again();
    }
}

/// Ends the program as its user does.
fn end(together: Together) -> TempDir {
    together.host.run_blocking(&AtomicBool::new(true)).unwrap();
    together.folder
}

fn memory(folder: &TempDir) -> PathBuf {
    folder.path().join("unit/memory.json")
}

/// Whether the plan in use and the one stored have the arrival.
fn has_the_arrival(together: &Together) -> bool {
    let fms = &together.host.suite().fms;
    let arrives = |plan: &FlightPlan| {
        let loaded = plan.procedures.iter().any(|one| one.key == demo::ARRIVAL);
        loaded && plan.points().any(|point| point.ident == "ARLFT")
    };
    arrives(&fms.plan) && fms.stored.len() == 1 && fms.stored.iter().all(arrives)
}

fn is_told_of_a_loss(together: &Together) -> bool {
    let messages = &together.host.suite().alerts.messages;
    messages
        .iter()
        .any(|message| message.text.contains("Procedures not in the database"))
}

/// The memory of a unit whose crew has planned the arrival on a flight in 2040.
fn planned_in_2040() -> TempDir {
    let mut together = Together::in_folder(with_2040());
    begin(&mut together, IN_2040);
    let database = together.host.deck.database();
    let field = database.airport(demo::AIRPORT_THEN).unwrap().point;
    let load = PlanCommand::Load {
        airport: demo::AIRPORT_THEN.to_owned(),
        key: demo::ARRIVAL.to_owned(),
        transition: None,
        activate: false,
    };
    for command in [
        PlanCommand::Edit(PlanEdit::Insert(0, Box::new(field))),
        load,
        PlanCommand::Stored(StoredCommand::Save(None)),
    ] {
        together.press(Command::Plan(command));
    }
    together.until(5, |suite| suite.fms.stored.len() == 1);
    assert!(has_the_arrival(&together));
    end(together)
}

/// The clock of this computer has a day too, and it is right for one of these flights at
/// most.
#[test]
fn the_airports_are_those_in_force_on_the_day_of_the_flight() {
    let mut together = Together::in_folder(with_2040());
    let in_the_program = effective(&Together::new());
    for (day, wanted) in [
        (IN_2040, demo::FIRST_DAY),
        (TODAY, in_the_program.as_str()),
        (IN_2040, demo::FIRST_DAY),
        (TODAY, in_the_program.as_str()),
    ] {
        begin(&mut together, day);
        assert_eq!(effective(&together), wanted, "on {day}");
        assert!(together.host.suite().sensed.gps.is_some());
    }
    // A cycle that begins while they fly is for the next flight.
    together.flightgear.aircraft.day = IN_2040;
    together.fly(0.2);
    assert_eq!(effective(&together), in_the_program);
}

#[test]
fn a_plan_is_looked_up_in_the_database_of_the_day_of_the_flight() {
    let mut together = Together::in_folder(planned_in_2040());
    assert_ne!(effective(&together), demo::FIRST_DAY);
    assert!(has_the_arrival(&together), "it is as it was kept");
    begin(&mut together, IN_2040);
    assert!(has_the_arrival(&together) && !is_told_of_a_loss(&together));

    // The file has it too, and today there is no such arrival.
    let mut together = Together::in_folder(end(together));
    begin(&mut together, TODAY);
    assert!(!has_the_arrival(&together) && is_told_of_a_loss(&together));
}

#[test]
fn a_unit_that_hears_nothing_leaves_its_plans_as_they_were() {
    let folder = planned_in_2040();
    let kept = std::fs::read(memory(&folder)).unwrap();
    let folder = end(Together::in_folder(folder));
    assert!(std::fs::read(memory(&folder)).unwrap() == kept);

    // On for a while, it ends the flight in its log that was broken off, and no more.
    let mut together = Together::in_folder(folder);
    let plans = together.host.suite().memory().plans;
    together.wait(5.0);
    let folder = end(together);
    let mut storage = Storage::open_blocking(&folder.path().join("unit")).unwrap();
    assert_eq!(storage.memory_blocking().unwrap().plans, plans);
    assert!(has_the_arrival(&Together::in_folder(folder)));
}

/// The receiver has failed; FlightGear still says what day it is.
#[test]
fn the_day_is_known_without_a_receiver() {
    let receiver = PlannedFailure {
        failure: Failure::Satellites(SatelliteFailure::Receiver),
        after_s: 0.0,
    };
    let mut together = Together::failing(planned_in_2040(), vec![receiver]);
    begin(&mut together, IN_2040);
    assert_eq!(together.host.suite().sensed.utc_s, None);
    assert_eq!(effective(&together), demo::FIRST_DAY);
    assert!(has_the_arrival(&together));
}
