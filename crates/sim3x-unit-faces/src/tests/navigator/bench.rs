//! A navigator that is told of everything.

use sim_glass::UnitFrame;
use sim3x_lines::{
    ComChannel, Direction, GroundSpeed, Height, Latitude, Longitude, Miles, NavChannel,
    PositionReport, PressureAltitude, Seconds, StationIdent, Volume,
};
use sim3x_navigator::{
    Action, Airspaces, Answer, Card, Catalog, CourseSource, Database, DatabaseKind, Databases, Day,
    ENTRIES, Entry, Found, Frequency, Inputs, LegsAsked, Memory, Navigator, Offer, OwnFrequency,
    PageAnswer, PageView, Pair, Preview, Procedures, Product, Provider, Quality, Query, Radios,
    Satellite, Satellites, Screen, Settings, Setup, Side, Text, Touch, Tracking, Variation,
};

use super::airspace::airspaces;
use super::airway::airways;
use super::catalog::{catalog, route};
use super::figures;
use super::info::facts;
use super::map::{Around, edit, grounds, near, pan};
use super::prediction;
use super::preview::preview;
use super::procedures;
use super::route::{leg, places, plan, stretch_of};
use super::user;
use crate::{OnMap, UnitFaces};

/// A step, seconds. Sums of it are exact.
const STEP_S: f64 = 0.25;
/// The 25th of December 2026.
const TODAY: u32 = 20_812;
/// Noon of that day, seconds.
const NOON_S: f64 = (TODAY as f64 + 0.5) * 86_400.0;
/// How long the unit tests itself after its start, seconds.
const TEST_S: f64 = 10.0;

const PRODUCT: Product = Product {
    name: "Navigator",
    short_name: "NAV",
    copyright: "(c) somebody",
    software: "6.73",
    receiver_software: "5.2",
    serial: "12345",
    system: "ABCDE",
    parts: &[
        ("COM Software Version", "2.1"),
        ("NAV Software Version", "6.0"),
    ],
};

fn com(khz: u32) -> ComChannel {
    ComChannel::new(khz).unwrap()
}

fn nav(khz: u32) -> NavChannel {
    NavChannel::new(khz).unwrap()
}

fn database(kind: DatabaseKind, name: &str, until: Option<u32>) -> Option<Database> {
    Some(Database {
        kind,
        name: Text::new(name).unwrap(),
        cycle: Text::EMPTY,
        from: Some(Day::new(TODAY - 60)),
        until: until.map(Day::new),
    })
}

/// Those of a cycle that ends at `until`.
fn databases(cycle: &str, until: u32) -> Databases {
    let databases = [
        database(DatabaseKind::Navigation, "Navigation", Some(until)),
        database(DatabaseKind::Basemap, "Basemap", None),
        database(DatabaseKind::Obstacles, "Obstacles", Some(TODAY - 4)),
        database(DatabaseKind::AirportMaps, "Airport Maps", Some(until)),
        database(DatabaseKind::Terrain, "Terrain", None),
        database(DatabaseKind::Charts, "Charts", None),
        database(DatabaseKind::Charts, "More Charts", None),
        database(DatabaseKind::Terrain, "Mountains", Some(until)),
    ];
    databases.map(|database| {
        database.map(|database| Database {
            cycle: Text::new(cycle).unwrap(),
            ..database
        })
    })
}

/// Radios on 118.000 with 124.850, and on 110.30 with 113.00, with lists of either.
fn memory() -> Memory {
    let half = Volume::new(0.5).unwrap();
    let mut radios = Radios::new(
        Pair {
            active: com(118_000),
            standby: com(124_850),
        },
        Pair {
            active: nav(110_300),
            standby: nav(113_000),
        },
        half,
        half,
    );
    for (place, khz) in [119_250, 123_450, 121_900, 135_975].into_iter().enumerate() {
        radios.com.lists.recent[place] = Some(Frequency::Com(com(khz)));
        radios.com.lists.own[place] = Some(OwnFrequency {
            name: Text::new("CAMP 42W").unwrap(),
            frequency: Frequency::Com(com(khz)),
        });
    }
    let mut memory = Memory::new(radios);
    memory.databases = databases("2612", TODAY + 10);
    memory
}

