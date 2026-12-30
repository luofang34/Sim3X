//! The pages with what is known of a waypoint (190-01004-03 Rev. P, sec. 7).

use super::direct::magnetic;
use super::*;

const NOT_THERE: Result<(), Refused> = Err(Refused::KeyInhibited);

/// `ident` of that `kind`, three degrees of longitude to the west of the airports.
pub(super) fn waypoint(ident: &str, kind: WaypointKind) -> Place {
    let mut place = place(ident, "Somewhere");
    place.waypoint.kind = kind;
    place.waypoint.longitude = Longitude::new(-77.0).unwrap();
    place
}

/// What the databases tell of `place`, where north by the compass is 8 degrees to the west.
pub(super) fn facts(place: Place) -> Facts {
    Facts {
        place,
        what: Text::EMPTY,
        city: text("Some City"),
        area: text("NE USA"),
        variation_deg: -8.0,
        class: Text::EMPTY,
        khz: None,
        nearest: None,
        airport: None,
        user: None,
    }
}

fn runway(ends: [&str; 2], lights: Lights) -> RunwayFacts {
    RunwayFacts {
        ends: ends.map(text),
        size_ft: [8_703.0, 150.0],
        surface: text("Hard"),
        traffic: [Some(Traffic::Left); 2],
        lights,
    }
}

fn service(name: &str, frequency: Frequency, details: Option<&str>) -> Service {
    Service {
        name: text(name),
        frequency,
        is_common: name == "Tower",
        details: details.map(text),
    }
}

/// Everything there is of an airport: two runways, the second with lights on a frequency, and four
/// frequencies.
pub(super) fn airport() -> AirportFacts {
    let mut runways = [None; RUNWAYS];
    let lit = Lights::Piloted(Frequency::Com(com(118_200)));
    let both = [
        runway(["12", "30"], Lights::None),
        runway(["08", "26"], lit),
    ];
    for (place, runway) in runways.iter_mut().zip(both) {
        *place = Some(runway);
    }
    let mut services = [None; SERVICES];
    let four = [
        service("Tower", Frequency::Com(com(118_200)), None),
        service("Unicom", Frequency::Com(com(122_950)), None),
        service("Departure", Frequency::Com(com(126_700)), Some("06-21")),
        service("ILS 26", Frequency::Nav(nav(108_500)), None),
    ];
    for (place, service) in services.iter_mut().zip(four) {
        *place = Some(service);
    }
    let mut vrps = [None; VRPS];
    let four_vrps = [
        place("PZTES", "Tessera Ad"),
        place("PZN2", "N2 Valecenter"),
        place("PZVEN", "Ven Ndb L"),
        place("PZST", "Station"),
    ];
    for (slot, vrp) in vrps.iter_mut().zip(four_vrps) {
        *slot = Some(VrpEntry {
            waypoint: Waypoint {
                kind: WaypointKind::Visual,
                ..vrp.waypoint
            },
            name: vrp.name,
        });
    }
    AirportFacts {
        elevation_ft: Some(4_154.0),
        fuel: Some(text("Avgas/Jet")),
        ahead_min: Some(-420),
        runways,
        services,
        vrps,
        weather: AirportWeather::default(),
        notams: [None; NOTAMS],
    }
}

impl Bench {
    pub(super) fn info(&mut self, touch: InfoTouch) -> Result<(), Refused> {
        self.touch(Touch::Info(touch))
    }

    pub(super) fn of_airport(&mut self, key: AirportKey) -> Result<(), Refused> {
        self.info(InfoTouch::Airport(key))
    }

    pub(super) fn tell(&mut self, facts: Facts) {
        self.inputs.page = Some(PageAnswer::Facts(facts));
        self.wait(STEP_S);
    }

