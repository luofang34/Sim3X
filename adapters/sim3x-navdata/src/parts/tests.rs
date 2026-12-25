use std::path::{Path, PathBuf};

use super::Parts;
use crate::Sim3xNavDb;
use crate::error::NavDataError;
use crate::fixtures::{Directory, Waypoint, waypoint_pack};

/// A sound pack of one waypoint, by whose name it is known again.
fn pack(ident: &str) -> Vec<u8> {
    waypoint_pack(
        &[Waypoint(ident, 1, "DE", "DUPONT", [39.7, -75.6], 0, 0)],
        None,
    )
}

/// A directory with `waypoints`, which its manifest says are the cycle 2613 of `authority` with
/// its correction `number`.
fn edition(name: &str, authority: &str, number: Option<u32>, waypoints: &[u8]) -> Directory {
    let directory = Directory::new(name);
    let correction = number.map_or_else(String::new, |number| {
        format!(r#", "correction": {{"number": {number}, "reason": "a coordinate"}}"#)
    });
    let manifest = format!(
        r#"{{"airac_code": "2613", "upstream_nasr": {{"authority": "{authority}"}}{correction}}}"#
    );
    directory.write("manifest.json", manifest.as_bytes());
    directory.write("nasr_waypoints.bin", waypoints);
    directory
}

/// The waypoints found in `directories`, as they are searched and the other way round.
fn found_both_ways(directories: [&Directory; 2]) -> [Option<Vec<u8>>; 2] {
    let [one, other] = directories.map(|it| it.0.clone());
    [[one.clone(), other.clone()], [other, one]].map(|order| Parts::find(&order).waypoints)
}

#[test]
fn each_part_comes_from_the_first_directory_that_has_it() {
    let (first, second) = (Directory::new("first"), Directory::new("second"));
    first.write("cifp_procedures.bin", b"first");
    second.write("cifp_procedures.bin", b"second");
    second.write("nasr_waypoints.bin", b"waypoints");
    // The cycle is that of the pack's own directory, not of the first one searched.
    first.write("manifest.json", br#"{"airac_code": "2610"}"#);
    second.write("manifest.json", br#"{"airac_code": "2611"}"#);
    let parts = Parts::find(&[first.0.clone(), second.0.clone()]);
    assert_eq!(parts.procedures.as_deref(), Some(&b"first"[..]));
    assert_eq!(parts.waypoints.as_deref(), Some(&b"waypoints"[..]));
    assert_eq!(parts.waypoint_cycle.as_deref(), Some("2611"));
    assert!(parts.airspace.is_none());
    assert!(parts.obstacles.is_none());
    assert!(parts.service_levels.is_none());
}

/// The published cycle can still lie in the directory that is searched first.
#[test]
fn a_correction_of_the_same_cycle_goes_before_the_first_directory() {
    let names = ["published", "corrected", "newer"];
    let [published, corrected, newer] = names.map(Directory::new);
    for (directory, manifest) in [
        (&published, r#"{"airac_code": "2613"}"#),
        (
            &corrected,
            r#"{"airac_code": "2613", "correction": {"number": 1, "reason": "a coordinate"}}"#,
        ),
        (
            &newer,
            r#"{"airac_code": "2701", "correction": {"number": 2, "reason": "a runway"}}"#,
        ),
    ] {
        directory.write("manifest.json", manifest.as_bytes());
    }
    published.write("nasr_waypoints.bin", &pack("FIRST"));
    corrected.write("nasr_waypoints.bin", &pack("AGAIN"));
    newer.write("nasr_waypoints.bin", &pack("NEWER"));
    published.write("cifp_procedures.bin", b"only here");
    let directories = [&published, &newer, &corrected].map(|it| it.0.clone());
    let parts = Parts::find(&directories);
    assert_eq!(parts.waypoints, Some(pack("AGAIN")));
    assert_eq!(parts.procedures.as_deref(), Some(&b"only here"[..]));
    let copied = Parts::files(&directories);
    assert!(copied.contains(&corrected.0.join("nasr_waypoints.bin")));
    // Another cycle is no correction of this one, whatever its number.
    let without = Parts::find(&directories[..2]);
    assert_eq!(without.waypoints, Some(pack("FIRST")));
}

#[test]
fn the_highest_correction_counts_in_any_order_of_the_directories() {
    let published = edition("order-published", "faa_nasr", None, &pack("FIRST"));
    let ninth = edition("order-ninth", "faa_nasr", Some(9), &pack("NINTH"));
    let tenth = edition("order-tenth", "faa_nasr", Some(10), &pack("TENTH"));
    for (earlier, later, name) in [
        (&published, &ninth, "NINTH"),
        (&published, &tenth, "TENTH"),
        (&ninth, &tenth, "TENTH"),
    ] {
        let found = found_both_ways([earlier, later]);
        assert_eq!(found, [Some(pack(name)), Some(pack(name))]);
    }
}

/// Two authorities number their cycles alike, and each corrects its own.
#[test]
fn a_correction_leaves_the_same_cycle_of_another_authority_alone() {
    let here = edition("authority-faa", "faa_nasr", None, &pack("HERE"));
    let there = edition("authority-nav", "nav_canada", Some(3), &pack("THERE"));
    let found = found_both_ways([&here, &there]);
    assert_eq!(found, [Some(pack("HERE")), Some(pack("THERE"))]);
    // Its own still goes before it, past the other one.
    let corrected = edition("authority-faa-1", "faa_nasr", Some(1), &pack("AGAIN"));
    let all = [&here, &there, &corrected].map(|it| it.0.clone());
    assert_eq!(Parts::find(&all).waypoints, Some(pack("AGAIN")));
}

/// It can be read well and be cut short, or not be what the sum beside it is of.
#[test]
fn a_damaged_correction_lets_the_sound_edition_serve() {
    let published = edition("sound", "faa_nasr", None, &pack("FIRST"));
    let whole = pack("AGAIN");
    let cut = whole.get(..whole.len() - 3).expect("it is longer");
    let cut_short = edition("damaged-cut", "faa_nasr", Some(1), cut);
    let other = edition("damaged-sum", "faa_nasr", Some(2), &whole);
    let sum = format!("{}  nasr_waypoints.bin\n", "0".repeat(64));
    other.write("nasr_waypoints.bin.sha256", sum.as_bytes());
    for damaged in [&cut_short, &other] {
        let found = found_both_ways([&published, damaged]);
        assert_eq!(found, [Some(pack("FIRST")), Some(pack("FIRST"))]);
        let directories = [damaged, &published].map(|it| it.0.clone());
        let files = Parts::files(&directories);
        assert!(files.contains(&published.0.join("nasr_waypoints.bin")));
        let db = Sim3xNavDb::new(Parts::find(&directories));
        assert!(db.is_ok(), "nothing damaged is left in it: {db:?}");
    }
    // Between the two there is one correction that is whole.
    let sound = edition("sound-1", "faa_nasr", Some(1), &pack("AGAIN"));
    let all = [&published, &sound, &other].map(|it| it.0.clone());
    assert_eq!(Parts::find(&all).waypoints, Some(pack("AGAIN")));
}

#[test]
fn a_manifest_is_taken_along_without_waypoints_too() {
    let (first, second) = (Directory::new("no-manifest"), Directory::new("areas"));
    first.write("airport_directory.bin", b"directory");
    second.write("airspace_areas.json", b"areas");
    let manifest = second.write("manifest.json", br#"{"airac_code": "2611"}"#);
    let directories = [first.0.clone(), second.0.clone()];
    let parts = Parts::find(&directories);
    assert_eq!(parts.area_cycle.as_deref(), Some("2611"));
    assert_eq!(parts.directory_cycle, None, "that beside it is what counts");
    assert!(Parts::files(&directories).contains(&manifest));
}

#[test]
fn nothing_is_found_where_there_is_nothing() {
    let parts = Parts::find(&[PathBuf::from("/no/such/directory")]);
    assert!(parts.waypoints.is_none() && parts.procedures.is_none());
    assert!(!parts.airports.is_empty(), "the airports are embedded");
}

#[test]
fn an_obstacle_file_is_taken_from_any_path() {
    let directory = Directory::new("obstacles");
    let path = directory.write("10-DE.Dat", b"text");
    let parts = Parts::default().with_obstacle_file(&path);
    let parts = parts.expect("the file is there");
    assert_eq!(parts.obstacles.as_deref(), Some(&b"text"[..]));

    let missing = Parts::default().with_obstacle_file(Path::new("/no/such/file"));
    let error = missing.expect_err("there is no such file");
    assert!(matches!(error, NavDataError::Read { .. }));
    assert!(error.to_string().contains("/no/such/file"), "{error}");
}

#[test]
fn the_files_a_find_reads_make_the_same_parts_elsewhere() {
    let (first, second) = (Directory::new("near"), Directory::new("far"));
    let elsewhere = Directory::new("elsewhere");
    first.write("cifp_procedures.bin", b"first");
    first.write("manifest.json", br#"{"airac_code": "2610"}"#);
    second.write("cifp_procedures.bin", b"second");
    second.write("nasr_waypoints.bin", b"waypoints");
    second.write("airport_surface.pmtiles", b"surfaces");
    second.write("airport_directory.bin", b"directory");
    second.write("manifest.json", br#"{"airac_code": "2611"}"#);
    let directories = [first.0.clone(), second.0.clone()];
    for path in Parts::files(&directories) {
        let name = path.file_name().and_then(|name| name.to_str());
        let name = name.expect("a name").to_owned();
        let mut names = Parts::file_names();
        names.extend(Parts::large_file_names());
        assert!(names.contains(&name));
        elsewhere.write(&name, &std::fs::read(&path).expect("it is there"));
    }
    let (here, there) = (
        Parts::find(&directories),
        Parts::find(std::slice::from_ref(&elsewhere.0)),
    );
    assert_eq!(here.procedures, there.procedures);
    assert_eq!(here.waypoints, there.waypoints);
    assert_eq!(here.waypoint_cycle, there.waypoint_cycle);
    assert_eq!(here.airport_directory.as_deref(), Some(&b"directory"[..]));
    assert_eq!(here.airport_directory, there.airport_directory);
    assert_eq!(here.directory_cycle.as_deref(), Some("2611"));
    assert_eq!(here.directory_cycle, there.directory_cycle);
    // Too large to be held in memory, it is known by its place.
    let near = second.0.join("airport_surface.pmtiles");
    assert_eq!(here.airport_surface, Some(near));
    let copied = elsewhere.0.join("airport_surface.pmtiles");
    assert_eq!(there.airport_surface, Some(copied));
}
