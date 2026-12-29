//! The pages with airspaces (190-01004-03 Rev. P, sec. 12.8).

use super::info::info;
use super::*;

const NOT_THERE: Result<(), Refused> = Err(Refused::KeyInhibited);

pub(super) fn sector(name: &str, sign: &str, switch: Option<Airspace>) -> AirspaceSector {
    AirspaceSector {
        name: text(name),
        sign: text(sign),
        switch,
        limits_ft: [0.0, 2_500.0],
    }
}

pub(super) fn near(sector: AirspaceSector, status: AirspaceStatus) -> NearAirspace {
    NearAirspace {
        sector,
        status,
        entry_s: match status {
            AirspaceStatus::Ahead | AirspaceStatus::AheadAndNear => Some(123.0),
            AirspaceStatus::Inside | AirspaceStatus::Near => None,
        },
    }
}

fn perry() -> AirspaceSector {
    sector("North Perry", "CL D", Some(Airspace::ClassD))
}

/// Four of them, each standing to the aircraft in another way.
fn four() -> [NearAirspace; 4] {
    let class_b = sector("Miami", "CL B", Some(Airspace::ClassB));
    [
        near(perry(), AirspaceStatus::Inside),
        near(sector("Opa Locka", "CL D", None), AirspaceStatus::Ahead),
        near(class_b, AirspaceStatus::AheadAndNear),
        near(sector("Homestead", "MOA", None), AirspaceStatus::Near),
    ]
}

impl Bench {
    /// Tells the unit of `spaces`, and of the one that it asks about.
    pub(super) fn tell_airspaces(&mut self, spaces: &[NearAirspace], asked: Option<AirspaceFacts>) {
        let mut near = [None; AIRSPACES];
        for (place, space) in near.iter_mut().zip(spaces) {
            *place = Some(*space);
        }
        self.inputs.airspaces = Some(Airspaces {
            has_database: true,
            near,
            asked,
        });
        self.wait(STEP_S);
    }

    /// The list, told of `spaces`.
    fn among(spaces: &[NearAirspace]) -> Self {
        let mut bench = Self::new();
        bench.show_airspaces(spaces);
        bench
    }

    /// Opens the list, told of `spaces`.
    fn show_airspaces(&mut self, spaces: &[NearAirspace]) {
        self.touch(Touch::Home(HomeKey::Nearest)).unwrap();
        let list = NearestTouch::Menu(NearestKey::Airspace);
        self.touch(Touch::Nearest(list)).unwrap();
        self.tell_airspaces(spaces, None);
    }

    fn open_airspace(&mut self, line: usize) -> Result<(), Refused> {
        self.touch(Touch::Nearest(NearestTouch::Airspace(line)))
    }
}

/// The names in view.
fn names(bench: &Bench) -> Vec<String> {
    match bench.page() {
        PageView::Nearest(NearestView::Airspaces(view)) => {
            let lines = view.lines.iter().flatten();
            lines
                .map(|near| near.sector.name.as_str().to_owned())
                .collect()
        }
        page => panic!("{page:?}"),
    }
}

fn airspace(bench: &Bench) -> AirspaceView {
    match info(bench) {
        InfoView::Airspace(view) => view,
        page => panic!("{page:?}"),
    }
}

fn facts(standing: Option<(AirspaceStatus, Option<f64>)>, tuned: bool) -> AirspaceFacts {
    let mut services = [None; AIRSPACE_SERVICES];
    if tuned {
        services[0] = Some(Service {
            name: text("Tower"),
            frequency: Frequency::Com(com(132_100)),
            is_common: false,
            details: None,
        });
    }
    AirspaceFacts {
        sector: perry(),
        contact: text("North Perry Twr"),
        standing,
        services,
    }
}

// Fig. 12-18.
#[test]
fn the_list_has_those_of_which_the_crew_is_told() {
    let mut bench = Bench::among(&four());
    assert_eq!(AirspacesView::TITLE, "Nearest Airspace");
    assert_eq!(names(&bench), ["North Perry", "Opa Locka", "Miami"]);
    bench.touch(Touch::Down).unwrap();
    assert_eq!(names(&bench), ["Opa Locka", "Miami", "Homestead"]);
    assert_eq!(bench.touch(Touch::Down), NOT_THERE);
    assert_eq!(bench.open_airspace(3), NOT_THERE);
    bench.open_airspace(1).unwrap();
    assert_eq!(airspace(&bench).sector.name, text("Miami"));
}

/// What is not known is not taken for what is not there.
#[test]
fn an_empty_list_says_why() {
    let none = |bench: &Bench| match bench.page() {
        PageView::Nearest(NearestView::Airspaces(view)) => view.none,
        page => panic!("{page:?}"),
    };
    assert_eq!(none(&Bench::among(&four())), None);

    let mut bench = Bench::among(&[]);
    assert_eq!(names(&bench), [""; 0]);
    assert_eq!(bench.open_airspace(0), NOT_THERE);
    assert_eq!(none(&bench), Some(NoAirspace::Alerts));
    let told = bench.inputs.airspaces.as_mut().unwrap();
    told.has_database = false;
    bench.wait(STEP_S);
    assert_eq!(none(&bench), Some(NoAirspace::Database));
    bench.inputs.airspaces = None;
    bench.wait(STEP_S);
    assert_eq!(names(&bench), [""; 0]);
    assert_eq!(none(&bench), Some(NoAirspace::Position));

    let mut memory = memory();
    memory.settings.alerts.airspace[0] = true;
    let mut bench = Bench::of(memory, setup());
    bench.show_airspaces(&[]);
    assert_eq!(none(&bench), Some(NoAirspace::Near));
}

