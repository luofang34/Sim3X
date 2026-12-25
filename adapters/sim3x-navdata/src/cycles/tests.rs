use std::path::PathBuf;

use sim3x_avionics::navdata::NavDb;

use super::{cycles_in_force_blocking, window_of};
use crate::error::NavDataError;
use crate::fixtures::{Directory, Waypoint, waypoint_pack};
use crate::{Parts, Sim3xNavDb};

/// 09:01 UTC on 26 November 2026, 24 December 2026 and 21 January 2027.
const CHANGES: [i64; 3] = [1_795_683_660, 1_798_102_860, 1_800_522_060];
const DAY_S: i64 = 86_400;

/// Three cycles that follow each other, as they are published: from when until when.
const CYCLE_2612: [&str; 3] = ["2612", "2026-11-26T09:01:00Z", "2026-12-24T09:01:00Z"];
const CYCLE_2613: [&str; 3] = ["2613", "2026-12-24T09:01:00Z", "2027-01-21T09:01:00Z"];
const CYCLE_2701: [&str; 3] = ["2701", "2027-01-21T09:01:00Z", "2027-02-18T09:01:00Z"];

/// The folder `name` in `cycles` with what `manifest` says in it.
fn folder(cycles: &Directory, name: &str, manifest: &str) -> PathBuf {
    let folder = cycles.0.join(name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("manifest.json"), manifest).unwrap();
    folder
}

fn cycle(cycles: &Directory, [code, from, until]: [&str; 3]) -> PathBuf {
    let manifest = format!(
        r#"{{"airac_code": "{code}", "effective_from_utc": "{from}", "effective_until_utc": "{until}"}}"#
    );
    folder(cycles, from.split('T').next().unwrap(), &manifest)
}

#[test]
fn the_next_cycle_waits_until_its_minute() {
    let cycles = Directory::new("cycles-change");
    let [ended, now, next] = [CYCLE_2612, CYCLE_2613, CYCLE_2701].map(|it| cycle(&cycles, it));
    let chosen = |utc_s| cycles_in_force_blocking(&cycles.0, utc_s);
    let [_, christmas_eve, january] = CHANGES;
    for (utc_s, folder) in [
        (christmas_eve - 1, &ended),
        (christmas_eve, &now),
        (january - 7 * DAY_S, &now),
        (january - 1, &now),
        (january, &next),
        (january + 1, &next),
    ] {
        assert_eq!(chosen(utc_s), std::slice::from_ref(folder), "{utc_s}");
    }
}

#[test]
fn a_cycle_that_has_not_begun_is_never_chosen() {
    let cycles = Directory::new("cycles-ahead");
    let chosen = |utc_s| cycles_in_force_blocking(&cycles.0, utc_s);
    assert!(chosen(CHANGES[1]).is_empty());
    let next = cycle(&cycles, CYCLE_2701);
    assert!(chosen(CHANGES[2] - 1).is_empty());
    // One that has ended is still nearer to what holds today.
    let ended = cycle(&cycles, CYCLE_2612);
    assert_eq!(chosen(CHANGES[2] - 1), [ended]);
    assert_eq!(chosen(CHANGES[2]), [next]);
    let nowhere = cycles_in_force_blocking(&cycles.0.join("none"), CHANGES[2]);
    assert!(nowhere.is_empty());
}

/// The folder `name` with the cycle 2613 of `authority`, and what `correction` says of it.
fn edition(cycles: &Directory, name: &str, authority: &str, correction: &str) -> PathBuf {
    let [code, from, until] = CYCLE_2613;
    let manifest = format!(
        r#"{{"airac_code": "{code}", "effective_from_utc": "{from}", "effective_until_utc": "{until}",
        "upstream_nasr": {{"authority": "{authority}"}}{correction}}}"#
    );
    folder(cycles, name, &manifest)
}

/// Whatever the folders are called, and only within one cycle.
#[test]
fn the_later_correction_of_a_cycle_comes_first() {
    let cycles = Directory::new("cycles-corrected");
    let edition = |name, correction| edition(&cycles, name, "faa_nasr", correction);
    let tenth = edition(
        "a",
        r#", "correction": {"number": 10, "reason": "a coordinate"}"#,
    );
    let ninth = edition(
        "b",
        r#", "correction": {"number": 9, "reason": "a runway"}"#,
    );
    let published = edition("c", "");
    let chosen = |utc_s| cycles_in_force_blocking(&cycles.0, utc_s);
    assert_eq!(chosen(CHANGES[1]), [tenth, ninth, published]);
    let next = cycle(&cycles, CYCLE_2701);
    assert_eq!(chosen(CHANGES[2]), [next], "a cycle counts more");
}

