//! What the databases tell the navigator.

use std::borrow::ToOwned;
use std::vec::Vec;

use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::navdata::{EmptyNavDb, NavDb, PointKind};
use sim3x_navigator::{
    Action as Work, Answer, Entry, Filter, FindKey, Found, Frequency, Key as Pressed, Offer,
    PageAnswer, Query, Setup, Touch,
};

use super::*;
use crate::Stations;

const COM1: TunerId = TunerId::Com(0);
const NAV1: TunerId = TunerId::Nav(0);

/// An aircraft whose navigator shows the list behind `Nearest`.
fn finding(filter: Filter) -> Bench {
    let mut bench = Bench::fitted(&Fitting {
        navigator: Some(Setup::default()),
        ..Fitting::default()
    });
    if filter == Filter::Ranges || filter == Filter::NavAirports {
        let unit = bench.stack.navigator_mut().unwrap();
        unit.act(Work::Down(Pressed::SmallKnob)).unwrap();
        unit.act(Work::Up(Pressed::SmallKnob)).unwrap();
    }
    for key in [
        Touch::StandbyWindow,
        Touch::Find,
        Touch::FindBy(FindKey::Nearest),
        Touch::Filter(filter),
    ] {
        touch(&mut bench, key);
    }
    bench
}

fn touch(bench: &mut Bench, key: Touch) {
    let unit = bench.stack.navigator_mut().unwrap();
    unit.act(Work::Touch(key)).unwrap();
}

fn asked(
    stations: &mut Stations,
    bench: &Bench,
    db: &dyn NavDb,
) -> (Option<Answer>, [Option<Found>; 4]) {
    let plan = &bench.suite.fms.navigator.flown.plan;
    stations.answer(bench.stack.navigator().unwrap(), plan, db)
}

fn entries(bench: &Bench) -> Vec<Entry> {
    let world = World::country();
    let (answer, _) = asked(&mut Stations::default(), bench, &world);
    answer.unwrap().entries.into_iter().flatten().collect()
}

#[test]
fn the_nearest_airports_stand_in_a_list_with_the_way_to_them() {
    let bench = finding(Filter::ComAirports);
    let fix = bench.readings.navigator.fix.unwrap();
    let world = World::country();
    let list = entries(&bench);
    let near = world.nearest(PointKind::Airport, fix.at, 40);
    assert_eq!(list.len(), near.len().min(20));
    for (entry, point) in list.iter().zip(&near) {
        assert_eq!(entry.station.as_str(), point.ident.as_str());
        let off_nm = entry.distance.get() - fix.at.distance_nm(point.at);
        assert!(off_nm.abs() < 1e-6);
        let course_deg = fix.at.course_deg(point.at);
        assert!((entry.bearing.get() - course_deg).abs() < 1e-6);
        let ahead = wrap_360(course_deg - fix.track_deg);
        assert!((entry.ahead.unwrap().get() - ahead).abs() < 1e-6);
        assert_eq!(entry.offer, Offer::Several, "it has a broadcast too");
    }
}

#[test]
fn the_other_lists_have_one_frequency_for_each_station() {
    for (filter, name, khz) in [
        (Filter::Ranges, "TSV", None),
        (Filter::Centres, "ZXX", Some(132_550)),
        (Filter::FlightServices, "XFS", Some(122_200)),
    ] {
        let list = entries(&finding(filter));
        let found = list.iter().find(|entry| entry.station.as_str() == name);
        let Offer::One(frequency, None) = found.unwrap().offer else {
            panic!("{list:?}");
        };
        assert_eq!(frequency.side(), filter.side());
        assert!(khz.is_none_or(|khz| khz == frequency.khz()));
    }
}

#[test]
fn an_airport_has_a_list_of_its_frequencies_for_the_radio_that_asks() {
    let mut bench = finding(Filter::ComAirports);
    let mut stations = Stations::default();
    let world = World::country();
    let (answer, _) = asked(&mut stations, &bench, &world);
    bench.told.navigator.page = answer.map(PageAnswer::Stations);
    bench.step();
    touch(&mut bench, Touch::Line(0));
    let Some(Query::Station(_, station)) = bench.stack.navigator().unwrap().query() else {
        panic!("it asks for the frequencies of the airport");
    };
    let list = entries(&bench);
    let airport = world.airport(station.as_str()).unwrap();
    let spoken = airport
        .frequencies
        .iter()
        .filter(|given| given.khz >= 118_000);
    let spoken: Vec<_> = spoken
        .map(|given| (given.service.clone(), given.khz))
        .collect();
    let offered = list.iter().map(|entry| match entry.offer {
        Offer::One(frequency, _) => (entry.name.as_str().to_owned(), frequency.khz()),
        Offer::Several => panic!("{entry:?}"),
    });
    assert_eq!(offered.collect::<Vec<_>>(), spoken);
}

#[test]
fn the_nearest_station_of_each_frequency_is_found_with_its_kind() {
    let mut bench = finding(Filter::ComAirports);
    let world = World::country();
    let fix = bench.readings.navigator.fix.unwrap();
    // Every airport with a tower has its ground control on this one.
    let ground_khz = 121_700;
    let near = world.nearest(PointKind::Airport, fix.at, 25);
    let has_ground = |ident: &str| {
        let airport = world.airport(ident).unwrap();
        airport.frequencies.iter().any(|f| f.khz == ground_khz)
    };
    let with_ground: Vec<_> = near.iter().filter(|p| has_ground(&p.ident)).collect();
    assert!(with_ground.len() > 1);
    for command in [
        RadioCommand::Active(COM1, 135_975),
        RadioCommand::Active(NAV1, 113_400),
        RadioCommand::Standby(COM1, ground_khz),
    ] {
        bench.ask(command).unwrap();
    }
    bench.step();
    let (_, found) = asked(&mut Stations::default(), &bench, &world);
    let of = |khz: u32| found.iter().flatten().find(|f| f.frequency.khz() == khz);
    let ground = of(ground_khz).unwrap();
    assert_eq!(ground.station.as_str(), with_ground[0].ident.as_str());
    assert_eq!((ground.kind.as_str(), ground.has_others), ("GND", true));
    let range = of(113_400).unwrap();
    assert!(matches!(range.frequency, Frequency::Nav(_)));
    let told = (range.station.as_str(), range.kind.as_str());
    assert_eq!((told, range.has_others), (("COL", "VOR"), false));
    assert_eq!(of(135_975), None, "nobody is on that one");
}

/// Databases that have been taken away in between show whether they were asked.
#[test]
fn the_databases_are_not_asked_again_before_the_aircraft_has_moved() {
    let mut bench = finding(Filter::ComAirports);
    let mut stations = Stations::default();
    let first = asked(&mut stations, &bench, &World::country());
    assert!(first.1.iter().any(Option::is_some));
    assert_eq!(asked(&mut stations, &bench, &EmptyNavDb), first);
    let fix = bench.readings.navigator.fix.as_mut().unwrap();
    fix.at = fix.at.moved(90.0, 2.0);
    bench.step();
    let (answer, found) = asked(&mut stations, &bench, &EmptyNavDb);
    assert!(answer.unwrap().entries.iter().all(Option::is_none));
    assert_eq!(found, [None; 4]);
}

#[test]
fn without_a_position_nothing_is_asked() {
    let mut bench = finding(Filter::ComAirports);
    bench.readings.navigator.fix = None;
    // It takes a moment to believe that the position is lost.
    bench.wait(120.0);
    let answered = asked(&mut Stations::default(), &bench, &World::country());
    assert_eq!(answered, (None, [None; 4]));
}