/// Satellites all round, each treated in another way.
fn seen() -> Vec<Satellite> {
    let ways = [
        Tracking::Used,
        Tracking::Used,
        Tracking::Ready,
        Tracking::Searching,
        Tracking::Collecting,
        Tracking::Excluded,
        Tracking::Faulty,
    ];
    let satellites = (0..11_u8).zip(ways.into_iter().cycle());
    satellites
        .map(|(nth, tracking)| Satellite {
            number: 3 * nth + 2,
            azimuth: Direction::new(f64::from(nth) * 32.0).unwrap(),
            elevation: if nth % 2 == 0 { 10.0 } else { 48.0 },
            strength: 0.9 - 0.05 * f64::from(nth),
            tracking,
            is_corrected: matches!(tracking, Tracking::Ready | Tracking::Used),
        })
        .collect()
}

fn satellites() -> Satellites {
    let seen = seen();
    Satellites {
        report: Some(PositionReport {
            latitude: Latitude::new(44.907).unwrap(),
            longitude: Longitude::new(-122.995).unwrap(),
            height: Height::new(5_480.0).ok(),
            ground_speed: GroundSpeed::new(118.0).ok(),
            track: Direction::new(359.7).ok(),
            kind: None,
            accuracy: None,
            utc: Seconds::new(NOON_S).ok(),
        }),
        are_too_few: false,
        clock: Seconds::new(NOON_S).ok(),
        quality: Some(Quality {
            uncertainty_nm: 0.012,
            dilution: Some(1.24),
            vertical_ft: 33.0,
            horizontal_ft: 20.0,
        }),
        corrected_by: Some(Provider::Waas),
        seen: std::array::from_fn(|place| seen.get(place).copied()),
        ..Satellites::NONE
    }
}

fn inputs() -> Inputs {
    let found = |frequency, ident: &str, kind: &str| {
        Some(Found {
            frequency,
            station: StationIdent::new(ident).unwrap(),
            kind: Text::new(kind).unwrap(),
            has_others: kind == "GND",
        })
    };
    Inputs {
        satellites: satellites(),
        heading: Direction::new(90.0).ok(),
        pressure_altitude: PressureAltitude::new(3_000.0).ok(),
        selected_course: Direction::new(0.0).ok(),
        found: [
            found(Frequency::Com(com(118_000)), "KMKC", "TWR"),
            found(Frequency::Com(com(124_850)), "KSGS", "GND"),
            found(Frequency::Nav(nav(110_300)), "ISLE", "ILS"),
            None,
        ],
        answers: std::array::from_fn(|place| place == 0),
        plan: Some(plan()),
        user_store: Some(user::STORE),
        leg: Some(leg()),
        course_source: Some(CourseSource::Gps),
        variation: Variation {
            deg: Some(15.0),
            ..Variation::NONE
        },
        ..Inputs::only(true)
    }
}

/// The unit with what reaches it. Many of them are more than the stack of a test holds.
#[derive(Debug, Clone)]
pub(super) struct Bench {
    pub(super) unit: Box<Navigator>,
    pub(super) inputs: Box<Inputs>,
    /// Its databases tell of the waypoints that the crew looks at.
    pub(super) knows_places: bool,
    /// The unit has plans in its memory.
    pub(super) has_catalog: bool,
    /// What the unit asks is taken and carried out.
    pub(super) is_heard: bool,
    /// How many satellites stand round any place at any time, beside the one overhead.
    pub(super) satellites_there: u8,
    /// Something lies round the map beside the plan.
    pub(super) has_near: bool,
    /// How many things lie at the pointer on it, wherever that is.
    pub(super) things_there: usize,
    /// How far the crew has come with changing the plan on it.
    pub(super) has_come: edit::Come,
}

impl Bench {
    /// One that has been working all along.
    pub(super) fn new() -> Self {
        Self::set_up(|_| {})
    }

    /// One whose crew has made this `change` to its settings before.
    pub(super) fn set_up(change: impl FnOnce(&mut Settings)) -> Self {
        Self::told(change, inputs())
    }

