//! What is nearest, and which of it the pilot wants.

use super::crew::Crew;
use super::ink::{Ink, Word};
use crate::unit::Key;
use crate::unit::act::waypoint_tab::WEATHER;
use crate::unit::act::{
    Act, Entry, Nearest, NumberFor, Page, PointFor, PointWindow, Popup, RadioWindow, Tabs,
};
use crate::unit::fields::to_magnetic;
use crate::unit::style::{compass, distance};
use sim_glass::pt;
use sim3x_avionics::command::{Command, RadioCommand, TunerId};
use sim3x_avionics::demo::{FIELD, point};
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{Airspace, AirspaceClass, NavDb, PointKind};
use sim3x_avionics::suite::fms::{PlanCommand, UserCommand};

fn airports(crew: &Crew) -> Vec<&str> {
    let airports = crew.unit.cache.airports.iter();
    airports.map(|a| a.point.ident.as_str()).collect()
}

/// Chooses a runway surface on the menu of the page.
fn surface(crew: &mut Crew, name: &str) {
    crew.tap_on(|act| matches!(act, Act::Open(Popup::Choices(c)) if c.title == "Runway Surface"));
    let Some(Popup::Choices(choices)) = crew.top().cloned() else {
        panic!("a list of surfaces");
    };
    let act = choices.options.iter().find(|(option, _)| option == name);
    crew.tap(&act.unwrap().1);
}

#[test]
fn the_pilot_says_which_airports_are_offered() {
    let mut crew = Crew::aboard();
    crew.key(Key::Nearest);
    // Two are private, and the runway of the air park is of grass.
    let private = |crew: &Crew| ["KFOR", "KHAL"].map(|ident| airports(crew).contains(&ident));
    assert_eq!(private(&crew), [false; 2]);
    let all = airports(&crew).len();
    crew.key(Key::Menu);
    crew.tap_on(
        |act| matches!(act, Act::Send(command) if format!("{command:?}").contains("private: true")),
    );
    crew.look();
    assert_eq!(airports(&crew).len(), all + 2);
    assert_eq!(private(&crew), [true; 2]);
    surface(&mut crew, "Hard only");
    crew.look();
    assert!(!airports(&crew).contains(&"KHAL"));
    crew.tap(&Act::Enter(Entry::Number(NumberFor::RunwayLength)));
    crew.enter("6000");
    crew.look();
    assert_eq!(airports(&crew), ["KTST", "KCOL", "KIVY", "KFAR"]);
}

#[test]
fn a_city_or_an_airports_name_stands_beneath_its_identifier() {
    let mut crew = Crew::aboard();
    crew.key(Key::Nearest);
    assert_eq!(
        (crew.lettered("ABLETON MUNI"), crew.lettered("ABL TOWN")),
        (1, 0)
    );
    crew.key(Key::Menu);
    crew.tap_on(|act| matches!(act, Act::Send(command) if format!("{command:?}").contains("city_names: true")));
    crew.key(Key::Back);
    assert_eq!(
        (crew.lettered("ABLETON MUNI"), crew.lettered("ABL TOWN")),
        (0, 1)
    );
}

#[test]
fn a_near_airport_tells_its_bearing_its_distance_and_its_longest_runway() {
    let mut crew = Crew::aboard();
    crew.key(Key::Nearest);
    let suite = &crew.flier.suite;
    let here = suite.sensed.gps.unwrap().at;
    let ink = Ink::of(crew.frame());
    for (ident, at, feet) in [
        ("KABL", FIELD.moved(255.0, 17.0), "4200"),
        ("KDUN", FIELD.moved(200.0, 19.0), "2700"),
    ] {
        let opens =
            |act: &Act| matches!(act, Act::Take(PointFor::Look, point) if point.ident == ident);
        let row = crew.unit.hits.iter().find(|hit| opens(&hit.action));
        let words = ink
            .words_in(row.unwrap().rect)
            .map(|word| word.text.as_str());
        let words: Vec<_> = words.collect();
        let bearing = compass(to_magnetic(suite, here.course_deg(at)));
        let miles = distance(here.distance_nm(at));
        for told in [bearing.as_str(), &miles, feet] {
            assert!(words.contains(&told), "{ident}: no {told} in {words:?}");
        }
    }
}

#[test]
fn nothing_farther_than_two_hundred_miles_is_near() {
    let mut crew = Crew::aboard();
    let far = [("NEAR", 150.0), ("FAR", 260.0)];
    let far = far.map(|(ident, nm)| point(ident, PointKind::Vor, 90.0, nm));
    crew.flier.world.more = far.to_vec();
    crew.unit.state.show(Page::Nearest(Nearest::Vor));
    crew.look();
    assert_eq!(
        (crew.lettered("NEAR POINT"), crew.lettered("FAR POINT")),
        (1, 0)
    );
}

/// A square of ten miles whose near side is `nm` east of the field.
fn square(name: &str, nm: f64, floor_ft: f64) -> Airspace {
    let corner = |course: f64| FIELD.moved(90.0, nm + 5.0).moved(course, 7.07);
    Airspace {
        name: name.to_owned(),
        class: AirspaceClass::D,
        floor_ft,
        ceiling_ft: floor_ft + 5_000.0,
        outline: [45.0, 135.0, 225.0, 315.0].map(corner).to_vec(),
        agency: Some("SQUARE TOWER".to_owned()),
    }
}

