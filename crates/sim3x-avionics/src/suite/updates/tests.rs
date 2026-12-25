//! What the crew can do with the databases on the card, and what the host does for it.

use alloc::borrow::ToOwned;
use alloc::vec;
use alloc::vec::Vec;

use super::*;
use crate::command::Command;
use crate::demo::Flier;

/// The first day of a cycle, seconds since 1970, and the days of one.
const FIRST: i64 = 1_798_000_000;
const CYCLE_S: i64 = 28 * 86_400;

fn issue(cycle: Option<i64>, bytes: u64) -> Issue {
    Issue {
        edition: Edition {
            effective_utc_s: cycle.map(|number| FIRST + number * CYCLE_S),
            ..Edition::default()
        },
        bytes,
    }
}

fn offered(file: &str, on_card: Option<Issue>, aboard: Option<Issue>) -> Offered {
    Offered {
        file: file.to_owned(),
        coverage: file.to_owned(),
        holds: Holds::Navigation,
        on_card,
        aboard,
    }
}

/// One that is newer, one that is not aboard, one that is not newer, and a damaged one.
fn card() -> DatabaseSlot {
    DatabaseSlot::Card(vec![
        offered("newer", Some(issue(Some(1), 5)), Some(issue(Some(0), 5))),
        offered("absent", Some(issue(Some(1), 5)), None),
        offered("same", Some(issue(Some(1), 5)), Some(issue(Some(1), 9))),
        offered("damaged", None, Some(issue(Some(0), 5))),
    ])
}

/// A unit, and the commands it takes.
struct Unit(Flier);

impl Unit {
    fn with(slot: DatabaseSlot) -> Self {
        let mut unit = Self(Flier::touring());
        unit.ask(DatabaseCommand::Slot(slot)).unwrap();
        unit
    }

    fn ask(&mut self, command: DatabaseCommand) -> Result<(), Refusal> {
        self.0.ask(Command::Databases(command))
    }

    fn updates(&self) -> &Updates {
        &self.0.suite.updates
    }

    fn standings(&self) -> Vec<Standing> {
        let files = ["newer", "absent", "same", "damaged"];
        files.map(|file| self.updates().standing(file)).to_vec()
    }
}

#[test]
fn the_newer_of_two_databases_is_known_by_its_first_day_or_else_by_its_size() {
    let newer = |card: Issue, aboard: Issue| offered("", Some(card), Some(aboard)).is_newer();
    assert!(newer(issue(Some(1), 5), issue(Some(0), 5)));
    assert!(!newer(issue(Some(0), 5), issue(Some(1), 5)));
    assert!(!newer(issue(Some(1), 5), issue(Some(1), 9)));
    assert!(newer(issue(Some(0), 5), issue(None, 5)), "it tells no day");
    assert!(!newer(issue(None, 5), issue(Some(0), 5)));
    assert!(!newer(issue(None, 5), issue(None, 5)), "it is the same");
    assert!(newer(issue(None, 5), issue(None, 9)));
    assert!(offered("", Some(issue(None, 5)), None).is_newer());
    assert!(!offered("", None, None).is_newer(), "it cannot be read");

    let outdated = |card: Issue, aboard: Issue| offered("", Some(card), Some(aboard)).is_outdated();
    assert!(outdated(issue(Some(0), 5), issue(Some(1), 5)));
    assert!(!outdated(issue(Some(1), 5), issue(Some(1), 9)));
    assert!(!outdated(issue(Some(1), 5), issue(Some(0), 5)));
}

#[test]
fn the_page_waits_for_the_crew_only_with_a_card_that_was_in_as_power_came_on() {
    let unit = Unit(Flier::touring());
    assert_eq!(unit.updates().slot, DatabaseSlot::Unknown);
    assert!(!unit.updates().waiting);
    let mut unit = Unit::with(card());
    assert!(unit.updates().waiting);
    unit.ask(DatabaseCommand::Finish).unwrap();
    assert!(!unit.updates().waiting);
    assert!(!unit.updates().restart, "nothing was installed");
    unit.ask(DatabaseCommand::Slot(DatabaseSlot::Empty))
        .unwrap();
    unit.ask(DatabaseCommand::Slot(card())).unwrap();
    assert!(!unit.updates().waiting, "it was put in later");

    for slot in [
        DatabaseSlot::Empty,
        DatabaseSlot::Fixed,
        DatabaseSlot::Card(Vec::new()),
    ] {
        let mut unit = Unit::with(slot);
        assert!(!unit.updates().waiting);
        unit.ask(DatabaseCommand::Slot(card())).unwrap();
        assert!(!unit.updates().waiting, "it was put in later");
    }
}

