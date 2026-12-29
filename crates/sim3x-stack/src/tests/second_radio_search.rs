//! What the databases tell the second radio while its crew searches for a frequency.

use std::borrow::ToOwned;
use std::string::{String, ToString};
use std::vec::Vec;

use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::navdata::{EmptyNavDb, Holds, NavDb, PointKind};
use sim3x_navigator::Found;
use sim3x_second_radio::{
    Answer, Entry, Fact, Frequency, Head, Labels, Offer, PageView, Query, REACH_NM, Shown, Side,
    is_range,
};

use super::*;
use crate::{SecondStations, Stations, ToSecondRadio};

/// N642SP over the country of the tests, with a navigator that knows where it is and has told
/// the second radio.
fn country() -> (Bench, World) {
    let (mut bench, world) = (Bench::new(), World::country());
    bench.wait(8.0);
    bench.look_up(&world);
    (bench, world)
}

fn here(bench: &Bench) -> LatLon {
    bench.readings.navigator.fix.unwrap().at
}

fn asked(bench: &Bench, db: &dyn NavDb) -> ToSecondRadio {
    let stack = &bench.stack;
    let unit = stack.second_radio().unwrap();
    SecondStations::default().answer(unit, stack.navigator(), db)
}

impl Bench {
    fn push(&mut self, key: Key) {
        self.work(Action::Down(key));
        self.work(Action::Up(key));
    }

    /// Opens the search for speech, or for navigation, at the category `name`.
    fn search(&mut self, is_nav: bool, name: &str) {
        if is_nav {
            self.push(Key::DoubleKnob);
        }
        self.push(Key::UpperSoft);
        while self.head() != Some(name) {
            self.work(Action::Outer(1));
        }
    }

    fn page(&self) -> Option<PageView> {
        match self.stack.second_radio().unwrap().view().unwrap().side {
            Side::Page(page) => Some(page),
            Side::Nav(_) => None,
        }
    }

    fn head(&self) -> Option<&'static str> {
        match self.page()? {
            PageView::Search(search) => match search.head {
                Head::Category { name, .. } => Some(name),
                Head::Station(_) => None,
            },
            _ => None,
        }
    }

    fn window(&self) -> Shown {
        match self.page() {
            Some(PageView::Search(search)) => search.shown,
            other => panic!("{other:?}"),
        }
    }

    /// The databases of `world` answer what the unit asks, and it hears that.
    fn look_up(&mut self, world: &World) {
        self.told.second_radio = asked(self, world);
        self.step();
    }
}

fn entries(answer: Option<Answer>) -> Vec<Entry> {
    answer.unwrap().entries.into_iter().flatten().collect()
}

/// What the unit is told under the category `name`.
fn listed(is_nav: bool, name: &str) -> (Vec<Entry>, Bench, World) {
    let (mut bench, world) = country();
    bench.search(is_nav, name);
    (entries(asked(&bench, &world).answer), bench, world)
}

fn khz(entry: &Entry) -> Option<u32> {
    match entry.offer {
        Offer::One(Frequency::Com(channel)) => Some(channel.khz()),
        Offer::One(Frequency::Nav(channel)) => Some(channel.khz()),
        Offer::Several => None,
    }
}

#[test]
fn the_nearest_airports_stand_there_with_the_magnetic_way_to_them() {
    let (list, bench, world) = listed(false, "Nearest APT");
    let at = here(&bench);
    let mut near = world.nearest(PointKind::Airport, at, 20);
    near.retain(|point| point.at.distance_nm(at) <= REACH_NM);
    assert!(near.len() > 3, "{}", near.len());
    assert_eq!(list.len(), near.len());
    for (entry, point) in list.iter().zip(&near) {
        assert_eq!(entry.station.as_str(), point.ident.as_str());
        let way = entry.way.unwrap();
        assert!((way.distance.get() - at.distance_nm(point.at)).abs() < 1e-6);
        let magnetic = wrap_360(at.course_deg(point.at) - world.variation_deg(at));
        assert!((way.bearing.get() - magnetic).abs() < 1e-6);
        assert_eq!(entry.offer, Offer::Several, "it has a broadcast too");
    }
}