#[test]
fn an_airspace_is_listed_by_how_it_stands_to_the_aircraft() {
    let mut crew = Crew::aboard();
    crew.flier.at = FIELD;
    crew.flier.heading_true = 90.0;
    crew.flier.wind = [0.0; 2];
    crew.flier.world.airspaces = vec![
        square("AHEAD", 8.0, 0.0),
        square("ABOVE", 8.0, 9_000.0),
        square("ENTERED", -5.0, 0.0),
    ];
    crew.pass(1.0);
    crew.unit.state.show(Page::Nearest(Nearest::Airspace));
    crew.look();
    // The one far above is not of interest.
    let shown = [
        "ENTERED",
        "Inside",
        "AHEAD",
        "Ahead",
        "ABOVE",
        "SQUARE TOWER",
    ];
    let shown = shown.map(|words| crew.lettered(words));
    assert_eq!(shown, [1, 1, 1, 1, 0, 2]);
    crew.tap_on(|act| {
        matches!(act, Act::Open(Popup::Point(PointWindow::Airspace(space))) if space.name == "AHEAD")
    });
    assert_eq!(crew.lettered("Controlling Agency"), 1);
    crew.tap_on(|act| matches!(act, Act::Open(Popup::Point(PointWindow::Controllers(_)))));
    tune(&mut crew, "SQUARE TOWER Low");
    assert_eq!(crew.flier.suite.radios.com[0].standby_khz, 124_350);
}

/// Presses the frequency of what is called `name`, and gives it to the first radio.
pub(super) fn tune(crew: &mut Crew, name: &str) {
    crew.tap_on(|act| {
        matches!(act, Act::Open(Popup::Radio(RadioWindow::Choose(channel))) if channel.name.starts_with(name))
    });
    crew.tap_on(|act| {
        let Act::SendClose(Command::Radio(RadioCommand::Standby(id, _))) = act else {
            return false;
        };
        *id == TunerId::Com(0)
    });
}

#[test]
fn a_report_near_tells_where_its_field_is_and_where_it_is_heard() {
    let mut crew = Crew::aboard();
    crew.unit.state.show(Page::Nearest(Nearest::Weather));
    crew.pass(1.0);
    // It is the last of the list.
    crew.finger(&[pt(1_000.0, 600.0), pt(1_000.0, 540.0), pt(1_000.0, 200.0)]);
    let suite = &crew.flier.suite;
    let here = suite.sensed.gps.unwrap().at;
    let coleman = crew.flier.world.airport("KCOL").unwrap();
    let bearing = compass(to_magnetic(suite, here.course_deg(coleman.point.at)));
    let miles = distance(here.distance_nm(coleman.point.at));
    let ink = Ink::of(crew.frame());
    assert_eq!(ink.measured(&bearing, "°M"), 1);
    assert_eq!(ink.measured(&miles, "NM"), 1);
    // The row has the whole report of this field and of no other.
    let weather = suite.sensed.weather.as_ref().unwrap();
    let report = weather.metars.iter().find(|metar| metar.ident == "KCOL");
    let opens = |act: &Act| match act {
        Act::All(acts) => acts
            .iter()
            .any(|act| matches!(act, Act::Take(PointFor::Look, field) if field.ident == "KCOL")),
        _ => false,
    };
    let row = crew.unit.hits.iter().find(|hit| opens(&hit.action));
    let words = ink
        .words_in(row.unwrap().rect)
        .map(|word| word.text.as_str());
    let words = words.collect::<Vec<_>>().join(" ");
    assert!(words.contains("KCOL"), "{words}");
    assert!(words.contains(&report.unwrap().text), "{words}");
    let heard = coleman.frequencies.iter().find(|f| f.service == "ATIS");
    let khz = heard.unwrap().khz;
    tune(&mut crew, "KCOL ATIS");
    assert_eq!(crew.flier.suite.radios.com[0].standby_khz, khz);
    crew.tap_on(
        |act| matches!(act, Act::All(acts) if acts.contains(&Act::Tab(Tabs::Waypoint, WEATHER))),
    );
    assert_eq!(crew.unit.state.page, Page::Waypoint);
}

#[test]
fn the_nearest_key_shows_the_airspace_an_alert_is_about() {
    let mut crew = Crew::aboard();
    crew.key(Key::Nearest);
    assert_eq!(crew.unit.state.page, Page::Nearest(Nearest::Airport));
    crew.key(Key::Nearest);
    crew.flier.world.airspaces = vec![square("AHEAD", -20.0, 0.0)];
    crew.pass(8.0);
    assert!(
        crew.flier
            .suite
            .hazards
            .airspace_alert(&crew.flier.suite.alerts)
    );
    crew.key(Key::Nearest);
    assert_eq!(crew.unit.state.page, Page::Nearest(Nearest::Airspace));
    // Once the message has been read, the key is for the airports again.
    crew.key(Key::Nearest);
    crew.unit.state.show(Page::Map);
    crew.open(Popup::Messages);
    crew.flier.suite.alerts.see_messages();
    crew.key(Key::Nearest);
    assert_eq!(crew.unit.state.page, Page::Nearest(Nearest::Airport));
}

