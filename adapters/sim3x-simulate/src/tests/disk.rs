//! What the panel remembers from flight to flight, and from one run of the program to the
//! next.

use std::path::Path;

use sim3x_avionics::suite::fms::StoredCommand;

use super::*;
use crate::Keeps;

pub(super) fn in_folder(folder: &Path) -> Options {
    Options {
        keeps: Keeps::In(folder.to_owned()),
        ..Options::default()
    }
}

/// Gives the panel a route from the tablet, and has its crew fly it and store it.
pub(super) fn store_a_route(bench: &mut Bench) {
    bench.enter_on_tablet(&["KDOV", "KPHL"]);
    bench.attend();
    accept(bench);
    let save = Command::Plan(PlanCommand::Stored(StoredCommand::Save(None)));
    deck_mut(bench).command(save).unwrap();
    bench.enter_on_tablet(&["KDOV", "KPHL"]);
}

pub(super) fn stored(bench: &Bench) -> usize {
    suite(bench).fms.stored.len()
}

#[test]
fn a_flight_that_is_to_repeat_begins_with_nothing_remembered() {
    let mut bench = n642sp(Options::default());
    store_a_route(&mut bench);
    bench.restart().unwrap();
    assert_eq!((stored(&bench), on_panel(&bench).len()), (0, 0));
}

#[test]
fn a_stored_plan_outlives_the_flight_the_aircraft_and_the_program() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = n642sp(in_folder(folder.path()));
    store_a_route(&mut bench);
    bench.restart().unwrap();
    assert_eq!(stored(&bench), 1, "the next flight");
    bench.wear("n172sp").unwrap();
    fly(&mut bench, 0.1);
    assert!(deck(&bench).is_none());
    bench.wear("n642sp").unwrap();
    fly(&mut bench, 0.1);
    assert_eq!(stored(&bench), 1, "after a flight with dials");
    bench.close();

    let mut again = n642sp(in_folder(folder.path()));
    assert_eq!(stored(&again), 1, "the next run");
    assert_eq!(on_panel(&again), ["KDOV", "KPHL"]);
    fly(&mut again, 2.0);

    // Taken back to its beginning the flight still knows what it began with.
    again.rewind_fully().unwrap();
    assert_eq!(stored(&again), 1);
}

#[test]
fn a_route_that_only_the_panel_remembers_is_shown_on_the_tablet() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = n642sp(in_folder(folder.path()));
    store_a_route(&mut bench);
    bench.close();
    let mut again = n642sp(in_folder(folder.path()));
    again.attend();
    assert_eq!(again.tablet_route(), ["KDOV", "KPHL"]);
    assert_eq!(on_panel(&again), ["KDOV", "KPHL"]);
}

#[test]
fn the_aircraft_has_its_checklists_with_a_folder_that_is_new_and_without_any() {
    let new = tempfile::tempdir().unwrap();
    let used = tempfile::tempdir().unwrap();
    std::fs::create_dir(used.path().join("card")).unwrap();
    let nothing = Options {
        keeps: Keeps::Nothing,
        ..Options::default()
    };
    for (options, has) in [
        (Options::default(), true),
        (nothing, true),
        (in_folder(new.path()), true),
        (in_folder(used.path()), false),
    ] {
        let keeps = options.keeps.clone();
        let mut bench = n642sp(options);
        for flight in 0..2 {
            fly(&mut bench, 0.25);
            let suite = suite(&bench);
            let lists = has.then_some(&suite.aircraft.checklists);
            assert_eq!(suite.checks.lists(), lists, "{keeps:?}, flight {flight}");
            bench.restart().unwrap();
        }
    }
}

/// What a person puts on the card is found by the avionics that fly.
#[test]
fn a_file_put_on_the_card_is_listed_on_the_panel() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = n642sp(in_folder(folder.path()));
    std::fs::write(folder.path().join("card/WEEKEND.fpl"), "").unwrap();
    fly(&mut bench, 0.25);
    let card = &suite(&bench).fms.card;
    assert!(card.plans().eq(["WEEKEND.fpl"]), "{card:?}");
    let log = folder.path().join("card/data_log/log_0001.csv");
    assert!(std::fs::read_to_string(log).unwrap().lines().count() >= 2);
}