    /// The page of the kind of `known`, once that was entered on it.
    fn informed(known: Facts) -> Self {
        let mut bench = Self::new();
        bench.inputs.variation.deg = Some(-11.0);
        bench.touch(Touch::Home(HomeKey::WaypointInfo)).unwrap();
        let Waypoint { ident, kind, .. } = known.place.waypoint;
        bench.info(InfoTouch::Menu(InfoKey::Kind(kind))).unwrap();
        bench.info(InfoTouch::Waypoint).unwrap();
        bench.look_up(ident.as_str(), &[known.place], None);
        bench.touch(Touch::Enter).unwrap();
        bench.tell(known);
        bench
    }
}

/// An airport with everything there is.
fn at_airport() -> Bench {
    let airport = airport();
    Bench::informed(Facts {
        what: text("Public"),
        airport: Some(airport),
        ..facts(waypoint("KTWF", WaypointKind::Airport))
    })
}

pub(super) fn info(bench: &Bench) -> InfoView {
    match bench.page() {
        PageView::Info(view) => view,
        page => panic!("{page:?}"),
    }
}

fn point_page(bench: &Bench) -> PointView {
    match info(bench) {
        InfoView::Point(view) => view,
        page => panic!("{page:?}"),
    }
}

/// The names of the frequencies in view.
fn services(bench: &Bench) -> Vec<String> {
    match info(bench) {
        InfoView::Services(view) => {
            let lines = view.lines.into_iter().flatten();
            lines.map(|line| line.name.as_str().to_owned()).collect()
        }
        page => panic!("{page:?}"),
    }
}

// Sec. 7.1, fig. 7-1.
#[test]
fn a_waypoint_is_chosen_by_its_kind_and_then_by_its_identifier() {
    let mut bench = Bench::new();
    bench.touch(Touch::Home(HomeKey::WaypointInfo)).unwrap();
    assert_eq!(info(&bench), InfoView::Menu);
    assert_eq!(bench.info(InfoTouch::Menu(InfoKey::Import)), NOT_THERE);
    assert_eq!(bench.view().notice, Some(Notice::NotAvailable));
    let vor = InfoKey::Kind(WaypointKind::Vor);
    bench.info(InfoTouch::Menu(vor)).unwrap();
    assert_eq!(point_page(&bench).chosen, None);
    assert_eq!(bench.unit.asks_about(), None);
    assert_eq!(bench.info(InfoTouch::Preview), NOT_THERE);
    assert_eq!(bench.info(InfoTouch::Frequency), NOT_THERE);

    bench.info(InfoTouch::Waypoint).unwrap();
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    let pie = waypoint("PIE", WaypointKind::Vor);
    bench.look_up("PIE", &[pie], None);
    let ident = text("PIE");
    let looks_for = Search::Called {
        ident,
        around: Around::Aircraft,
        kind: Some(WaypointKind::Vor),
    };
    assert_eq!(bench.unit.search(), Some(looks_for));
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(
        bench.unit.take_request(),
        None,
        "the plan has no part in it"
    );
    assert_eq!(bench.unit.asks_about(), Some(pie.waypoint));
    assert_eq!(point_page(&bench).chosen, Some(pie.waypoint));
    assert!(point_page(&bench).name.is_empty(), "nobody has told yet");
    bench.touch(Touch::Back).unwrap();
    assert_eq!(info(&bench), InfoView::Menu);
}

// Sec. 1.12.1.
#[test]
fn one_of_several_that_are_called_alike_is_chosen_from_their_list() {
    let mut bench = Bench::new();
    bench.touch(Touch::Home(HomeKey::WaypointInfo)).unwrap();
    let ndb = InfoKey::Kind(WaypointKind::Ndb);
    bench.info(InfoTouch::Menu(ndb)).unwrap();
    bench.info(InfoTouch::Waypoint).unwrap();
    let mut other = waypoint("AM", WaypointKind::Ndb);
    other.waypoint.longitude = Longitude::new(5.0).unwrap();
    let near = waypoint("AM", WaypointKind::Ndb);
    bench.look_up("AM", &[near, other], None);
    bench.touch(Touch::Enter).unwrap();
    bench.find(&[near, other], None);
    bench.plan(PlanTouch::Found(1)).unwrap();
    assert_eq!(point_page(&bench).chosen, Some(other.waypoint));
}

