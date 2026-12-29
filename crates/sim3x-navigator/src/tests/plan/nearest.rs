//! The pages with what is nearest (190-01004-03 Rev. P, sec. 12).

use super::direct::magnetic;
use super::info::info;
use super::*;

const NOT_THERE: Result<(), Refused> = Err(Refused::KeyInhibited);

const fn kind(kind: WaypointKind) -> NearestKey {
    NearestKey::Waypoints(NearestList::Kind(kind))
}

const WEATHER: NearestKey = NearestKey::Waypoints(NearestList::Weather);

impl Bench {
    fn near(&mut self, touch: NearestTouch) -> Result<(), Refused> {
        self.touch(Touch::Nearest(touch))
    }

    /// The list behind `key`.
    fn nearest(key: NearestKey) -> Self {
        let mut bench = Self::new();
        bench.touch(Touch::Home(HomeKey::Nearest)).unwrap();
        bench.near(NearestTouch::Menu(key)).unwrap();
        bench
    }

    /// Answers what the unit asks of the stations around it.
    fn answer(&mut self, stations: &[Entry]) {
        let query = self.unit.query().unwrap();
        let mut entries = [None; ENTRIES];
        for (place, station) in entries.iter_mut().zip(stations) {
            *place = Some(*station);
        }
        self.inputs.answer = Some(Answer { query, entries });
        self.wait(STEP_S);
    }
}

fn nearest(bench: &Bench) -> NearestView {
    match bench.page() {
        PageView::Nearest(view) => view,
        page => panic!("{page:?}"),
    }
}

fn waypoints(bench: &Bench) -> NearestWaypoints {
    match nearest(bench) {
        NearestView::Waypoints(view) => view,
        page => panic!("{page:?}"),
    }
}

fn stations(bench: &Bench) -> NearestStations {
    match nearest(bench) {
        NearestView::Stations(view) => view,
        page => panic!("{page:?}"),
    }
}