/// From the list to the frequencies of one airport and into the standby, all by the unit's own
/// keys and with the unit of the display told of it.
#[test]
fn a_frequency_of_an_airport_goes_into_the_standby_of_radio_and_display() {
    let (mut bench, world) = country();
    bench.search(false, "Nearest APT");
    bench.look_up(&world);
    let Shown::Station { station, .. } = bench.window() else {
        panic!("{:?}", bench.window());
    };
    bench.push(Key::DoubleKnob);
    let query = bench.stack.second_radio().unwrap().query();
    assert!(matches!(query, Some(Query::Station(_, of)) if of == station));
    bench.look_up(&world);
    let airport = world.airport(station.as_str()).unwrap();
    let speech = airport.frequencies.iter().filter(|f| f.khz >= 118_000);
    let [first, second] = speech.take(2).collect::<Vec<_>>()[..] else {
        panic!("{airport:?}");
    };
    let named = |shown| match shown {
        Shown::Frequency { frequency, name } => (frequency, name.as_str().to_owned()),
        other => panic!("{other:?}"),
    };
    assert_eq!(named(bench.window()).1, first.service);
    bench.work(Action::Inner(1));
    assert_eq!(named(bench.window()).1, second.service);
    bench.push(Key::DoubleKnob);
    bench.step();
    let [_, standby, ..] = bench.tuned();
    assert_eq!(standby, second.khz);
    assert_eq!(bench.shown()[1], second.khz);
}

#[test]
fn weather_ranges_and_localizers_have_lists_of_their_own() {
    let (list, _, world) = listed(false, "Nearest WX");
    assert!(!list.is_empty());
    for entry in &list {
        let airport = world.airport(entry.station.as_str()).unwrap();
        let mut given = airport.frequencies.iter();
        let broadcast = given.find(|given| given.is_automatic()).unwrap();
        assert_eq!(khz(entry), Some(broadcast.khz));
    }
    let (list, bench, world) = listed(true, "Nearest VOR");
    let ranges = world.nearest(PointKind::Vor, here(&bench), 1);
    assert_eq!(list[0].station.as_str(), ranges[0].ident.as_str());
    assert_eq!(khz(&list[0]), ranges[0].khz);
    let (list, _, world) = listed(true, "Nearest LOC");
    assert!(!list.is_empty());
    for entry in &list {
        let airport = world.airport(entry.station.as_str()).unwrap();
        let mut given = airport.frequencies.iter();
        assert!(given.any(|given| given.service == entry.name.as_str()));
        let Offer::One(Frequency::Nav(channel)) = entry.offer else {
            panic!("{entry:?}");
        };
        assert!(!is_range(channel));
    }
}

#[test]
fn a_station_is_found_by_its_name_without_a_position() {
    let (mut bench, world) = country();
    let ident = world.nearest(PointKind::Airport, here(&bench), 1)[0]
        .ident
        .to_string();
    bench.search(false, "Database");
    bench.push(Key::DoubleKnob);
    for letter in ident.bytes() {
        bench.work(Action::Inner(i32::from(letter - b'A') + 1));
        bench.work(Action::Outer(1));
    }
    bench.push(Key::DoubleKnob);
    let unit = bench.stack.second_radio().unwrap();
    let told = SecondStations::default().answer(unit, None, &world);
    assert!(!told.has_position && !told.lacks_database);
    let services: Vec<String> = entries(told.answer)
        .iter()
        .map(|entry| entry.name.as_str().to_owned())
        .collect();
    let airport = world.airport(&ident).unwrap();
    let speech = airport.frequencies.iter().filter(|f| f.khz >= 118_000);
    assert_eq!(
        services,
        speech.map(|f| f.service.clone()).collect::<Vec<_>>()
    );
}

#[test]
fn it_is_told_what_is_missing() {
    let (mut bench, world) = country();
    bench.search(false, "Nearest APT");
    let told = asked(&bench, &EmptyNavDb);
    assert!(told.lacks_database && told.has_position);
    bench.told.second_radio = told;
    bench.step();
    assert_eq!(bench.window(), Shown::Why("No database present"));
    // The navigator is dark, and with it the only one who knows the way.
    bench.told.feeds.navigator = DEAD;
    bench.wait(1.0);
    bench.look_up(&world);
    assert_eq!(bench.window(), Shown::Why("No GPS position"));
    assert_eq!(asked(&bench, &world).known, None);
}

/// Only the line to the navigator tells the unit where it is.
#[test]
fn a_radio_without_a_line_to_the_navigator_knows_no_position() {
    let mut fitting = n642sp();
    assert!(fitting.second_radio.unwrap().hears_position);
    let radio = fitting.second_radio.as_mut().unwrap();
    radio.hears_position = false;
    let mut bench = Bench::fitted(&fitting);
    bench.wait(8.0);
    let told = asked(&bench, &World::country());
    assert_eq!((told.has_position, told.known), (false, None));
    assert_eq!(told.labels, Labels::default());
}