// Sec. 7.4, fig. 7-18 and 12-10.
#[test]
fn a_range_has_its_frequency_on_a_key_and_the_nearest_airport_beside_it() {
    let mut nearest = waypoint("KPIE", WaypointKind::Airport);
    nearest.bearing = Direction::new(310.0).ok();
    let mut bench = Bench::informed(Facts {
        what: text("VORTAC"),
        class: text("High Altitude"),
        khz: Some(116_400),
        nearest: Some(nearest),
        ..facts(waypoint("PIE", WaypointKind::Vor))
    });
    let shown = point_page(&bench);
    assert_eq!(shown.bearing, Some(magnetic(41.0)), "north at the aircraft");
    let beside = shown.nearest.unwrap();
    assert_eq!(beside.bearing, Some(magnetic(318.0)), "north there");
    assert_eq!(shown.nearest_title(), "Nearest Airport");
    let written = shown.position.unwrap().map(|part| part.to_string());
    assert_eq!(written, ["N41\u{b0}00.00'", "W077\u{b0}00.00'"]);
    assert_eq!(shown.keys, [None; AirportKey::ALL.len()]);

    assert_eq!(bench.window().side, Side::Com);
    bench.info(InfoTouch::Frequency).unwrap();
    assert_eq!(bench.khz(Side::Nav), [110_300, 116_400]);
    assert_eq!(bench.window().side, Side::Nav, "where it stands now");
    assert_eq!(point_page(&bench), shown, "the page stays");
    assert_eq!(bench.of_airport(AirportKey::Info), NOT_THERE);
    bench.info(InfoTouch::Preview).unwrap();
    let expected = PreviewOf::Waypoint(waypoint("PIE", WaypointKind::Vor).waypoint);
    assert_eq!(bench.unit.preview().map(|asked| asked.of), Some(expected));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(point_page(&bench), shown);
}

// Sec. 7.6, fig. 7-20.
#[test]
fn no_radio_is_tuned_to_a_beacon() {
    let mut bench = Bench::informed(Facts {
        class: text("Compass Locator"),
        khz: Some(388),
        ..facts(waypoint("AM", WaypointKind::Ndb))
    });
    let shown = point_page(&bench);
    assert_eq!((shown.khz, shown.frequency), (Some(388), None));
    let before = bench.khz(Side::Nav);
    assert_eq!(bench.info(InfoTouch::Frequency), NOT_THERE);
    assert_eq!(bench.khz(Side::Nav), before);
}

// Sec. 7.2 and 7.2.1, fig. 7-4 and 7-5.
#[test]
fn an_airport_has_its_keys_and_a_page_with_more() {
    let mut bench = at_airport();
    let keys = point_page(&bench).keys.map(Option::unwrap);
    assert_eq!(keys.map(|(key, _)| key), AirportKey::ALL);
    assert!(keys.into_iter().all(|(_, works)| works));
    bench.of_airport(AirportKey::Weather).unwrap();
    assert!(matches!(info(&bench), InfoView::Weather(_)));
    bench.touch(Touch::Back).unwrap();
    bench.of_airport(AirportKey::Notices).unwrap();
    assert!(matches!(info(&bench), InfoView::Notices(_)));
    bench.touch(Touch::Back).unwrap();
    bench.of_airport(AirportKey::Preview).unwrap();
    assert_eq!(
        bench.unit.preview().map(|asked| asked.of),
        Some(PreviewOf::Waypoint(
            waypoint("KTWF", WaypointKind::Airport).waypoint
        ))
    );
    bench.touch(Touch::Back).unwrap();
    bench.of_airport(AirportKey::Info).unwrap();
    let InfoView::Airport(shown) = info(&bench) else {
        panic!("{:?}", info(&bench));
    };
    assert_eq!(shown.elevation_ft, Some(4_154.0));
    assert_eq!(shown.ahead_min, Some(-420));
    assert_eq!(shown.what, text("Public"));
    assert_eq!(bench.view().right, Right::Empty);
}

