//! What is told of the databases in a folder, and which of them are refused.

use super::*;
use crate::fixtures::{
    Directory as Folder, Mark, Shelf, Waypoint, airport_directory, airspace_archive, delaware_pack,
    surface_archive, waypoint_pack,
};

/// A file of one obstacle.
fn obstacles() -> String {
    format!(
        "  CURRENCY DATE = 11/26/26\n10-000123 O US DE {:<16} 39 45 30.00N 075 32 15.50W {:<18} \
         1 00310 00505 R 4 D M {:<14} A 2026123\n",
        "WILMINGTON", "TOWER", "1998AEA00512OE"
    )
}

fn waypoints() -> Vec<u8> {
    let point = |ident| Waypoint(ident, 1, "DE", "DUPONT", [39.7, -75.6], 0, 0);
    waypoint_pack(&[point("DQO"), point("ENO")], None)
}

/// The text of `records` records of an approach, whose heading tells of `told`.
fn levels(cycle: &str, told: usize, records: usize) -> String {
    let mut record = " ".repeat(132);
    for (at, words) in [(4, "P"), (6, "KILGK6FR01"), (19, "R"), (38, "2WALPV")] {
        record.replace_range(at..at + words.len(), words);
    }
    let heading = format!("HDR01FAACIFP18      001P0132{told:07}{cycle}\r\n");
    heading + &format!("{record}\r\n").repeat(records)
}