#[test]
fn all_that_are_newer_are_installed_one_after_the_other() {
    use Standing::{Copying, Ended, Offered as Only, Waiting};
    use UpdateOutcome::{Damaged, Installed};
    let mut unit = Unit::with(card());
    assert_eq!(unit.updates().wanted(), None);
    assert!(unit.updates().has_newer());
    unit.ask(DatabaseCommand::UpdateAll).unwrap();
    assert!(!unit.updates().has_newer(), "all are asked for");
    assert_eq!(unit.updates().wanted(), Some("newer"));
    assert_eq!(unit.standings(), [Copying(0), Waiting, Only, Only]);
    unit.ask(DatabaseCommand::Copied(40)).unwrap();
    assert_eq!(unit.standings(), [Copying(40), Waiting, Only, Only]);

    // The crew cannot leave with a database half copied, and is told why.
    let busy = Err(PlanRefusal::CardBusy.into());
    assert_eq!(unit.ask(DatabaseCommand::Finish), busy);
    assert!(unit.updates().waiting && !unit.updates().restart);

    unit.ask(DatabaseCommand::Ended(Installed)).unwrap();
    assert_eq!(unit.updates().wanted(), Some("absent"));
    assert_eq!(unit.updates().left(), 1);
    assert_eq!(unit.standings(), [Ended(Installed), Copying(0), Only, Only]);
    unit.ask(DatabaseCommand::Ended(Damaged)).unwrap();
    let ended = [Ended(Installed), Ended(Damaged), Only, Only];
    assert_eq!(unit.standings(), ended);
    assert_eq!(unit.updates().wanted(), None);
    // Nothing more is under way that could end.
    unit.ask(DatabaseCommand::Ended(Installed)).unwrap();
    assert_eq!(unit.standings(), ended);

    unit.ask(DatabaseCommand::Finish).unwrap();
    assert!(unit.updates().restart);
}

#[test]
fn what_was_installed_is_offered_again_only_when_the_card_has_a_newer_one() {
    let slot = |on_card: i64, aboard: i64| {
        let issues = [on_card, aboard].map(|day| Some(issue(Some(day), 5)));
        let [on_card, aboard] = issues;
        DatabaseSlot::Card(vec![offered("a", on_card, aboard)])
    };
    let mut unit = Unit::with(slot(2, 1));
    unit.ask(DatabaseCommand::UpdateAll).unwrap();
    let ended = DatabaseCommand::Ended;
    unit.ask(ended(UpdateOutcome::Installed)).unwrap();
    assert!(!unit.updates().has_newer(), "before the host has compared");
    let nothing = Err(Refusal::NoSuchItem);
    assert_eq!(unit.ask(DatabaseCommand::UpdateAll), nothing);
    unit.ask(DatabaseCommand::Slot(slot(2, 2))).unwrap();
    assert!(!unit.updates().has_newer());
    unit.ask(DatabaseCommand::Slot(slot(3, 2))).unwrap();
    assert!(unit.updates().has_newer(), "of another card");
    assert_eq!(unit.updates().standing("a"), Standing::Offered);
    assert!(unit.updates().has_installed(), "the unit is to start again");
}

