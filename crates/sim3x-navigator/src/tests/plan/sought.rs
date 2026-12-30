//! The ways to a waypoint whose identifier the crew does not know (190-01004-03 Rev. P, sec. 4.1).

use super::direct::magnetic;
use super::*;

impl Bench {
    /// The page with the ways, from the key for one more waypoint of a plan with `idents`.
    fn finding(idents: &[&str]) -> Self {
        let mut bench = planning(plan(idents, None));
        bench.plan(PlanTouch::Add).unwrap();
        bench.plan(PlanTouch::Find).unwrap();
        bench
    }

    fn look_in(&mut self, source: WaypointSource) {
        self.plan(PlanTouch::FindIn(source)).unwrap();
    }

    fn sign(&mut self, words: &str) {
        for sign in words.chars() {
            self.touch(Touch::Sign(sign)).unwrap();
        }
    }
}

fn sought(bench: &Bench) -> SoughtView {
    match page(bench) {
        PlanPageView::Find(view) => view,
        page => panic!("{page:?}"),
    }
}

fn found(bench: &Bench) -> SoughtList {
    match sought(bench) {
        SoughtView::List(list) => list,
        view => panic!("{view:?}"),
    }
}

fn words(bench: &Bench) -> SoughtWords {
    match sought(bench) {
        SoughtView::Words(words) => words,
        view => panic!("{view:?}"),
    }
}

/// What is looked for with `words` in a list from which any waypoint can be taken.
fn any(source: WaypointSource, words: &str) -> Option<Search> {
    Some(Search::Sought(Sought {
        source,
        words: text(words),
        kind: None,
    }))
}

// Fig. 4-6: the six keys, and 'Back' and nothing else at the left.
#[test]
fn the_key_beside_the_keypad_leads_to_six_ways() {
    let mut bench = planning(plan(&["KA"], None));
    bench.plan(PlanTouch::Add).unwrap();
    assert_eq!(bench.view().left.key, Some(LeftKey::FindWaypoint));
    bench.plan(PlanTouch::Find).unwrap();
    assert_eq!(
        (sought(&bench), SoughtView::MENU),
        (SoughtView::Menu, "Find Waypoints")
    );
    let left = bench.view().left;
    assert_eq!((left.key, left.back), (None, Some(BackKey::Back)));
    let ways = [
        "Recent",
        "Nearest",
        "Flight Plan",
        "User",
        "Search by\nName",
        "Search by\nCity",
    ];
    assert_eq!(WaypointSource::WORDS, ways);
    assert_eq!(bench.unit.search(), None);
    assert_eq!(bench.touch(Touch::Enter), REFUSED);
    assert_eq!(bench.plan(PlanTouch::Found(0)), REFUSED);
    bench.touch(Touch::Back).unwrap();
    assert_eq!(keypad(&bench).entry.text(), Text::EMPTY);
}

#[test]
fn a_waypoint_that_was_entered_lately_goes_into_the_plan() {
    let mut bench = Bench::finding(&["KA"]);
    bench.inputs.variation.deg = Some(-11.0);
    bench.look_in(WaypointSource::Recent);
    assert_eq!(bench.unit.search(), any(WaypointSource::Recent, ""));
    assert!(!found(&bench).is_empty, "nobody has told yet");
    let known = [place("KB", "One"), place("KC", "Two")];
    bench.find(&known, None);
    let list = found(&bench);
    assert_eq!(list.title(), "Recent Waypoints");
    let [first, second, third] = list.lines;
    assert_eq!([first, second].map(|line| line.unwrap().place), known);
    assert_eq!((third, list.is_empty), (None, false));
    // As the list beside the direct course shows it.
    let bearing = first.unwrap().bearing;
    assert_eq!(bearing, Some(magnetic(41.0)));
    assert_eq!(bench.plan(PlanTouch::Found(2)), REFUSED);
    bench.plan(PlanTouch::Found(1)).unwrap();
    let asked = bench.unit.take_request();
    assert_eq!(asked, Some(PlanRequest::Append(known[1].waypoint)));
    assert_eq!(idents(&bench), ["KA", "Add Waypoint"]);
}

