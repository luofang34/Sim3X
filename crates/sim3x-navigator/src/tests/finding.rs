use super::*;
use sim3x_lines::Miles;

fn ident(name: &str) -> StationIdent {
    StationIdent::new(name).unwrap()
}

fn entry(name: &str, offer: Offer) -> Option<Entry> {
    Some(Entry {
        station: ident(name),
        name: Text::new(name).unwrap(),
        distance: Miles::new(4.5).unwrap(),
        bearing: Direction::new(270.0).unwrap(),
        ahead: None,
        offer,
    })
}

fn answer(query: Query, first: [Option<Entry>; 4]) -> Option<PageAnswer> {
    let mut entries = [None; ENTRIES];
    entries[..4].copy_from_slice(&first);
    Some(PageAnswer::Stations(Answer { query, entries }))
}

fn one(khz: u32) -> Offer {
    Offer::One(Frequency::Com(com(khz)), None)
}

/// A unit on the page behind 'Find'.
fn finding(key: FindKey) -> Bench {
    let mut bench = Bench::new();
    bench.touch(Touch::StandbyWindow).unwrap();
    bench.touch(Touch::Find).unwrap();
    bench.touch(Touch::FindBy(key)).unwrap();
    bench
}

fn near(bench: &Bench) -> Vec<String> {
    let lines = match bench.page() {
        PageView::NearestFrequencies(view) => view.lines,
        PageView::Station(view) => view.lines,
        PageView::Plan(view) => view.lines,
        other => panic!("{other:?}"),
    };
    let lines = lines.into_iter().flatten();
    lines
        .map(|line| line.entry.station.as_str().to_owned())
        .collect()
}

// NTN-024
#[test]
fn find_leads_to_four_ways() {
    let mut bench = Bench::new();
    bench.touch(Touch::StandbyWindow).unwrap();
    bench.touch(Touch::Find).unwrap();
    let PageView::Find(page) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    let names = page.keys.map(FindKey::as_str);
    assert_eq!(names, ["Recent", "Nearest", "Flight Plan", "User"]);
    assert_eq!(page.title(), "Find COM Frequencies");
}

fn recent(bench: &Bench) -> Vec<u32> {
    let recent = bench.unit.memory().radios.com.lists.recent;
    recent.into_iter().flatten().map(Frequency::khz).collect()
}

// NTN-025 to NTN-027
#[test]
fn recent_has_the_last_twenty_that_were_tuned_the_last_one_first() {
    let mut bench = Bench::new();
    for _ in 0..25 {
        bench.turn(Knob::Small, 1).unwrap();
        bench.touch(Touch::ActiveWindow).unwrap();
    }
    // There and back: neither stands in the list twice.
    for _ in 0..2 {
        bench.touch(Touch::ActiveWindow).unwrap();
    }
    let all = recent(&bench);
    assert_eq!(all.len(), RECENT);
    assert_eq!(all[0], bench.khz(Side::Com)[0]);
    let mut single = all.clone();
    single.sort_unstable();
    single.dedup();
    assert_eq!(single.len(), all.len());
    bench.touch(Touch::StandbyWindow).unwrap();
    bench.touch(Touch::Find).unwrap();
    bench.touch(Touch::FindBy(FindKey::Recent)).unwrap();
    bench.touch(Touch::Drag(5)).unwrap();
    let PageView::Recent(page) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(page.lines[1].unwrap().khz(), all[6]);
    assert_eq!(bench.touch(Touch::Line(3)), Err(Refused::KeyInhibited));
    bench.touch(Touch::Line(1)).unwrap();
    assert_eq!(bench.khz(Side::Com)[1], all[6]);
    assert!(bench.is_home());
}

