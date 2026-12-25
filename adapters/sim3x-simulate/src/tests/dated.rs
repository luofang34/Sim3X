//! The first reading after the power came on says on which day the flight is.
//!
//! The flights here are of today. That the unit came on last in a cycle of 2040, and so begins
//! with the airports of that one, is what a flight on such a day leaves behind.

use sim_avionics_bay::Ground;
use sim3x_avionics::suite::fms::StoredCommand;
use sim3x_navdata::demo;
use tempfile::TempDir;

use super::disk::{in_folder, stored};
use super::*;

/// The first day of what the avionics fly with that is called `coverage`.
pub(super) fn effective(bench: &Bench, coverage: &str) -> String {
    let editions = deck(bench).unwrap().database().editions();
    let mut called = editions.into_iter();
    let called = called.find(|one| one.coverage == coverage);
    called.unwrap().effective
}

fn airports(bench: &Bench) -> String {
    effective(bench, "Airports and Runways")
}

/// A flight whose crew has a plan with an arrival, in use and stored, that the airports of
/// 2040 do not lead to.
fn with_an_arrival() -> (TempDir, Bench) {
    let folder = tempfile::tempdir().unwrap();
    demo::write_blocking(folder.path(), demo::AIRPORT).unwrap();
    let mut bench = n642sp(Options {
        data: vec![folder.path().to_owned()],
        ..in_folder(folder.path())
    });
    bench.enter_on_tablet(&["KPHL", demo::AIRPORT]);
    bench.attend();
    accept(&mut bench);
    let load = PlanCommand::Load {
        airport: demo::AIRPORT.to_owned(),
        key: demo::ARRIVAL.to_owned(),
        transition: None,
        activate: false,
    };
    fly(&mut bench, 0.2);
    for command in [load, PlanCommand::Stored(StoredCommand::Save(None))] {
        deck_mut(&mut bench)
            .command(Command::Plan(command))
            .unwrap();
    }
    assert!(has_the_arrival(&bench));
    assert_ne!(airports(&bench), demo::FIRST_DAY);
    (folder, bench)
}

fn has_the_arrival(bench: &Bench) -> bool {
    let fms = &suite(bench).fms;
    let arrives = |plan: &FlightPlan| {
        let loaded = plan.procedures.iter().any(|one| one.key == demo::ARRIVAL);
        loaded && plan.points().any(|point| point.ident == "ARLFT")
    };
    arrives(&fms.plan) && fms.stored.len() == 1 && fms.stored.iter().all(arrives)
}

/// Another flight begins, with the airports that a flight in 2040 has left the unit with.
fn begin_after_2040(bench: &mut Bench) {
    let deck = deck(bench).unwrap();
    assert!(deck.aboard.learn_time(demo::WITHIN_UTC_S, deck.database()));
    deck.aboard.read_database(&Ground::new(|_| None));
    bench.restart().unwrap();
    assert_eq!(airports(bench), demo::FIRST_DAY);
}

#[test]
fn a_flight_has_the_airports_and_the_plans_of_its_own_day() {
    let (folder, mut bench) = with_an_arrival();
    let now = airports(&bench);
    begin_after_2040(&mut bench);
    assert!(has_the_arrival(&bench), "the plans are as they were kept");
    fly(&mut bench, 0.2);
    assert_eq!(airports(&bench), now);
    assert!(has_the_arrival(&bench));
    let told = &suite(&bench).alerts.messages;
    assert!(
        told.iter()
            .all(|message| !message.text.contains("Procedures"))
    );
    bench.close();

    let mut again = n642sp(Options {
        data: vec![folder.path().to_owned()],
        ..in_folder(folder.path())
    });
    fly(&mut again, 0.2);
    assert!(has_the_arrival(&again), "the file has them too");
}

#[test]
fn a_flight_that_ends_before_its_first_reading_leaves_the_memory_as_it_was() {
    let (folder, mut bench) = with_an_arrival();
    begin_after_2040(&mut bench);
    let file = folder.path().join("memory.json");
    let kept = std::fs::read(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    bench.restart().unwrap();
    assert!(!file.exists(), "nothing was written, not even the same");
    std::fs::write(&file, &kept).unwrap();
    bench.close();
    assert_eq!(std::fs::read(&file).unwrap(), kept);
}

/// What the crew does before the first reading is not undone by it.
#[test]
fn a_plan_that_is_stored_before_the_first_reading_stays() {
    let (_folder, mut bench) = with_an_arrival();
    begin_after_2040(&mut bench);
    let copy = Command::Plan(PlanCommand::Stored(StoredCommand::Copy(0)));
    deck_mut(&mut bench).command(copy).unwrap();
    fly(&mut bench, 0.2);
    assert_eq!(stored(&bench), 2);
}