    /// One in an aircraft without a compass, which has not moved since the unit has power.
    pub(super) fn unmoved() -> Self {
        let mut inputs = inputs();
        inputs.heading = None;
        inputs.satellites.report.as_mut().unwrap().track = None;
        Self::told(|_| {}, inputs)
    }

    fn told(change: impl FnOnce(&mut Settings), inputs: Inputs) -> Self {
        let mut memory = memory();
        change(&mut memory.settings);
        let mut connected = Setup::default().connected;
        connected[0] = Some("Display");
        connected[1] = Some("Second radio");
        let setup = Setup {
            product: PRODUCT,
            connected,
            ..Setup::default()
        };
        let mut bench = Self {
            unit: Box::new(Navigator::remembered(memory, setup)),
            inputs: Box::new(inputs),
            knows_places: true,
            has_catalog: true,
            is_heard: true,
            satellites_there: 6,
            has_near: false,
            things_there: 2,
            has_come: edit::Come::default(),
        };
        bench.wait(STEP_S);
        bench.fuel();
        bench
    }

    /// The crew enters the capacities, which the start pages alone ask for.
    fn fuel(&mut self) {
        self.start_again();
        let capacity = |key, digit| [key, Touch::Digit(digit), Touch::Digit(0), Touch::Enter];
        let ways = [
            &[Touch::Anywhere, Touch::Continue, Touch::FuelOnBoard][..],
            &[Touch::SetCapacities][..],
            &capacity(Touch::FullCapacity, 5),
            &capacity(Touch::TabCapacity, 3),
            &[Touch::Back, Touch::Full, Touch::Enter, Touch::Continue],
        ];
        for touch in ways.into_iter().flatten() {
            self.act(Action::Touch(*touch));
        }
        self.wait(TEST_S);
    }

    pub(super) fn start_again(&mut self) {
        self.inputs.is_fed = false;
        self.wait(1.0);
        self.inputs.is_fed = true;
        self.wait(STEP_S);
    }

    /// One whose supply has just come, with newer databases on its card.
    pub(super) fn starting() -> Self {
        let mut bench = Self::new();
        bench.inputs.card = Some(Card::Readable(databases("2613", TODAY + 20)));
        bench.start_again();
        bench
    }

    /// One whose crew has entered a figure that no frequency has, and wants it tuned.
    pub(super) fn asking() -> Self {
        let mut bench = Self::new();
        for touch in [
            Touch::StandbyWindow,
            Touch::Digit(3),
            Touch::Digit(9),
            Touch::Transfer,
        ] {
            bench.act(Action::Touch(touch));
        }
        bench.wait(STEP_S);
        bench
    }

    /// The plan has these `procedures`.
    pub(super) fn has(&mut self, procedures: Procedures) {
        self.inputs.plan.as_mut().unwrap().procedures = procedures;
    }

    /// Goes on for `for_s` seconds. What the unit asks of the databases it is told.
    pub(super) fn wait(&mut self, for_s: f64) {
        for _ in 0..(for_s / STEP_S) as u32 {
            self.unit.step(&self.inputs, STEP_S);
            self.inputs.page = self.of_page();
            let asked = self.unit.asks_legs();
            self.inputs.legs = asked.map_or([None; LegsAsked::COUNT], figures::told);
            self.inputs.airspaces = self.airspaces();
            let (asked, day) = (self.unit.stretch(), self.unit.trip_day());
            let listed = self.unit.lists().and_then(route);
            if let Some(plan) = &mut self.inputs.plan {
                let along = listed.map_or(*plan, |route| route.plan);
                plan.stretch = asked.map(|stretch| stretch_of(&along, stretch, day));
            }
            let asked = self.unit.asks_sky();
            let sky = asked.map(|asked| prediction::sky(asked, self.satellites_there));
            self.inputs.satellites.predicted = sky;
            let from = self.unit.catalog_from();
            let is_told = self.has_catalog && self.unit.looks_at_catalog();
            self.inputs.catalog = is_told.then(|| Catalog {
                listed,
                ..catalog(from)
            });
            if self.is_heard {
                self.unit.take_request();
            }
            self.unit.step(&self.inputs, 0.0);
        }
    }

