//! What a database is asked for by the rules of the navigator (190-01004-03 Rev. P, table 8-7,
//! 8-8 and 8-10), and what of it lies at the pointer (sec. 5.5 and 8.2).

use std::vec::Vec;

use sim3x_avionics::demo::FIELD;
use sim3x_avionics::navdata::{AirwayLevel, Around, Ident, NavPoint, Wanted as _};
use sim3x_navigator::{AirspacesBelow, MapAirways, MapRange, MapSetup, MapShows};

use super::*;
use crate::stations::MapRules;

/// What the demonstration country has round its airport on a map with a scale of `range` that
/// reaches 60 nautical miles, with this `change` to how the crew has it.
fn around(range: MapRange, change: fn(&mut MapSetup)) -> Around<MapRules> {
    let mut setup = MapSetup::default();
    change(&mut setup);
    let rules = MapRules::from(MapShows::new(setup, range));
    let mut around = Around::default();
    around.refresh((FIELD, 60.0), rules, &World::country(), 0.0);
    around
}

fn sorted<'a>(names: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut names: Vec<&str> = names.collect();
    names.sort_unstable();
    names.dedup();
    names
}

fn idents<'a>(points: impl Iterator<Item = &'a NavPoint>) -> Vec<&'a str> {
    sorted(
        points
            .map(|point| -> &Ident { &point.ident })
            .map(|ident| &**ident),
    )
}

fn navaids(around: &Around<MapRules>) -> Vec<&str> {
    idents(around.navaids.iter().map(|mark| &mark.point))
}

fn airports(around: &Around<MapRules>) -> Vec<&str> {
    idents(around.marks.iter().map(|mark| &mark.point))
}

fn airspaces(around: &Around<MapRules>) -> Vec<&str> {
    sorted(around.airspaces.iter().map(|space| space.name.as_str()))
}

#[test]
fn each_kind_of_navaid_goes_by_its_own_line() {
    let without_beacons = |setup: &mut MapSetup| setup.aviation.beacons = None;
    let without_ranges = |setup: &mut MapSetup| setup.aviation.vors = None;
    let all = around(MapRange::Nm4, |_| {});
    let ranges = around(MapRange::Nm4, without_beacons);
    let beacons = around(MapRange::Nm4, without_ranges);
    let [all, ranges, beacons] = [&all, &ranges, &beacons].map(navaids);
    assert!(all.contains(&"FD") && all.contains(&"COL"), "{all:?}");
    assert_eq!(beacons, ["FD"]);
    let others: Vec<&str> = all.into_iter().filter(|ident| *ident != "FD").collect();
    assert_eq!(ranges, others);
}

#[test]
fn a_heliport_is_shown_only_if_the_crew_wants_them() {
    let has = |around: Around<MapRules>| airports(&around).contains(&"XH1");
    assert!(has(around(MapRange::Nm2p5, |_| {})));
    assert!(!has(around(MapRange::Nm2p5, |setup| {
        setup.aviation.heliports = false;
    })));
    let far = around(MapRange::Nm15, |_| {});
    assert!(!airports(&far).is_empty(), "the large ones are still there");
    assert!(!has(far));
}

#[test]
fn the_points_between_are_shown_near_and_the_airways_when_wanted() {
    let near = around(MapRange::Nm4, |_| {});
    assert!(idents(near.fixes.iter()).contains(&"GAMMA"));
    let far = around(MapRange::Nm5, |_| {});
    assert!(!idents(far.fixes.iter()).contains(&"GAMMA"));
    let routes = |airways: MapAirways| {
        let setup = MapSetup {
            airways,
            ..MapSetup::default()
        };
        let rules = MapRules::from(MapShows::new(setup, MapRange::Nm4));
        [AirwayLevel::Low, AirwayLevel::High].map(|level| rules.airways(level))
    };
    assert_eq!(routes(MapAirways::Off), [false; 2]);
    assert_eq!(routes(MapAirways::Low), [true, false]);
    assert_eq!(routes(MapAirways::High), [false, true]);
}

#[test]
fn each_airspace_goes_by_the_line_of_its_class() {
    let near = |change| around(MapRange::Nm4, change);
    let all = near(|_| {});
    let all = airspaces(&all);
    assert_eq!(all.len(), 10, "{all:?}");
    type AirspaceCheck = (fn(&mut MapSetup), &'static [&'static str]);
    let lines: [AirspaceCheck; 6] = [
        (|setup| setup.airspace.class_b = None, &["FARLEY CLASS B"]),
        (|setup| setup.airspace.class_c = None, &["COLEMAN CLASS C"]),
        (
            |setup| setup.airspace.class_d = None,
            &["ELMWOOD CLASS D", "IVYDALE CLASS D"],
        ),
        (
            |setup| setup.airspace.restricted = None,
            &["P-9902", "R-9901"],
        ),
        (|setup| setup.airspace.military = None, &["HILLS MOA"]),
        (
            |setup| setup.airspace.other = None,
            &["A-9904", "CAPITAL ZONE", "W-9903"],
        ),
    ];
    for (change, gone) in lines {
        let left = near(change);
        let left = airspaces(&left);
        let missing: Vec<&str> = all
            .iter()
            .copied()
            .filter(|name| !left.contains(name))
            .collect();
        assert_eq!(missing, gone);
    }
}

/// The military area begins at 8,000 feet.
#[test]
fn an_airspace_that_begins_above_the_limit_of_the_crew_is_left_out() {
    let shows = |change| airspaces(&around(MapRange::Nm4, change)).contains(&"HILLS MOA");
    assert!(shows(|setup| setup.airspace.below = AirspacesBelow::Ft9000));
    assert!(!shows(|setup| setup.airspace.below = AirspacesBelow::Ft6000));
}