/// What one authority corrects says nothing of the other's data.
#[test]
fn a_correction_does_not_change_the_order_of_two_authorities() {
    let cycles = Directory::new("cycles-authorities");
    let first = r#", "correction": {"number": 1, "reason": "a runway"}"#;
    let here = edition(&cycles, "a", "faa_nasr", "");
    let there = edition(&cycles, "b", "nav_canada", first);
    let chosen = || cycles_in_force_blocking(&cycles.0, CHANGES[1]);
    assert_eq!(chosen(), [here.clone(), there.clone()]);
    let corrected = edition(&cycles, "c", "faa_nasr", first);
    assert_eq!(chosen(), [corrected, here, there]);
}

/// The folder of a correction comes first, and what is damaged in it is taken from the next.
#[test]
fn a_damaged_correction_leaves_the_edition_before_it() {
    let cycles = Directory::new("cycles-damaged");
    let point = |ident| Waypoint(ident, 1, "DE", "DUPONT", [39.7, -75.6], 0, 0);
    let pack = waypoint_pack(&[point("DQO")], None);
    let published = edition(&cycles, "a", "faa_nasr", "");
    std::fs::write(published.join("nasr_waypoints.bin"), &pack).unwrap();
    let number = r#", "correction": {"number": 1, "reason": "a coordinate"}"#;
    let corrected = edition(&cycles, "b", "faa_nasr", number);
    let cut = &pack[..pack.len() - 3];
    std::fs::write(corrected.join("nasr_waypoints.bin"), cut).unwrap();
    let parts = Parts::find(&cycles_in_force_blocking(&cycles.0, CHANGES[1]));
    assert_eq!(parts.waypoints, Some(pack));
}

/// The crew sees on the database page that it has ended.
#[test]
fn without_one_in_force_the_last_that_ended_is_chosen_and_says_so() {
    let cycles = Directory::new("cycles-ended");
    cycle(&cycles, CYCLE_2612);
    let last = cycle(&cycles, CYCLE_2613);
    let station = Waypoint("ENO", 1, "DE", "Smyrna", [39.231_647, -75.515_969], 0, 0);
    let pack = waypoint_pack(&[station], None);
    std::fs::write(last.join("nasr_waypoints.bin"), pack).unwrap();
    let much_later = CHANGES[2] + 60 * DAY_S;
    let chosen = cycles_in_force_blocking(&cycles.0, much_later);
    assert_eq!(chosen, std::slice::from_ref(&last));
    let editions = Sim3xNavDb::from_parts_that_read(Parts::find(&[last])).editions();
    let fixes = editions.iter().find(|edition| edition.cycle == "2613");
    let expired = |utc_s: i64| fixes.map(|fixes| fixes.expired(utc_s as f64));
    assert_eq!(expired(CHANGES[2] - 1), Some(false));
    assert_eq!(expired(much_later), Some(true));
}

#[test]
fn a_folder_without_a_readable_manifest_is_no_cycle() {
    let cycles = Directory::new("cycles-broken");
    let whole = cycle(&cycles, CYCLE_2612);
    let named = |name| cycles.0.join(name);
    // Each would come last by its name, and none is in the way of the one that is whole.
    std::fs::create_dir_all(named("2026-12-24-a")).unwrap();
    folder(&cycles, "2026-12-24-b", "{\"airac_code\": ");
    folder(&cycles, "2026-12-24-c", r#"{"airac_code": "2613"}"#);
    for (name, from, until) in [
        ("2026-12-24-d", "2026-12-24", "2027-01-21"),
        (
            "2026-12-24-e",
            "2027-01-21T09:01:00Z",
            "2026-12-24T09:01:00Z",
        ),
    ] {
        let of_time =
            format!(r#"{{"effective_from_utc": "{from}", "effective_until_utc": "{until}"}}"#);
        folder(&cycles, name, &of_time);
    }
    cycles.write("2027-01-21", b"no folder");
    let chosen = cycles_in_force_blocking(&cycles.0, CHANGES[1]);
    assert_eq!(chosen, std::slice::from_ref(&whole));
    assert_eq!(window_of(&whole).unwrap(), [CHANGES[0], CHANGES[1]]);
    let wrong = |name| window_of(&named(name)).unwrap_err();
    assert!(matches!(wrong("2026-12-24-a"), NavDataError::NoManifest));
    for name in ["2026-12-24-b", "2026-12-24-c"] {
        assert!(matches!(wrong(name), NavDataError::Manifest { .. }));
    }
    for name in ["2026-12-24-d", "2026-12-24-e"] {
        assert!(matches!(wrong(name), NavDataError::Window { .. }));
        assert!(wrong(name).to_string().contains(name), "it says which");
    }
}
