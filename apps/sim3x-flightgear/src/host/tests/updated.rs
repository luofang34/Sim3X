//! Databases on the card of the unit.

use sim3x_avionics::command::{RadioCommand, TunerId};
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::suite::updates::{DatabaseCommand, Standing, UpdateOutcome};

use super::*;

const FILE: &str = "airspace_areas.json";

/// Flies until the avionics are `as_wanted`: the card is read beside the flight.
fn patiently(together: &mut Together, as_wanted: impl Fn(&Suite) -> bool) {
    let began = Instant::now();
    while !as_wanted(together.host.suite()) {
        assert!(began.elapsed() < PATIENCE, "it never came to that");
        together.fly(0.2);
    }
}

fn has_areas(host: &Host) -> bool {
    let editions = host.deck.database().editions();
    let areas = editions.iter().find(|one| one.coverage == "Airspace Areas");
    areas.is_some_and(|one| one.effective == "23-DEC-2026")
}

fn press(together: &Together, command: DatabaseCommand) {
    together.press(Command::Databases(command));
}

/// Installs all that is newer on the card, `file` as the last.
fn update(together: &mut Together, file: &str) {
    press(together, DatabaseCommand::UpdateAll);
    let installed = Standing::Ended(UpdateOutcome::Installed);
    patiently(together, |suite| suite.updates.standing(file) == installed);
}

/// Leaves the page, which starts the unit again: the avionics that come on know nothing of
/// an update.
fn finish(together: &mut Together, file: &str) {
    press(together, DatabaseCommand::Finish);
    patiently(together, |suite| {
        suite.updates.standing(file) == Standing::Offered
    });
}

#[test]
fn a_missing_obstacle_database_is_told_until_one_is_installed() {
    let folder = tempfile::tempdir().unwrap();
    let card = folder.path().join("unit/card");
    std::fs::create_dir_all(&card).unwrap();
    let missing = |together: &Together| {
        let messages = &together.host.suite().alerts.messages;
        let mut messages = messages.iter();
        messages.any(|message| message.text == "PFD1 obstacle database missing")
    };
    let mut together = Together::in_folder(folder);
    together.fly(1.0);
    assert!(missing(&together));
    let tower = format!(
        "  CURRENCY DATE = 12/21/26\n10-000123 O US DE {:<16} 39 45 30.00N 075 32 15.50W {:<18} \
         1 00310 00505 R 4 D M {:<14} A 2026123\n",
        "WILMINGTON", "TOWER", "1998AEA00512OE"
    );
    std::fs::write(card.join("DOF.DAT"), tower).unwrap();
    patiently(&mut together, |suite| suite.updates.has_newer());
    let at = LatLon::new(39.758, -75.537);
    assert!(together.host.deck.database().obstacles(at, 3.0).is_empty());
    update(&mut together, "DOF.DAT");
    finish(&mut together, "DOF.DAT");
    together.fly(1.0);
    assert!(!missing(&together));
    assert_eq!(together.host.deck.database().obstacles(at, 3.0).len(), 1);
}

#[test]
fn a_database_on_the_card_is_flown_with_after_the_crew_has_installed_it() {
    let folder = tempfile::tempdir().unwrap();
    let card = folder.path().join("unit/card");
    std::fs::create_dir_all(&card).unwrap();
    let areas = r#"{"effective":"2026/12/23","areas":[]}"#;
    std::fs::write(card.join(FILE), areas).unwrap();
    let mut together = Together::in_folder(folder);
    patiently(&mut together, |suite| suite.updates.waiting);
    assert_eq!(together.shown().updates.offered().len(), 1);

    let tune = RadioCommand::Active(TunerId::Com(0), 124_350);
    together.press(Command::Radio(tune));
    let tuned = |suite: &Suite| suite.radios.com[0].active_khz == 124_350;
    patiently(&mut together, tuned);
    update(&mut together, FILE);
    assert!(
        !has_areas(&together.host),
        "it flies with what it began with"
    );

    finish(&mut together, FILE);
    assert!(has_areas(&together.host));
    assert!(tuned(together.host.suite()), "the unit keeps its memory");
    // The device calls again, as a tablet does, and may fetch the new files.
    let began = Instant::now();
    while together.station.ended().is_none() {
        assert!(began.elapsed() < PATIENCE, "the device was not let go");
        // What still comes is of no use here.
        drop(together.station.latest_blocking(Duration::from_millis(40)));
    }
    together.call_again();
    patiently(&mut together, |suite| !suite.updates.offered().is_empty());
    let updates = together.shown().updates;
    assert!(updates.waiting, "the card is still in");
    assert!(!updates.has_newer());
}