#[test]
fn a_list_moves_and_tells_when_there_is_nothing() {
    let mut bench = Bench::finding(&["KA"]);
    bench.look_in(WaypointSource::Plan);
    assert_eq!(bench.unit.search(), any(WaypointSource::Plan, ""));
    assert_eq!(found(&bench).title(), "Flight Plan Waypoints");
    let four = ["K1", "K2", "K3", "K4"].map(|ident| place(ident, ""));
    bench.find(&four, None);
    assert_eq!(bench.touch(Touch::Up), REFUSED);
    bench.touch(Touch::Down).unwrap();
    let [.., last] = found(&bench).lines;
    assert_eq!(last.unwrap().place, four[3]);
    assert_eq!(bench.touch(Touch::Down), REFUSED);
    bench.plan(PlanTouch::Found(2)).unwrap();
    let asked = bench.unit.take_request();
    assert_eq!(asked, Some(PlanRequest::Append(four[3].waypoint)));

    let mut bench = Bench::finding(&["KA"]);
    bench.look_in(WaypointSource::User);
    assert_eq!(bench.unit.search(), any(WaypointSource::User, ""));
    bench.find(&[], None);
    let list = found(&bench);
    assert_eq!((list.title(), list.is_empty), ("User Waypoints", true));
    assert_eq!(bench.plan(PlanTouch::Found(0)), REFUSED);
}

#[test]
fn a_part_of_a_name_or_of_a_city_is_entered_first() {
    for (source, label, title) in [
        (WaypointSource::Name, "Name", "Search by Name"),
        (WaypointSource::City, "City", "Search by City"),
    ] {
        let mut bench = Bench::finding(&["KA"]);
        bench.look_in(source);
        assert_eq!((words(&bench).label(), bench.unit.search()), (label, None));
        assert_eq!(bench.touch(Touch::Enter), REFUSED);
        bench.sign(" ");
        assert_eq!(bench.touch(Touch::Enter), REFUSED, "a blank is no name");
        bench.touch(Touch::Erase).unwrap();
        bench.sign("NEW YORKX");
        bench.touch(Touch::Erase).unwrap();
        assert_eq!(words(&bench).entry.text().as_str(), "NEW YORK");
        assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
        bench.touch(Touch::Enter).unwrap();
        assert_eq!(bench.unit.search(), any(source, "NEW YORK"));
        let kennedy = place("KJFK", "Kennedy");
        bench.find(&[kennedy], None);
        assert_eq!(found(&bench).title(), title);
        // Another part of the name is entered on the way back.
        bench.touch(Touch::Back).unwrap();
        assert_eq!(words(&bench).entry.text().as_str(), "NEW YORK");
        bench.touch(Touch::Enter).unwrap();
        bench.find(&[kennedy], None);
        bench.plan(PlanTouch::Found(0)).unwrap();
        let asked = bench.unit.take_request();
        assert_eq!(asked, Some(PlanRequest::Append(kennedy.waypoint)));
    }
}

/// The nearest airports are those that the crew has said it wants to see (sec. 12.2).
#[test]
fn the_nearest_are_of_the_kind_that_is_wanted() {
    let wanted = Bench::new().unit.memory().settings.nearest;
    let mut bench = Bench::finding(&["KA"]);
    bench.look_in(WaypointSource::Nearest);
    let airports = Search::NearestAirports(wanted);
    assert_eq!(bench.unit.search(), Some(airports));
    assert_eq!(found(&bench).title(), "Nearest Waypoints");

    let mut bench = Bench::new();
    bench.touch(Touch::Home(HomeKey::WaypointInfo)).unwrap();
    bench
        .touch(Touch::Info(InfoTouch::Menu(InfoKey::Kind(
            WaypointKind::Vor,
        ))))
        .unwrap();
    bench.touch(Touch::Info(InfoTouch::Waypoint)).unwrap();
    bench.plan(PlanTouch::Find).unwrap();
    bench.look_in(WaypointSource::Nearest);
    assert_eq!(
        bench.unit.search(),
        Some(Search::Nearest(WaypointKind::Vor))
    );
    bench.touch(Touch::Back).unwrap();
    bench.look_in(WaypointSource::Recent);
    let ranges = Sought {
        source: WaypointSource::Recent,
        words: Text::EMPTY,
        kind: Some(WaypointKind::Vor),
    };
    assert_eq!(bench.unit.search(), Some(Search::Sought(ranges)));
}

// Sec. 5.1.
#[test]
fn a_waypoint_that_was_found_is_flown_to() {
    let mut bench = planning(plan(&["KA"], None));
    bench.press(Key::DirectTo).unwrap();
    bench
        .plan(PlanTouch::Direct(DirectTouch::Waypoint))
        .unwrap();
    bench.plan(PlanTouch::Find).unwrap();
    bench.look_in(WaypointSource::Recent);
    let there = place("KB", "There");
    bench.find(&[there], None);
    bench.plan(PlanTouch::Found(0)).unwrap();
    let PlanPageView::Direct(direct) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    assert_eq!(direct.tab(), DirectTab::Waypoint);
    assert_eq!(bench.unit.search(), Some(Search::Chosen(there.waypoint)));
}