#[test]
fn the_station_it_is_tuned_to_is_known_with_its_distance() {
    let (mut bench, world) = country();
    let at = here(&bench);
    let range = world.nearest(PointKind::Vor, at, 1).remove(0);
    bench
        .ask(RadioCommand::Active(NAV2, range.khz.unwrap()))
        .unwrap();
    bench.step();
    let mut stations = SecondStations::default();
    let mut known = |bench: &Bench| {
        let stack = &bench.stack;
        let unit = stack.second_radio().unwrap();
        stations
            .answer(unit, stack.navigator(), &world)
            .known
            .unwrap()
    };
    let station = known(&bench);
    let off_nm = |station: sim3x_second_radio::KnownStation, at: LatLon| {
        (station.distance.get() - at.distance_nm(range.at)).abs()
    };
    assert!(off_nm(station, at) < 1e-6);
    // Half a mile on it is not asked for again, and is as far as it is then.
    let fix = bench.readings.navigator.fix.as_mut().unwrap();
    fix.at.lat_deg += 0.5 / 60.0;
    let at = fix.at;
    bench.wait(2.0);
    assert!(off_nm(known(&bench), at) < 1e-6);
}

/// Under its frequencies the second radio has the same stations as the navigator beside it has
/// under the same frequencies.
#[test]
fn both_radios_find_the_same_station_on_a_frequency() {
    let (mut bench, world) = country();
    let around = world.nearest(PointKind::Airport, here(&bench), 20);
    let mut heard = around.into_iter().filter_map(|near| {
        let given = world.airport(&near.ident)?.frequencies.into_iter();
        let mut khz = given.map(|given| given.khz).filter(|khz| *khz >= 118_000);
        Some((near, khz.next()?))
    });
    let (near, khz) = heard.next().unwrap();
    let range = world.nearest(PointKind::Vor, here(&bench), 1).remove(0);
    for command in [
        RadioCommand::Active(COM2, khz),
        RadioCommand::Active(TunerId::Com(0), khz),
        RadioCommand::Active(NAV2, range.khz.unwrap()),
    ] {
        bench.ask(command).unwrap();
    }
    bench.step();
    bench.look_up(&world);
    let view = bench.stack.second_radio().unwrap().view().unwrap();
    let Side::Nav(nav) = view.side else {
        panic!("{view:?}");
    };
    let name = view.com.name.unwrap();
    let words = |found: Found| {
        let more = if found.has_others { "+" } else { "" };
        let (station, kind) = (found.station.as_str(), found.kind.as_str());
        [station, " ", kind, more].concat()
    };
    let navigator = bench.stack.navigator().unwrap();
    let plan = &bench.suite.fms.navigator.flown.plan;
    let (_, found) = Stations::default().answer(navigator, plan, &world);
    assert_eq!(name.as_str(), words(found[0].unwrap()));
    assert!(name.as_str().starts_with(near.ident.as_str()), "{name:?}");
    let name = nav.name.unwrap().value;
    assert!(name.as_str().starts_with(range.ident.as_str()), "{name:?}");
}

/// The page about the database, on the unit's own way there.
#[test]
fn the_unit_says_which_database_it_searches() {
    let (mut bench, world) = country();
    bench.push(Key::Menu);
    bench.work(Action::Outer(2));
    bench.work(Action::Inner(2));
    assert_eq!(asked(&bench, &world).edition, None, "nobody has asked");
    bench.push(Key::DoubleKnob);
    let told = asked(&bench, &world).edition.unwrap();
    let editions = world.editions();
    let navigation = editions.iter().find(|one| one.holds == Holds::Navigation);
    let navigation = navigation.unwrap();
    assert_eq!(told.cycle.as_str(), navigation.cycle);
    assert_eq!(told.effective.as_str(), navigation.effective);
    assert_eq!(told.expires.as_str(), navigation.expires);
    assert!(navigation.coverage.starts_with(told.region.as_str()));
    bench.look_up(&world);
    let Some(PageView::Sheet(sheet)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(sheet.lines[0].unwrap().1, Some(Fact::Told(told.cycle)));
    assert_eq!(asked(&bench, &EmptyNavDb).edition, None);
}