    /// The answer to what its page asks, which is one thing at most.
    fn of_page(&self) -> Option<PageAnswer> {
        let unit = &self.unit;
        let about = unit.asks_about().filter(|_| self.knows_places);
        let answers = [
            unit.query().map(|it| PageAnswer::Stations(answer(it))),
            unit.search().map(|it| PageAnswer::Places(places(it))),
            unit.airway_list()
                .map(|it| PageAnswer::Airways(airways(it))),
            unit.preview().map(|it| PageAnswer::Preview(preview(it))),
            about.map(|it| PageAnswer::Facts(facts(it))),
            unit.asks_user()
                .map(|it| PageAnswer::User(user::answer(it))),
            unit.asks_procedures()
                .map(|it| PageAnswer::Procedures(procedures::answer(it))),
            unit.asks_pointed()
                .map(|it| PageAnswer::Pointed(pan::told(it, self.things_there))),
            unit.asks_edited()
                .map(|it| PageAnswer::Edited(edit::told(it, self.has_come))),
        ];
        let mut answers = answers.into_iter().flatten();
        let page = answers.next();
        assert_eq!(answers.next(), None, "besides {page:?}");
        page
    }

    /// The picture that it was told last.
    pub(super) fn told_picture(&mut self) -> &mut Preview {
        match &mut self.inputs.page {
            Some(PageAnswer::Preview(told)) => told,
            other => panic!("{other:?}"),
        }
    }

    fn airspaces(&self) -> Option<Airspaces> {
        match self.unit.screen() {
            Some(Screen::Page(view)) => airspaces(&view.page, self.unit.asks_airspace()),
            _ => None,
        }
    }

    pub(super) fn act(&mut self, action: Action) {
        self.unit.act(action).unwrap();
    }

    pub(super) fn page(&self) -> PageView {
        match self.unit.screen() {
            Some(Screen::Page(view)) => view.page,
            other => panic!("{other:?}"),
        }
    }

    pub(super) fn picture(&self, faces: &mut UnitFaces) -> UnitFrame {
        let screen = self.unit.screen().unwrap();
        let around = Around::new();
        let near = near::Marks::new();
        let on_map = OnMap {
            near: near.lent(self.has_near, grounds::are_shown(&screen)),
            chosen: near.chosen(pan::thing(&screen)),
            pulled: edit::ends(&screen),
            ..around.on_map()
        };
        faces.navigator(&screen, &on_map).unwrap()
    }
}

/// Four entries: one that has several frequencies, one with a frequency alone, and two with more
/// to read.
fn answer(query: Query) -> Answer {
    let side = match query {
        Query::Nearest(filter) => filter.side(),
        Query::Plan(side) | Query::Station(side, _) => side,
    };
    let frequency = |nth: u32| match side {
        Side::Com => Frequency::Com(com(122_000 + 500 * nth)),
        Side::Nav => Frequency::Nav(nav(112_000 + 500 * nth)),
    };
    let more = Text::new("MON-SUN: 06:00-22:00, or by request at the desk").ok();
    let offers = [
        match query {
            Query::Nearest(_) | Query::Plan(_) => Offer::Several,
            Query::Station(..) => Offer::One(frequency(0), more),
        },
        Offer::One(frequency(1), None),
        Offer::One(frequency(2), more),
        Offer::One(frequency(3), None),
    ];
    let entry = |nth: usize, offer| Entry {
        station: StationIdent::new(["KBKE", "KLGD", "KJSY", "KPDT"][nth]).unwrap(),
        name: Text::new(
            [
                "Baker City Mun",
                "La Grande Union Co",
                "Joseph State",
                "Eastern",
            ][nth],
        )
        .unwrap(),
        distance: Miles::new([4.5, 29.8, 137.4, 270.0][nth]).unwrap(),
        bearing: Direction::new(90.0 * nth as f64).unwrap(),
        ahead: Direction::new(100.0 * nth as f64).ok(),
        offer,
    };
    let mut entries = [None; ENTRIES];
    for (nth, offer) in offers.into_iter().enumerate() {
        entries[nth] = Some(entry(nth, offer));
    }
    Answer { query, entries }
}