// Sec. 15.5: what the crew has chosen for the alerts holds for the list too.
#[test]
fn it_watches_those_that_the_crew_has_chosen() {
    let mut bench = Bench::new();
    let before = bench.unit.watches_airspaces().unwrap();
    assert_eq!(before, bench.unit.memory().settings.alerts);
    let mut memory = memory();
    memory.settings.alerts.airspace = [true; 6];
    memory.settings.alerts.buffer_ft = 200;
    let chosen = memory.settings.alerts;
    bench = Bench::of(memory, setup());
    assert_eq!(bench.unit.watches_airspaces(), Some(chosen));
    let starting = Bench::starting(memory, None);
    assert_eq!(starting.unit.watches_airspaces(), None);
}

// Fig. 12-19.
#[test]
fn the_page_of_one_tells_who_controls_it_and_how_it_stands_now() {
    let mut bench = Bench::among(&four());
    assert_eq!(bench.unit.asks_airspace(), None);
    bench.open_airspace(0).unwrap();
    assert_eq!(bench.unit.asks_airspace(), Some(perry()));
    let bare = airspace(&bench);
    assert_eq!((bare.contact, bare.standing), (Text::EMPTY, None));
    let frequencies = Touch::Info(InfoTouch::Frequencies);
    assert_eq!(bench.touch(frequencies), NOT_THERE);

    let ahead = Some((AirspaceStatus::Ahead, Some(61.0)));
    bench.tell_airspaces(&four(), Some(facts(ahead, false)));
    let told = airspace(&bench);
    assert_eq!(told.contact, text("North Perry Twr"));
    assert_eq!((told.standing, told.has_frequencies), (ahead, false));
    assert_eq!(bench.touch(frequencies), NOT_THERE);
    assert_eq!(bench.touch(Touch::Info(InfoTouch::Preview)), NOT_THERE);
    assert_eq!(bench.view().notice, Some(Notice::NotAvailable));

    // The aircraft has gone by: it is not in the list any more, and its page stays.
    bench.tell_airspaces(&[], Some(facts(None, true)));
    let told = airspace(&bench);
    assert_eq!((told.sector, told.standing), (perry(), None));
    assert!(told.has_frequencies);
}

#[test]
fn an_answer_about_another_airspace_is_not_shown() {
    let mut bench = Bench::among(&four());
    bench.open_airspace(1).unwrap();
    bench.tell_airspaces(&four(), Some(facts(None, true)));
    let told = airspace(&bench);
    assert_eq!((told.contact, told.has_frequencies), (Text::EMPTY, false));
}

// Sec. 12.8 and 16: each of the four ways has its message, from when it comes until it goes.
#[test]
fn the_crew_is_told_how_the_airspaces_stand_on_every_page() {
    let messages = [
        (AirspaceStatus::Inside, Message::AirspaceInside),
        (AirspaceStatus::Ahead, Message::AirspaceAhead),
        (AirspaceStatus::AheadAndNear, Message::AirspaceAheadAndNear),
        (AirspaceStatus::Near, Message::AirspaceNear),
    ];
    for (status, message) in messages {
        let mut bench = Bench::new();
        bench.tell_airspaces(&[near(perry(), status)], None);
        assert_eq!(bench.messages(), [message]);
        assert_eq!(message.title("NAV").to_string(), "AIRSPACE ALERT");
        bench.tell_airspaces(&[], None);
        assert_eq!(bench.messages(), []);
    }
    let mut bench = Bench::new();
    bench.tell_airspaces(&four(), None);
    assert_eq!(bench.messages().len(), 4);
}

// Sec. 7.2.5: a frequency goes to the radio from here as from the page of an airport.
#[test]
fn its_frequencies_are_listed_and_tuned() {
    let mut bench = Bench::among(&four());
    bench.open_airspace(0).unwrap();
    bench.tell_airspaces(&four(), Some(facts(None, true)));
    bench.touch(Touch::Info(InfoTouch::Frequencies)).unwrap();
    assert_eq!(bench.unit.asks_airspace(), Some(perry()));
    match info(&bench) {
        InfoView::Services(view) => {
            assert_eq!(view.of, text("North Perry"));
            assert_eq!(view.lines.iter().flatten().count(), 1);
        }
        page => panic!("{page:?}"),
    }
    bench.touch(Touch::Info(InfoTouch::Service(0))).unwrap();
    assert_eq!(bench.khz(Side::Com), [118_000, 132_100]);
    bench.touch(Touch::Back).unwrap();
    assert_eq!(airspace(&bench).sector, perry());
}