// NTN-028 to NTN-030, NTN-025
#[test]
fn nearest_asks_the_databases_and_leads_to_the_frequencies_of_a_station() {
    let mut bench = finding(FindKey::Nearest);
    let airports = Query::Nearest(Filter::ComAirports);
    assert_eq!(bench.unit.query(), Some(airports));
    assert_eq!(near(&bench), [""; 0]);
    let stations = [
        entry("KAAA", Offer::Several),
        entry("KBBB", one(122_800)),
        None,
        None,
    ];
    bench.inputs.page = answer(airports, stations);
    bench.wait(STEP_S);
    assert_eq!(near(&bench), ["KAAA", "KBBB"]);
    assert_eq!(EntryLine::SEVERAL, "Multiple FREQ");
    let mut single = bench;
    single.touch(Touch::Line(1)).unwrap();
    assert_eq!(single.khz(Side::Com)[1], 122_800);
    bench.touch(Touch::Line(0)).unwrap();
    let station = Query::Station(Side::Com, ident("KAAA"));
    assert_eq!(bench.unit.query(), Some(station));
    assert_eq!(near(&bench), [""; 0], "the old answer is not for this page");
    let frequencies = [
        entry("KAAA", one(121_900)),
        entry("KAAA", one(118_300)),
        None,
        None,
    ];
    bench.inputs.page = answer(station, frequencies);
    bench.wait(STEP_S);
    bench.touch(Touch::Line(1)).unwrap();
    assert_eq!(bench.khz(Side::Com), [118_000, 118_300]);
    assert!(bench.is_home());
}

// NTN-030, NTN-031
#[test]
fn the_filter_offers_the_kinds_of_its_radio() {
    let mut bench = finding(FindKey::Nearest);
    let names = |side| Filter::all(side).iter().map(|filter| filter.as_str());
    assert!(names(Side::Com).eq(["Airport", "FSS", "ARTCC"]));
    assert!(names(Side::Nav).eq(["Airport", "VOR"]));
    bench.touch(Touch::Filter(Filter::Centres)).unwrap();
    assert_eq!(bench.unit.query(), Some(Query::Nearest(Filter::Centres)));
    let other = bench.touch(Touch::Filter(Filter::Ranges));
    assert_eq!(other, Err(Refused::KeyInhibited));
}

// NTN-030, NUN-021
#[test]
fn another_filter_begins_at_the_top_of_its_list() {
    let mut bench = finding(FindKey::Nearest);
    let four = ["KAAA", "KBBB", "KCCC", "KDDD"];
    let stations = four.map(|name| entry(name, one(122_800)));
    for (filter, by, seen) in [
        (Filter::ComAirports, 1, &four[1..]),
        (Filter::Centres, 0, &four[..3]),
    ] {
        bench.touch(Touch::Filter(filter)).unwrap();
        bench.inputs.page = answer(Query::Nearest(filter), stations);
        bench.wait(STEP_S);
        bench.touch(Touch::Drag(by)).unwrap();
        assert_eq!(near(&bench), seen);
    }
}

// NTN-032
#[test]
fn more_information_opens_a_page_with_the_frequency_as_a_key() {
    let mut bench = finding(FindKey::Nearest);
    bench.touch(Touch::Filter(Filter::FlightServices)).unwrap();
    let text = Text::new("Remote outlet").unwrap();
    let detailed = Offer::One(Frequency::Com(com(122_200)), Some(text));
    let entries = [
        entry("RADIO", detailed),
        entry("OTHER", one(122_100)),
        None,
        None,
    ];
    let nearest = Query::Nearest(Filter::FlightServices);
    bench.inputs.page = answer(nearest, entries);
    bench.wait(STEP_S);
    let without = bench.touch(Touch::MoreInformation(1));
    assert_eq!(without, Err(Refused::KeyInhibited));
    bench.touch(Touch::MoreInformation(0)).unwrap();
    let details = |bench: &Bench| match bench.page() {
        PageView::Details(view) => view.details,
        other => panic!("{other:?}"),
    };
    assert_eq!(details(&bench), None);
    let station = bench.unit.query().unwrap();
    bench.inputs.page = answer(station, entries);
    bench.wait(STEP_S);
    assert_eq!(details(&bench), Some(text));
    bench.touch(Touch::DetailedFrequency).unwrap();
    assert_eq!(bench.khz(Side::Com)[1], 122_200);
}

// NTN-034
#[test]
fn without_a_plan_its_list_is_empty_and_says_so() {
    let mut bench = finding(FindKey::FlightPlan);
    let PageView::Plan(page) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!((page.side, page.has_plan), (Side::Com, false));
    assert!(near(&bench).is_empty());
    assert_eq!(PlanView::EMPTY, "No active flight plan");
    assert_eq!(bench.touch(Touch::Line(0)), Err(Refused::KeyInhibited));
}