#[test]
fn a_key_to_what_nobody_has_told_is_dead() {
    let known = facts(waypoint("KTWF", WaypointKind::Airport));
    let mut bench = Bench::informed(known);
    let dead = point_page(&bench).keys.into_iter().flatten();
    let dead: Vec<AirportKey> = dead
        .filter_map(|(key, works)| (!works).then_some(key))
        .collect();
    let keys = [
        AirportKey::Info,
        AirportKey::Runways,
        AirportKey::Vrps,
        AirportKey::Services,
    ];
    assert_eq!(dead, keys);
    for key in keys {
        assert_eq!(bench.of_airport(key), NOT_THERE);
        assert_eq!(bench.view().notice, None, "{key:?}");
    }
}

// Sec. 7.2.4, fig. 7-9 and 7-10.
#[test]
fn a_runway_is_chosen_from_the_list_and_its_lights_are_tuned() {
    let mut bench = at_airport();
    bench.of_airport(AirportKey::Runways).unwrap();
    let ends = |bench: &Bench| match info(bench) {
        InfoView::Runway(view) => view.runway.ends,
        page => panic!("{page:?}"),
    };
    assert_eq!(ends(&bench), ["12", "30"].map(text));
    assert_eq!(bench.info(InfoTouch::Lights), NOT_THERE, "it has none");
    bench.info(InfoTouch::Runway).unwrap();
    let InfoView::Runways(list) = info(&bench) else {
        panic!("{:?}", info(&bench));
    };
    let chosen = list
        .lines
        .into_iter()
        .flatten()
        .map(|(_, _, chosen)| chosen);
    assert!(chosen.eq([true, false]));
    assert_eq!(bench.info(InfoTouch::Choose(2)), NOT_THERE);
    bench.info(InfoTouch::Choose(1)).unwrap();
    assert_eq!(ends(&bench), ["08", "26"].map(text));
    bench.info(InfoTouch::Lights).unwrap();
    assert_eq!(bench.khz(Side::Com), [118_000, 118_200]);
    bench.touch(Touch::Back).unwrap();
    assert_eq!(point_page(&bench).kind, WaypointKind::Airport);
}

// Sec. 7.2.5, fig. 7-11 and 7-12.
#[test]
fn a_frequency_goes_to_the_radio_it_is_for() {
    let mut bench = at_airport();
    bench.of_airport(AirportKey::Services).unwrap();
    assert_eq!(services(&bench), ["Tower", "Unicom", "Departure"]);
    bench.info(InfoTouch::Service(1)).unwrap();
    assert_eq!(bench.khz(Side::Com), [118_000, 122_950]);
    assert_eq!(bench.info(InfoTouch::More(0)), NOT_THERE, "all is said");
    assert_eq!(bench.info(InfoTouch::Service(3)), NOT_THERE, "out of view");
    bench.info(InfoTouch::More(2)).unwrap();
    assert!(matches!(info(&bench), InfoView::Service(_)));
    bench.info(InfoTouch::Detailed).unwrap();
    assert_eq!(bench.khz(Side::Com), [118_000, 126_700]);

    bench.touch(Touch::Back).unwrap();
    bench.touch(Touch::Down).unwrap();
    assert_eq!(services(&bench), ["Unicom", "Departure", "ILS 26"]);
    let keys = ScrollKeys {
        first: 1,
        in_view: 3,
        rows: 4,
    };
    assert_eq!(bench.view().right, Right::Scroll(keys));
    bench.info(InfoTouch::Service(2)).unwrap();
    assert_eq!(bench.khz(Side::Nav), [110_300, 108_500]);
    assert_eq!(bench.window().side, Side::Nav);
    bench.info(InfoTouch::Service(0)).unwrap();
    assert_eq!(bench.window().side, Side::Com);
}