/// The keys in view of the page that leads to the lists.
fn menu(bench: &Bench) -> [[&'static str; 4]; 2] {
    match nearest(bench) {
        NearestView::Menu(rows) => {
            rows.map(|row| row.map(|key| key.map_or("", NearestKey::as_str)))
        }
        page => panic!("{page:?}"),
    }
}

fn station(ident: &str, away_nm: f64, offer: Offer) -> Entry {
    Entry {
        station: StationIdent::new(ident).unwrap(),
        name: text("Miami"),
        distance: Miles::new(away_nm).unwrap(),
        bearing: Direction::new(25.0).unwrap(),
        ahead: None,
        offer,
    }
}

fn sends(ident: &str, waypoint: WaypointKind, frequency: Frequency, heard: &str) -> Place {
    let mut place = place(ident, "Somewhere");
    place.waypoint.kind = waypoint;
    place.listed = Listed::Sends(frequency, text(heard));
    place
}

// Sec. 12 and 12.1, fig. 12-1 and 12-2.
#[test]
fn the_home_page_leads_to_the_keys_of_what_can_be_nearest() {
    let mut bench = Bench::new();
    bench.touch(Touch::Home(HomeKey::Nearest)).unwrap();
    assert_eq!(NearestView::MENU, "Nearest");
    let first = ["Airport", "INT", "VOR", "VRP"];
    let second = ["NDB", "User WPT", "Airspace", "ARTCC"];
    assert_eq!(menu(&bench), [first, second]);
    bench.touch(Touch::Down).unwrap();
    assert_eq!(menu(&bench), [second, ["FSS", "WX FREQ", "", ""]]);
    assert_eq!(bench.touch(Touch::Down), NOT_THERE);
    assert_eq!((bench.unit.search(), bench.unit.query()), (None, None));
    let on_a_list = bench.near(NearestTouch::Waypoint(0));
    assert_eq!(on_a_list, NOT_THERE);
}

#[test]
fn those_that_are_not_built_yet_say_so() {
    for key in [NearestKey::User, NearestKey::Airspace] {
        let mut bench = Bench::new();
        bench.touch(Touch::Home(HomeKey::Nearest)).unwrap();
        assert_eq!(bench.near(NearestTouch::Menu(key)), NOT_THERE);
        assert_eq!(bench.view().notice, Some(Notice::NotAvailable), "{key:?}");
        assert!(matches!(nearest(&bench), NearestView::Menu(_)));
    }
}

// Sec. 12.2 to 12.6 and 12.11: titles and columns of the figures.
#[test]
fn each_list_asks_for_its_waypoints_and_has_its_title() {
    let wanted = Bench::new().unit.memory().settings.nearest;
    let of = |of| (kind(of), Search::Nearest(of));
    let [int, vor, vrp, ndb] = [
        WaypointKind::Intersection,
        WaypointKind::Vor,
        WaypointKind::Visual,
        WaypointKind::Ndb,
    ]
    .map(of);
    let airport = (kind(WaypointKind::Airport), Search::NearestAirports(wanted));
    for ((key, search), title, told) in [
        (airport, "Nearest Airport", "APPR / RWY"),
        (int, "Nearest Intersection", ""),
        (vor, "Nearest VOR", "Frequency"),
        (vrp, "Nearest VRP", ""),
        (ndb, "Nearest NDB", "Frequency"),
        (
            (WEATHER, Search::NearestWeather),
            "Nearest Weather",
            "Frequency",
        ),
    ] {
        let bench = Bench::nearest(key);
        assert_eq!(bench.unit.search(), Some(search), "{title}");
        let view = waypoints(&bench);
        assert_eq!((view.title(), view.told()), (title, told));
        assert_eq!(view.lines, [None; LINES_IN_VIEW], "nobody has told yet");
    }
    assert_eq!(NearestView::WAY, "DIS / BRG");
}

// Sec. 12.1, fig. 12-3 and 12-4.
#[test]
fn the_list_moves_and_the_key_of_an_airport_opens_its_page() {
    let mut bench = Bench::nearest(kind(WaypointKind::Airport));
    bench.inputs.variation_deg = Some(-11.0);
    assert_eq!(bench.near(NearestTouch::Waypoint(0)), NOT_THERE);
    let mut around: Vec<_> = (0..FOUND)
        .map(|nth| place(&format!("K{nth}"), "Field"))
        .collect();
    around[FOUND - 2].listed = Listed::Landing {
        approach: text("ILS"),
        runway_ft: Some(10_000.0),
    };
    bench.find(&around, None);
    let first = |bench: &Bench| waypoints(bench).lines[0].unwrap();
    assert_eq!(first(&bench).place, around[0]);
    assert_eq!(first(&bench).bearing, Some(magnetic(41.0)));
    bench.touch(Touch::Down).unwrap();
    assert_eq!(first(&bench).place, around[1]);
    bench.touch(Touch::Drag(99)).unwrap();
    assert_eq!(first(&bench).place, around[FOUND - LINES_IN_VIEW]);
    assert_eq!(bench.touch(Touch::Down), NOT_THERE);
    let landing = waypoints(&bench).lines[1].unwrap();
    assert_eq!(landing.place.listed, around[FOUND - 2].listed);
    assert_eq!(bench.near(NearestTouch::Frequency(1)), NOT_THERE);
    assert_eq!(bench.near(NearestTouch::Waypoint(3)), NOT_THERE);
    bench.near(NearestTouch::Waypoint(1)).unwrap();
    let asked = bench.unit.asks_about();
    assert_eq!(asked, Some(around[FOUND - 2].waypoint));
    assert!(matches!(info(&bench), InfoView::Point(_)));
    bench.touch(Touch::Back).unwrap();
    bench.find(&around, None);
    assert_eq!(
        first(&bench).place,
        around[FOUND - LINES_IN_VIEW],
        "where it was"
    );
}

// Fig. 12-5: an intersection has no name.
#[test]
fn under_an_intersection_stands_where_it_is() {
    let mut fix = place("OLDIF", "OLDIF");
    fix.waypoint.kind = WaypointKind::Intersection;
    let mut bench = Bench::nearest(kind(WaypointKind::Intersection));
    bench.find(&[fix, place("KA", "Montrose")], None);
    let [first, second, _] = waypoints(&bench).lines;
    assert_eq!(first.unwrap().name(), "New York");
    assert_eq!(second.unwrap().name(), "Montrose");
}

// Sec. 12.4 and 12.11, fig. 12-8, 12-10 and 12-25.
#[test]
fn a_frequency_goes_into_its_standby_window_and_the_list_stays() {
    let vor = Frequency::Nav(nav(117_100));
    let atis = Frequency::Com(com(125_900));
    for (key, place) in [
        (
            kind(WaypointKind::Vor),
            sends("MTJ", WaypointKind::Vor, vor, ""),
        ),
        (WEATHER, sends("KOPF", WaypointKind::Airport, atis, "ATIS")),
    ] {
        let mut bench = Bench::nearest(key);
        bench.find(&[place], None);
        let Listed::Sends(frequency, _) = place.listed else {
            panic!("{place:?}");
        };
        bench.near(NearestTouch::Frequency(0)).unwrap();
        let side = frequency.side();
        assert_eq!(bench.khz(side)[1], frequency.khz());
        assert_eq!(bench.view().radio.side, side);
        assert_eq!(waypoints(&bench).lines[0].unwrap().place, place);
        bench.near(NearestTouch::Waypoint(0)).unwrap();
        assert_eq!(bench.unit.asks_about(), Some(place.waypoint));
    }
}

// Sec. 12.6: the frequency of a beacon is no key.
#[test]
fn a_beacon_is_not_tuned() {
    let mut beacon = place("CLB", "Carolina Beach");
    beacon.waypoint.kind = WaypointKind::Ndb;
    beacon.listed = Listed::Beacon(216);
    let mut bench = Bench::nearest(kind(WaypointKind::Ndb));
    bench.find(&[beacon], None);
    assert_eq!(waypoints(&bench).lines[0].unwrap().place, beacon);
    assert_eq!(bench.near(NearestTouch::Frequency(0)), NOT_THERE);
}

// Sec. 12.9 and 12.10, fig. 12-20 and 12-22.
#[test]
fn the_five_nearest_centres_and_flight_services_are_listed_with_their_frequencies() {
    let one = |khz| Offer::One(Frequency::Com(com(khz)), None);
    let mut around = vec![station("ZMA", 199.0, one(132_450))];
    around.extend((0..7).map(|_| station("ZJX", 200.0, one(127_300))));
    for (filter, name) in [
        (Filter::Centres, "Nearest ARTCC"),
        (Filter::FlightServices, "Nearest FSS"),
    ] {
        let mut bench = Bench::nearest(NearestKey::Stations(filter));
        assert_eq!(bench.unit.query(), Some(Query::Nearest(filter)));
        bench.answer(&around);
        let view = stations(&bench);
        assert_eq!((view.filter, view.title()), (filter, name));
        assert_eq!(view.lines[0].unwrap().entry, around[0]);
        bench.near(NearestTouch::Frequency(0)).unwrap();
        assert_eq!(bench.khz(Side::Com)[1], 132_450);
        assert_eq!(stations(&bench).lines, view.lines, "the page stays");
        assert_eq!(bench.near(NearestTouch::Waypoint(0)), NOT_THERE);
        for _ in 0..2 {
            bench.touch(Touch::Down).unwrap();
        }
        assert_eq!(bench.touch(Touch::Down), NOT_THERE, "there are five");
    }
}

#[test]
fn a_centre_that_is_further_away_is_not_listed() {
    let one = Offer::One(Frequency::Com(com(132_450)), None);
    let around = [station("ZMA", 199.9, one), station("ZJX", 200.1, one)];
    let mut bench = Bench::nearest(NearestKey::Stations(Filter::Centres));
    bench.answer(&around);
    let [first, second, _] = stations(&bench).lines;
    assert_eq!((first.unwrap().entry, second), (around[0], None));
}

// Fig. 12-21: a site with several frequencies.
#[test]
fn several_frequencies_open_a_list_from_which_one_leads_back() {
    let several = station("ZMA", 105.0, Offer::Several);
    let mut bench = Bench::nearest(NearestKey::Stations(Filter::Centres));
    bench.answer(&[several]);
    bench.near(NearestTouch::Frequency(0)).unwrap();
    let ident = StationIdent::new("ZMA").unwrap();
    assert_eq!(bench.unit.query(), Some(Query::Station(Side::Com, ident)));
    let one = |khz| station("ZMA", 105.0, Offer::One(Frequency::Com(com(khz)), None));
    bench.answer(&[one(133_275), one(134_750)]);
    bench.touch(Touch::Line(1)).unwrap();
    assert_eq!(bench.khz(Side::Com)[1], 134_750);
    assert_eq!(stations(&bench).filter, Filter::Centres);
}

// Sec. 12.1: the key for a direct course takes the waypoint that is looked at.
#[test]
fn the_way_back_from_a_waypoint_that_is_near_is_long_enough() {
    let mut bench = Bench::nearest(kind(WaypointKind::Airport));
    bench.find(&[place("KA", "Montrose")], None);
    bench.near(NearestTouch::Waypoint(0)).unwrap();
    bench.press(Key::DirectTo).unwrap();
    let PlanPageView::Direct(DirectView::Waypoint { chosen, .. }) = page(&bench) else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(chosen.unwrap().ident.as_str(), "KA");
    for _ in 0..4 {
        bench.touch(Touch::Back).unwrap();
    }
    assert!(bench.is_home(), "{:?}", bench.page());
}