/// 190-01004-03 Rev. P, sec. 3.3.1.3
#[test]
fn the_stations_of_the_plan_lead_to_their_frequencies() {
    let mut bench = finding(FindKey::FlightPlan);
    let of_plan = Query::Plan(Side::Com);
    assert_eq!(bench.unit.query(), Some(of_plan));
    let stations = [
        entry("KAAA", Offer::Several),
        entry("KBBB", one(122_800)),
        None,
        None,
    ];
    bench.inputs.page = answer(of_plan, stations);
    bench.wait(STEP_S);
    assert_eq!(near(&bench), ["KAAA", "KBBB"]);
    let mut several = bench;
    several.touch(Touch::Line(0)).unwrap();
    let station = Query::Station(Side::Com, ident("KAAA"));
    assert_eq!(several.unit.query(), Some(station));
    bench.touch(Touch::Line(1)).unwrap();
    assert_eq!(bench.khz(Side::Com)[1], 122_800);
    assert!(bench.is_home());
}

// NTN-035
#[test]
fn without_a_position_nothing_is_near() {
    let mut bench = finding(FindKey::Nearest);
    let query = Query::Nearest(Filter::ComAirports);
    bench.inputs.page = answer(query, [entry("KAAA", one(121_900)), None, None, None]);
    bench.wait(STEP_S);
    assert_eq!(near(&bench), ["KAAA"]);
    bench.inputs.faults.satellites.is_silent = true;
    bench.wait(STEP_S);
    assert_eq!(near(&bench), [""; 0]);
    assert_eq!(bench.unit.query(), None);
    assert_eq!(bench.touch(Touch::Line(0)), Err(Refused::KeyInhibited));
}

#[test]
fn a_frequency_that_the_radio_cannot_be_tuned_to_is_refused() {
    let mut bench = finding(FindKey::Nearest);
    let query = Query::Nearest(Filter::ComAirports);
    let wrong = Offer::One(Frequency::Nav(nav(110_300)), None);
    let entries = [
        entry("KAAA", one(121_905)),
        entry("KBBB", wrong),
        None,
        None,
    ];
    bench.inputs.page = answer(query, entries);
    bench.wait(STEP_S);
    for line in [0, 1] {
        let refused = bench.touch(Touch::Line(line));
        assert_eq!(refused, Err(Refused::FrequencyOutOfRange));
    }
    assert_eq!(bench.khz(Side::Com), [118_000, 124_850]);
    assert_eq!(bench.khz(Side::Nav), [110_300, 113_000]);
}

// NSY-039
#[test]
fn a_track_and_a_bearing_count_from_the_north_that_was_chosen() {
    let mut bench = finding(FindKey::Nearest);
    let airports = Query::Nearest(Filter::ComAirports);
    let mut report = report();
    report.track = Direction::new(355.0).ok();
    bench.inputs.satellites.report = Some(report);
    bench.inputs.page = answer(airports, [entry("KAAA", Offer::Several), None, None, None]);
    bench.unit.memory.settings.field = Field::Data(FieldData::Track);
    for (from, own, variation_deg, expected) in [
        (NavAngle::Magnetic, 0, Some(-11.0), Some([6.0, 281.0])),
        (NavAngle::Magnetic, 0, None, None),
        (NavAngle::True, 0, Some(-11.0), Some([355.0, 270.0])),
        (NavAngle::User, 20, Some(-11.0), Some([335.0, 250.0])),
    ] {
        let units = &mut bench.unit.memory.settings.units;
        (units.angle, units.variation) = (from, own);
        bench.inputs.variation.deg = variation_deg;
        bench.wait(STEP_S);
        let value = bench.view().field.unwrap().value;
        let PageView::NearestFrequencies(page) = bench.page() else {
            panic!("{:?}", bench.page());
        };
        let angle = |deg| Angle {
            direction: Direction::new(deg).unwrap(),
            from,
        };
        let [track, bearing] = expected.map_or([None; 2], |both| both.map(|deg| Some(angle(deg))));
        assert_eq!(value, track.map(FieldValue::Angle));
        assert_eq!(page.lines[0].unwrap().bearing, bearing);
    }
}