#[test]
fn a_radio_that_is_silent_is_not_tuned() {
    let mut bench = at_airport();
    bench.of_airport(AirportKey::Services).unwrap();
    bench.inputs.faults.com.is_silent = true;
    bench.wait(STEP_S);
    let refused = Err(Refused::UnitFailed);
    assert_eq!(bench.info(InfoTouch::Service(0)), refused);
    assert_eq!(bench.window().side, Side::Com);
    assert_eq!(services(&bench).len(), 3, "the page stays");
}

// Sec. 4.2.1.4 and 12.1.
#[test]
fn a_point_of_the_plan_has_its_page_and_can_be_flown_to_from_there() {
    let mut bench = planning(plan(&["KA", "KB", "KC"], Some(1)));
    bench.plan(PlanTouch::Point(2)).unwrap();
    bench.of_point(WaypointKey::Info).unwrap();
    let there = place("KC", "").waypoint;
    assert_eq!(point_page(&bench).chosen, Some(there));
    assert_eq!(bench.unit.asks_about(), Some(there));
    bench.tell(Facts {
        airport: Some(airport()),
        ..facts(place("KC", "Somewhere"))
    });
    bench.of_airport(AirportKey::Runways).unwrap();
    bench.press(Key::DirectTo).unwrap();
    assert_eq!(bench.unit.search(), Some(Search::Chosen(there)));
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(info(&bench), InfoView::Runway(_)));
}

#[test]
fn a_waypoint_of_the_crew_in_the_plan_has_its_page() {
    let mut flown = plan(&["KA", "KB"], Some(1));
    let row = flown.rows[1].as_mut().unwrap();
    row.kind = RowKind::Waypoint(WaypointKind::User);
    let mine = waypoint("MINE", WaypointKind::User).waypoint;
    row.waypoint = Some(mine);
    let mut bench = planning(flown);
    bench.plan(PlanTouch::Point(1)).unwrap();
    bench.of_point(WaypointKey::Info).unwrap();
    let InfoView::User(shown) = info(&bench) else {
        panic!("{:?}", info(&bench));
    };
    assert_eq!(shown.chosen, Some(mine));
}

#[test]
fn an_answer_about_another_waypoint_is_not_shown() {
    let mut bench = at_airport();
    let mut other = facts(waypoint("KBOI", WaypointKind::Airport));
    other.airport = Some(airport());
    bench.of_airport(AirportKey::Runways).unwrap();
    bench.tell(other);
    let shown = point_page(&bench);
    assert_eq!(shown.chosen.unwrap().ident, text("KTWF"));
    assert_eq!((shown.name, shown.khz), (Text::EMPTY, None));
}

// Sec. 7.2.9, fig. 7-16.
#[test]
fn nearest_vrps_list_scrolls_and_opens_the_selected_vrp() {
    let mut bench = at_airport();
    bench.of_airport(AirportKey::Vrps).unwrap();
    let idents = |bench: &Bench| match info(bench) {
        InfoView::Vrps(view) => view
            .lines
            .into_iter()
            .flatten()
            .map(|vrp| vrp.waypoint.ident)
            .collect::<Vec<_>>(),
        page => panic!("{page:?}"),
    };
    assert_eq!(idents(&bench), ["PZTES", "PZN2", "PZVEN"].map(text));
    assert_eq!(bench.info(InfoTouch::Vrp(3)), NOT_THERE, "out of view");
    bench.touch(Touch::Down).unwrap();
    assert_eq!(idents(&bench), ["PZN2", "PZVEN", "PZST"].map(text));
    bench.info(InfoTouch::Vrp(1)).unwrap();
    let shown = point_page(&bench);
    assert_eq!(shown.kind, WaypointKind::Visual);
    assert_eq!(shown.chosen.unwrap().ident, text("PZVEN"));
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(info(&bench), InfoView::Vrps(_)));
}