/// A card with one database of every sort there is a small one of.
fn card(name: &str) -> Folder {
    let folder = Folder::new(name);
    folder.write("nasr_waypoints.bin", &waypoints());
    folder.write("manifest.json", br#"{"airac_code": "2612"}"#);
    folder.write("cifp_procedures.bin", &delaware_pack());
    let shelf = Shelf {
        corners: [39.5, -75.8, 39.9, -75.4],
        words: vec![("name", "WILMINGTON"), ("class", "D")],
        numbers: Vec::new(),
    };
    folder.write("airspace.pmtiles", &airspace_archive(&[shelf]));
    let taxiway = Mark {
        layer: "taxiways",
        words: vec![("ident", "A")],
        shape: 2,
        points: vec![[39.67, -75.60], [39.68, -75.61]],
    };
    folder.write("airport_surface.pmtiles", &surface_archive(&[taxiway]));
    let directory = airport_directory(&[("ILG", r#"{"name":"NEW CASTLE","facts":[]}"#)], None);
    folder.write("airport_directory.bin", &directory);
    folder.write(
        "airspace_areas.json",
        br#"{"effective":"2026/12/23","areas":[]}"#,
    );
    folder.write("DOF.DAT", obstacles().as_bytes());
    folder.write("notes.txt", b"no database");
    folder
}

#[test]
fn a_card_tells_its_databases_beside_those_aboard() {
    let (card, aboard) = (card("offered"), Folder::new("offered-aboard"));
    aboard.write("nasr_waypoints.bin", &waypoints());
    aboard.write("flightbag_nasr_manifest.json", br#"{"airac_code": "2611"}"#);
    aboard.write("cifp_procedures.bin", b"no pack");
    let directories = [Folder::new("offered-empty").0.clone(), aboard.0.clone()];
    let offered = DatabaseFile::offered_blocking(&card.0, &directories);
    let told: Vec<_> = offered
        .iter()
        .map(|one| {
            let days = one.on_card.as_ref().map(|issue| &issue.edition);
            let days = days.map(|day| (day.cycle.as_str(), day.effective.as_str()));
            (one.coverage.as_str(), days)
        })
        .collect();
    let october = Some(("2611", "29-OCT-2026"));
    assert_eq!(
        told,
        [
            ("Navaids and Fixes", Some(("2612", "26-NOV-2026"))),
            ("Procedures and Airways", october),
            ("Airspace", october),
            ("Airspace Areas", Some(("2612", "23-DEC-2026"))),
            ("Airport Taxiways", Some(("2612", "26-NOV-2026"))),
            ("Obstacles", Some(("", "26-NOV-2026"))),
            ("Airport Directory", Some(("2612", "26-NOV-2026"))),
        ]
    );
    let waypoints = &offered[0];
    let old = waypoints.aboard.as_ref().map(|issue| &issue.edition.cycle);
    assert_eq!(old.map(String::as_str), Some("2611"));
    assert!(waypoints.is_newer());
    // One that cannot be read is as good as none.
    assert_eq!(offered[1].aboard, None);
    assert!(offered[1].is_newer());
}

#[test]
fn the_airports_of_the_program_are_aboard_where_there_is_no_file_of_them() {
    let (card, aboard) = (Folder::new("airports"), Folder::new("airports-aboard"));
    let pack = sim_scenery::builtin_airport_database().to_pack_bytes();
    let pack = pack.expect("the airports make a pack");
    card.write("global_airports.bin", &pack);
    let offered = DatabaseFile::offered_blocking(&card.0, std::slice::from_ref(&aboard.0));
    let [airports] = offered.as_slice() else {
        panic!("{offered:?}")
    };
    let edition = |issue: &Option<Issue>| issue.as_ref().map(|issue| issue.edition.clone());
    assert_eq!(edition(&airports.on_card), edition(&airports.aboard));
    assert!(airports.is_current(), "they are the same");
    let parts = crate::Parts::find(std::slice::from_ref(&card.0));
    assert_eq!(
        parts.airports.len(),
        sim_scenery::builtin_airport_database().len()
    );
}

/// Airports of the program, effective on `day`.
fn airports(day: [u16; 3]) -> Arc<AirportDatabase> {
    let mut records = sim_scenery::builtin_airport_database().records().to_vec();
    records.truncate(3);
    for record in &mut records {
        record.effective_ymd = day;
    }
    Arc::new(AirportDatabase::from_records(records))
}

/// When the cycle of `airports` begins.
fn begins(airports: &AirportDatabase) -> i64 {
    let edition = editions::of_airports(airports);
    let begins = edition.and_then(|edition| edition.effective_utc_s);
    begins.expect("a cycle")
}

#[test]
fn the_newer_airports_are_used_as_soon_as_they_are_in_force() {
    let [older, newer] = [[2026, 11, 26], [2026, 12, 24]].map(airports);
    let begins = begins(&newer);
    let used = |file: &Arc<_>, embedded: &Arc<_>, now| {
        parts::in_force([Arc::clone(file), Arc::clone(embedded)], now)
    };
    for (now, wanted) in [(begins - 1, &older), (begins, &newer)] {
        assert!(Arc::ptr_eq(&used(&newer, &older, now), wanted), "{now}");
        assert!(Arc::ptr_eq(&used(&older, &newer, now), wanted), "{now}");
    }
}

#[test]
fn older_airports_of_a_file_do_not_stand_for_those_in_use() {
    let (card, aboard) = (Folder::new("newer"), Folder::new("older-aboard"));
    let write = |folder: &Folder, day| {
        let pack = airports(day).to_pack_bytes().expect("a pack");
        folder.write("global_airports.bin", &pack);
    };
    write(&card, [2040, 1, 5]);
    write(&aboard, [2020, 1, 2]);
    let offered = DatabaseFile::offered_blocking(&card.0, std::slice::from_ref(&aboard.0));
    let shown = offered[0].aboard.as_ref().map(|issue| &issue.edition);
    let embedded = editions::of_airports(sim_scenery::builtin_airport_database());
    assert_eq!(shown, embedded.as_ref());
    assert!(offered[0].is_newer());
    let used = |folder: &Folder, utc_s| {
        let parts = crate::Parts::find_on(std::slice::from_ref(&folder.0), utc_s);
        editions::of_airports(&parts.airports)
    };
    // The date of the flight counts, and not the one it is flown on.
    let begins = begins(&airports([2040, 1, 5]));
    assert_eq!(used(&aboard, begins), embedded);
    assert_eq!(used(&card, begins - 1), embedded);
    assert_eq!(
        used(&card, begins),
        offered[0]
            .on_card
            .as_ref()
            .map(|issue| issue.edition.clone())
    );
}

#[test]
fn a_database_that_is_cut_short_is_refused() {
    let card = card("cut");
    for name in [
        "nasr_waypoints.bin",
        "cifp_procedures.bin",
        "airspace.pmtiles",
        "airport_surface.pmtiles",
        "airport_directory.bin",
        "airspace_areas.json",
        "DOF.DAT",
    ] {
        let database = DatabaseFile::called(name).expect("a database");
        let whole = database.check_blocking(&card.0);
        assert!(whole.is_ok(), "{name}: {whole:?}");
        let bytes = std::fs::read(card.0.join(name)).expect("it is there");
        for left in [bytes.len() - 3, bytes.len() / 2, 3, 0] {
            card.write(name, &bytes[..left]);
            let cut = database.check_blocking(&card.0);
            assert!(cut.is_err(), "{left} bytes of {name}: {cut:?}");
        }
        card.write(name, &bytes);
    }
    assert_eq!(DatabaseFile::called("notes.txt"), None);
}

#[test]
fn obstacles_cut_off_after_a_line_are_refused_by_the_sum_beside_them() {
    /// The SHA-256 of a file with the record of `obstacles` twice.
    const SUM: &str = "121e83fbb7a28d64d18be677bebb2d309d7f2527dc31d32f402905edaa687368";
    let card = card("sums");
    let database = DatabaseFile::called("DOF.DAT").expect("a database");
    let cut = obstacles();
    let record = cut.lines().last().expect("a record");
    let whole = format!("{cut}{record}\n");
    let unseen = database.check_blocking(&card.0);
    assert!(unseen.is_ok(), "the file itself does not tell: {unseen:?}");
    card.write("DOF.DAT.sha256", format!("{SUM}  DOF.DAT\n").as_bytes());
    let refused = database.check_blocking(&card.0);
    assert!(
        matches!(refused, Err(NavDataError::Sum { .. })),
        "{refused:?}"
    );
    card.write("DOF.DAT", whole.as_bytes());
    let accepted = database.check_blocking(&card.0);
    assert!(accepted.is_ok(), "{accepted:?}");
    let names = database.files_blocking(&card.0).into_iter();
    let names: Vec<_> = names.map(|(_, name)| name).collect();
    assert_eq!(names, ["DOF.DAT", "DOF.DAT.sha256"], "the copy is checked");
}

#[test]
fn procedures_bring_the_levels_of_their_own_cycle() {
    let card = Folder::new("levels");
    card.write("cifp_procedures.bin", &delaware_pack());
    let procedures = DatabaseFile::called("cifp_procedures.bin").expect("a database");
    let own = procedures.check_blocking(&card.0).expect("a pack").cycle;
    let names = |card: &Folder| {
        let files = procedures.files_blocking(&card.0).into_iter();
        files.map(|(_, name)| name).collect::<Vec<_>>()
    };
    assert_eq!(names(&card), ["cifp_procedures.bin"]);
    card.write("FAACIFP18", levels("2001", 2, 2).as_bytes());
    assert_eq!(names(&card), ["cifp_procedures.bin"], "of another cycle");
    card.write("FAACIFP18", levels(&own, 2, 2).as_bytes());
    assert_eq!(names(&card), ["cifp_procedures.bin", "FAACIFP18"]);
    let whole = procedures.check_blocking(&card.0);
    assert!(whole.is_ok(), "{whole:?}");
    // Its heading tells of more records than there are.
    card.write("FAACIFP18", levels(&own, 3, 2).as_bytes());
    let cut = procedures.check_blocking(&card.0);
    assert!(matches!(cut, Err(NavDataError::CutShort { .. })), "{cut:?}");
}

#[test]
fn what_does_not_say_its_cycle_brings_the_manifest_that_does() {
    let card = card("manifest");
    for name in [
        "nasr_waypoints.bin",
        "airspace_areas.json",
        "airport_directory.bin",
    ] {
        let database = DatabaseFile::called(name).expect("a database");
        let files = [name, "manifest.json"].map(|name| (card.0.join(name), name.to_owned()));
        assert_eq!(database.files_blocking(&card.0), files);
    }
}