#[test]
fn a_heliport_or_a_private_field_is_called_what_it_is() {
    let mut crew = Crew::aboard();
    let shown = |crew: &mut Crew, ident: &str| {
        crew.unit.state.show(Page::Waypoint);
        crew.look();
        crew.tap(&Act::Enter(Entry::Point(PointFor::Look)));
        crew.enter(ident);
        (
            crew.lettered("Public Airport"),
            crew.lettered("Private Airport"),
        )
    };
    assert_eq!(shown(&mut crew, "KABL"), (1, 0));
    assert_eq!(shown(&mut crew, "KHAL"), (0, 1));
}

#[test]
fn an_airspace_beside_the_aircraft_is_near_and_none_is_told_too() {
    let mut crew = Crew::aboard();
    crew.flier.at = FIELD;
    crew.flier.heading_true = 90.0;
    crew.flier.wind = [0.0; 2];
    let mut beside = square("BESIDE", 0.0, 0.0);
    let north = |corner: &mut _| *corner = LatLon::moved(*corner, 0.0, 6.5);
    beside.outline.iter_mut().for_each(north);
    crew.flier.world.airspaces = vec![beside, square("CLOSE", 1.5, 0.0)];
    crew.pass(1.0);
    crew.unit.state.show(Page::Nearest(Nearest::Airspace));
    crew.look();
    let ink = Ink::of(crew.frame());
    let written = |text: &str| ink.words.iter().filter(|word| word.text == text).count();
    let shown = ["BESIDE", "Near", "CLOSE", "Near & Ahead"].map(written);
    assert_eq!(shown, [1; 4]);
    crew.flier.world.airspaces.clear();
    // The aircraft has to come some way before the page looks again.
    crew.pass(30.0);
    assert_eq!(crew.lettered("No Immediate Airspace"), 1);
    assert_eq!(crew.lettered("BESIDE"), 0);
}

#[test]
fn a_station_that_only_listens_names_the_range_it_answers_on() {
    let mut crew = Crew::aboard();
    let answers = "VOR COL 113.40";
    crew.unit.state.show(Page::Nearest(Nearest::FlightService));
    crew.look();
    assert_eq!((crew.lettered("122.200"), crew.lettered(answers)), (1, 1));
    let suite = &crew.flier.suite;
    let here = suite.sensed.gps.unwrap().at;
    let station = FIELD.moved(90.0, 25.0);
    let ink = Ink::of(crew.frame());
    let bearing = compass(to_magnetic(suite, here.course_deg(station)));
    assert_eq!(ink.measured(&bearing, "°M"), 1);
    assert_eq!(ink.measured(&distance(here.distance_nm(station)), "NM"), 1);
    crew.tap_on(|act| matches!(act, Act::Take(PointFor::Look, point) if point.ident == "XFS"));
    let page = ["Flight Service", "GAMMA MILLS XX", "122.200 MHZ", answers];
    assert_eq!(page.map(|text| crew.lettered(text)), [1; 4]);
    // A database without the tables ties no station to a range.
    crew.flier.world.published = false;
    crew.look();
    assert_eq!(
        (crew.lettered("122.200 MHZ"), crew.lettered(answers)),
        (1, 0)
    );
}

#[test]
fn the_waypoints_the_pilot_stored_are_listed_by_their_distance() {
    let mut crew = Crew::aboard();
    let here = crew.flier.at;
    for (name, nm) in [("BARN", 30.0), ("ORCHARD", 5.0), ("ISLE", 250.0)] {
        let mut stored = point(name, PointKind::User, 0.0, 0.0);
        stored.at = here.moved(45.0, nm);
        let store = PlanCommand::User(UserCommand::Store(Box::new(stored)));
        crew.flier.send(Command::Plan(store));
    }
    crew.unit.state.show(Page::Nearest(Nearest::User));
    crew.pass(0.5);
    let ink = Ink::of(crew.frame());
    let row = |name: &str| ink.words.iter().find(|word| word.text == name);
    let [Some(orchard), Some(barn), None] = ["ORCHARD", "BARN", "ISLE"].map(row) else {
        panic!("not the two that are near");
    };
    assert!(orchard.at.y < barn.at.y);
    let at = crew.flier.suite.sensed.gps.unwrap().at;
    for (word, nm) in [(orchard, 5.0), (barn, 30.0)] {
        let away = distance(at.distance_nm(here.moved(45.0, nm)));
        let beside = |other: &&Word| other.text == away && (other.at.y - word.at.y).abs() < 30.0;
        assert_eq!(ink.words.iter().filter(beside).count(), 1, "{away}");
    }
    crew.tap_on(|act| matches!(act, Act::Take(PointFor::Look, point) if point.ident == "ORCHARD"));
    assert_eq!(crew.unit.state.page, Page::Waypoint);
    assert_eq!(crew.lettered("User Waypoint"), 1);
}
