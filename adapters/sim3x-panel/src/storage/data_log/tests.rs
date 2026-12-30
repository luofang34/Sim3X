use std::path::Path;

use sim3x_avionics::demo::Flier;

use super::*;

fn lines(card: &Path, file: &str) -> Vec<String> {
    let text = std::fs::read_to_string(card.join("data_log").join(file)).unwrap();
    text.lines().map(str::to_owned).collect()
}

fn files(card: &Path) -> usize {
    std::fs::read_dir(card.join("data_log")).map_or(0, Iterator::count)
}

#[test]
fn a_row_is_written_every_second_under_the_names_of_the_values() {
    let card = tempfile::tempdir().unwrap();
    let mut log = DataLog::new(card.path());
    let mut flier = Flier::touring();
    for _ in 0..300 {
        flier.fly(0.1);
        log.step_blocking(&flier.suite).unwrap();
    }
    let written = lines(card.path(), "log_0001.csv");
    assert!(
        (29..=32).contains(&written.len()),
        "{} lines in 30 s",
        written.len()
    );
    assert_eq!(written[0], flier.suite.log_row().header());
    let values = written[0].split(',').count();
    assert!(written.iter().all(|line| line.split(',').count() == values));
}

#[test]
fn power_that_comes_on_again_begins_another_file() {
    let card = tempfile::tempdir().unwrap();
    let mut log = DataLog::new(card.path());
    for _ in 0..2 {
        let mut flier = Flier::touring();
        flier.fly(3.0);
        log.step_blocking(&flier.suite).unwrap();
        flier.fly(3.0);
        log.step_blocking(&flier.suite).unwrap();
    }
    assert_eq!(files(card.path()), 2);
    assert_eq!(lines(card.path(), "log_0002.csv").len(), 3);
    // What an earlier run has written is left alone.
    let mut later = DataLog::new(card.path());
    later.step_blocking(&Flier::touring().suite).unwrap();
    assert_eq!(files(card.path()), 3);
}

/// Flies on for ten seconds, and gives how often it was told that nothing is logged.
fn fly_on(log: &mut DataLog, flier: &mut Flier) -> usize {
    let told = (0..10).filter(|_| {
        flier.fly(1.0);
        log.step_blocking(&flier.suite).is_err()
    });
    told.count()
}

#[test]
fn a_card_that_is_inserted_later_begins_another_file_and_none_is_made_without_one() {
    let slot = tempfile::tempdir().unwrap();
    let (card, pocket) = (slot.path().join("card"), slot.path().join("pocket"));
    std::fs::create_dir(&card).unwrap();
    let mut log = DataLog::new(&card);
    let mut flier = Flier::touring();
    fly_on(&mut log, &mut flier);
    let first = lines(&card, "log_0001.csv").len();
    std::fs::rename(&card, &pocket).unwrap();
    assert_eq!(fly_on(&mut log, &mut flier), 0, "no card is no fault");
    assert!(!card.exists());
    assert_eq!(lines(&pocket, "log_0001.csv").len(), first);
    std::fs::rename(&pocket, &card).unwrap();
    fly_on(&mut log, &mut flier);
    assert_eq!(files(&card), 2);
    assert_eq!(lines(&card, "log_0001.csv").len(), first);
    let later = lines(&card, "log_0002.csv");
    assert!(later.len() > 5 && later[0] == flier.suite.log_row().header());
}

#[test]
fn a_card_that_is_changed_between_two_rows_has_a_file_of_its_own() {
    let slot = tempfile::tempdir().unwrap();
    let (card, pocket) = (slot.path().join("card"), slot.path().join("pocket"));
    std::fs::create_dir(&card).unwrap();
    let mut log = DataLog::new(&card);
    let mut flier = Flier::touring();
    fly_on(&mut log, &mut flier);
    let first = lines(&card, "log_0001.csv").len();
    std::fs::rename(&card, &pocket).unwrap();
    std::fs::create_dir(&card).unwrap();
    assert_eq!(fly_on(&mut log, &mut flier), 0);
    assert_eq!(lines(&pocket, "log_0001.csv").len(), first);
    let other = lines(&card, "log_0001.csv");
    assert!(other.len() > 5 && other[0] == flier.suite.log_row().header());
}

#[test]
fn a_full_card_is_told_once_and_an_empty_one_in_its_place_is_written_to() {
    let slot = tempfile::tempdir().unwrap();
    let (card, pocket) = (slot.path().join("card"), slot.path().join("pocket"));
    std::fs::create_dir_all(card.join("data_log")).unwrap();
    for number in 1..=FILES {
        let path = card.join("data_log").join(format!("log_{number:04}.csv"));
        std::fs::write(path, "").unwrap();
    }
    let mut log = DataLog::new(&card);
    let mut flier = Flier::touring();
    let refused = log.step_blocking(&flier.suite);
    assert!(matches!(refused, Err(DataLogError::Full(_))));
    assert_eq!(fly_on(&mut log, &mut flier), 0);
    std::fs::rename(&card, &pocket).unwrap();
    fly_on(&mut log, &mut flier);
    std::fs::create_dir(&card).unwrap();
    assert_eq!(fly_on(&mut log, &mut flier), 0);
    assert_eq!(files(&card), 1);
}

#[test]
fn a_file_where_the_folder_should_be_is_reported() {
    let card = tempfile::tempdir().unwrap();
    std::fs::write(card.path().join("data_log"), "").unwrap();
    let begun = DataLog::new(card.path()).step_blocking(&Flier::touring().suite);
    assert!(matches!(begun, Err(DataLogError::Begin { .. })));
}

#[test]
fn disabled_data_logging_writes_no_file() {
    let card = tempfile::tempdir().unwrap();
    let mut flier = Flier::touring();
    flier.suite.logs.data_logging = false;
    let mut log = DataLog::new(card.path());
    assert!(log.step_blocking(&flier.suite).is_ok());
    assert_eq!(fly_on(&mut log, &mut flier), 0);
    assert_eq!(files(card.path()), 0);
}