#[test]
fn a_file_that_proved_damaged_is_offered_again_only_when_another_is_in_its_place() {
    let slot = |bytes| {
        let on_card = Some(issue(Some(2), bytes));
        DatabaseSlot::Card(vec![offered("a", on_card, Some(issue(Some(1), 9)))])
    };
    let update = || DatabaseCommand::Update("a".to_owned());
    let refused = |unit: &mut Unit| {
        for command in [DatabaseCommand::UpdateAll, update()] {
            assert_eq!(unit.ask(command), Err(Refusal::NoSuchItem));
        }
        !unit.updates().has_newer()
    };
    let ended = Standing::Ended(UpdateOutcome::Damaged);
    let mut unit = Unit::with(slot(5));
    let fail = |unit: &mut Unit| {
        unit.ask(update()).unwrap();
        unit.ask(DatabaseCommand::Ended(UpdateOutcome::Damaged))
            .unwrap();
    };
    fail(&mut unit);
    assert!(refused(&mut unit));
    // The host looks at the card again after each copy.
    unit.ask(DatabaseCommand::Slot(slot(5))).unwrap();
    assert!(refused(&mut unit));
    assert_eq!(unit.updates().standing("a"), ended);

    unit.ask(DatabaseCommand::Slot(slot(6))).unwrap();
    assert!(unit.updates().has_newer(), "it is another file");
    fail(&mut unit);
    for slot in [DatabaseSlot::Empty, slot(6)] {
        unit.ask(DatabaseCommand::Slot(slot)).unwrap();
    }
    assert!(unit.updates().has_newer(), "the card was out");
}

#[test]
fn one_database_is_installed_by_itself_and_again_when_asked() {
    let mut unit = Unit::with(card());
    let update = |file: &str| DatabaseCommand::Update(file.to_owned());
    unit.ask(update("same")).unwrap();
    unit.ask(update("same")).unwrap();
    assert_eq!(unit.updates().left(), 1, "it was asked for before");
    let failed = UpdateOutcome::CardFault;
    unit.ask(DatabaseCommand::Ended(failed)).unwrap();
    assert_eq!(unit.updates().standing("same"), Standing::Ended(failed));
    assert!(!unit.updates().has_installed());
    unit.ask(update("same")).unwrap();
    assert_eq!(unit.updates().standing("same"), Standing::Copying(0));
    unit.ask(DatabaseCommand::Ended(UpdateOutcome::Installed))
        .unwrap();
    assert!(unit.updates().has_installed());

    for file in ["damaged", "nowhere"] {
        assert_eq!(unit.ask(update(file)), Err(Refusal::NoSuchItem), "{file}");
    }
    assert_eq!(unit.updates().wanted(), None);
}

#[test]
fn nothing_is_installed_without_a_card() {
    let mut unit = Unit::with(DatabaseSlot::Empty);
    let absent = Err(PlanRefusal::NoCard.into());
    assert_eq!(unit.ask(DatabaseCommand::UpdateAll), absent);
    let told = &unit.0.suite.alerts.messages[0].text;
    assert_eq!(told, "No memory card");
    let one = DatabaseCommand::Update("newer".to_owned());
    assert_eq!(unit.ask(one), absent);
    unit.ask(DatabaseCommand::Slot(DatabaseSlot::Fixed))
        .unwrap();
    let nothing = unit.ask(DatabaseCommand::UpdateAll);
    assert_eq!(nothing, Err(Refusal::NoSuchItem));
}

/// A display without power installs nothing more. What was installed it uses once it starts,
/// also the one that was under way.
#[test]
fn a_display_that_starts_again_uses_what_was_installed() {
    for ended in [UpdateOutcome::Installed, UpdateOutcome::Damaged] {
        let mut unit = Unit::with(card());
        unit.ask(DatabaseCommand::UpdateAll).unwrap();
        unit.0.send(Command::RestartDisplay);
        unit.0.fly(1.0);
        assert_eq!(unit.updates().wanted(), None);
        unit.ask(DatabaseCommand::Copied(90)).unwrap();
        unit.ask(DatabaseCommand::Ended(ended)).unwrap();
        for crew in [DatabaseCommand::UpdateAll, DatabaseCommand::Finish] {
            assert_eq!(unit.ask(crew), Err(Refusal::UnitSilent));
        }
        unit.0.fly(30.0);
        assert!(unit.0.suite.status.display.is_on());
        assert_eq!(unit.updates().restart, ended == UpdateOutcome::Installed);
    }
}
