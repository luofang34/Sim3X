//! The information page.

use sim_glass::Theme;

use sim3x_avionics::command::Command;
use sim3x_avionics::demo::point;
use sim3x_avionics::earth::{LatLon, wrap_180};
use sim3x_avionics::navdata::PointKind;
use sim3x_avionics::suite::engine::EngineCommand;
use sim3x_avionics::suite::fms::{PlanCommand, UserCommand};
use sim3x_avionics::suite::receiver::GpsState;
use sim3x_avionics::suite::settings::{DataField, FlightField, FuelField, PlaceField, PlanField};

use super::choosing::{asks, opens_list};
use super::crew::Crew;
use super::ink::Ink;
use super::painted::Mark;
use crate::unit::Key;
use crate::unit::act::{Act, Entry, FieldPlace, Page, PointFor, PointWindow, Popup, Tabs, TextFor};
use crate::unit::fields;

fn on_the_page() -> Crew {
    let mut crew = Crew::aboard();
    crew.unit.state.show(Page::Info);
    crew.look();
    crew
}

/// Opens the page's menu and touches what `wanted` accepts.
fn from_menu(crew: &mut Crew, wanted: impl Fn(&Act) -> bool) {
    crew.key(Key::Menu);
    assert_eq!(crew.top(), Some(&Popup::PageMenu));
    crew.tap_on(wanted);
}

fn new_location(act: &Act) -> bool {
    opens_list(act, "New Location")
}

fn last_at(crew: &Crew) -> Option<LatLon> {
    crew.flier.suite.receiver.last_at
}

#[test]
fn the_page_says_how_far_the_receiver_has_come() {
    let mut crew = on_the_page();
    assert_eq!(crew.lettered("3D Differential"), 1);
    crew.flier.gps = false;
    crew.pass(1.0);
    // On the page and in the message over its foot.
    let lost = "Lost Satellite Reception";
    assert_eq!(crew.words(lost).len(), 2);
    let on_the_page = |mark: &&Mark| mark.colour != Theme::BLACK;
    assert_eq!(crew.words(lost).iter().filter(on_the_page).count(), 1);
    assert_eq!(crew.lettered("__°__.___'"), 2);
    crew.flier.gps = true;
    crew.flier.fault = |sensed| {
        if let Some(fix) = &mut sensed.gps {
            fix.augmented = false;
        }
    };
    crew.pass(1.0);
    assert_eq!(crew.lettered("3D GPS Location"), 1);
}

#[test]
fn a_searching_receiver_is_told_where_it_is() {
    let mut crew = on_the_page();
    // A receiver that has its place needs no help.
    crew.key(Key::Menu);
    assert!(!crew.offers(new_location));
    crew.key(Key::Back);
    crew.flier.fault = |sensed| {
        sensed.gps = None;
        sensed.satellites.clear();
    };
    crew.pass(1.0);
    from_menu(&mut crew, new_location);
    crew.choose("Automatic");
    crew.pass(1.0);
    assert_eq!(last_at(&crew), None);
    assert_eq!(crew.lettered("Autolocate"), 1);

    from_menu(&mut crew, new_location);
    crew.choose("Use Identifier");
    crew.enter("KFAR");
    crew.pass(1.0);
    let far = LatLon::new(39.0, -75.5).moved(0.0, 60.0);
    assert!(last_at(&crew).unwrap().distance_nm(far) < 0.1);
    assert_eq!(crew.unit.state.page, Page::Info);
    assert_eq!(crew.flier.suite.receiver.state, GpsState::Searching);
    assert_eq!(crew.lettered("Searching the Sky"), 1);

    from_menu(&mut crew, new_location);
    crew.choose("Use Map");
    assert_eq!(crew.unit.state.page, Page::Map);
    crew.finger(&[sim_glass::pt(960.0, 260.0)]);
    let pointed = crew.unit.state.map.cursor.unwrap();
    crew.tap_on(|act| matches!(act, Act::Take(PointFor::Location, _)));
    assert_eq!(crew.unit.state.page, Page::Info);
    assert!(last_at(&crew).unwrap().distance_nm(pointed) < 0.1);
}

#[test]
fn the_position_is_told_from_a_landmark_of_the_pilots_choice() {
    let mut crew = on_the_page();
    let kind = |crew: &Crew| crew.unit.cache.landmark.as_ref().map(|point| point.kind);
    assert_eq!(kind(&crew), Some(PointKind::Airport));
    let stored = point("BARN", PointKind::User, 200.0, 12.0);
    let store = PlanCommand::User(UserCommand::Store(Box::new(stored)));
    crew.flier.send(Command::Plan(store));
    for (name, of) in [
        ("Airport", PointKind::Airport),
        ("NDB", PointKind::Ndb),
        ("Intersection", PointKind::Fix),
        ("City", PointKind::City),
        ("Waypoint", PointKind::User),
        ("VOR", PointKind::Vor),
    ] {
        from_menu(&mut crew, |act| opens_list(act, "Nearest Type"));
        crew.choose(name);
        crew.pass(1.0);
        assert_eq!(kind(&crew), Some(of), "{name}");
    }
    assert_eq!(crew.lettered("From ELMWOOD (ELM):"), 1);
}

/// In the figure the aircraft is 2.9 NM west of the airport, and the bearing beside it is the
/// one from there to the aircraft.
#[test]
fn the_position_is_told_as_seen_from_the_landmark() {
    let mut crew = on_the_page();
    from_menu(&mut crew, |act| opens_list(act, "Nearest Type"));
    crew.choose("VOR");
    crew.pass(1.0);
    let landmark = crew.unit.cache.landmark.clone().unwrap();
    crew.flier.fault = |sensed| {
        if let Some(fix) = &mut sensed.gps {
            fix.accuracy_ft = 23.0;
        }
    };
    let variation_deg = crew.flier.suite.flight.variation_deg;
    for (true_deg, direction) in [(225.0, "SW"), (90.0, "E"), (337.0, "NW"), (338.0, "N")] {
        // The landmark is looked for every few seconds, in which the aircraft moves on.
        for seconds in [6.0, 0.05] {
            crew.flier.at = landmark.at.moved(true_deg, 4.5);
            crew.pass(seconds);
        }
        assert_eq!(crew.unit.cache.landmark.as_ref(), Some(&landmark));
        let ink = Ink::of(crew.frame());
        assert_eq!(ink.figures("23", "FT"), 1);
        assert_eq!(ink.figures("4.5", "NM"), 1);
        let bearing = format!("{:03.0}", true_deg - variation_deg);
        assert_eq!(ink.figures(&bearing, "°M"), 1, "{bearing}");
        let title = ink.words.iter().find(|word| word.text.starts_with("From "));
        let row = title.unwrap().at.y + 26.2;
        let beside = ink
            .words
            .iter()
            .filter(|word| (word.at.y - row).abs() < 0.5);
        let told: Vec<&str> = beside.map(|word| word.text.as_str()).collect();
        assert!(told.contains(&direction), "{direction}: {told:?}");
    }
}

#[test]
fn a_large_airport_is_the_landmark_behind_any_number_of_small_ones() {
    let mut crew = on_the_page();
    let large = crew.unit.cache.landmark.clone().unwrap();
    assert!(large.kind == PointKind::Airport && large.towered);
    let here = crew.flier.at;
    let small = (0_u32..30).map(|n| {
        let mut small = point(&format!("X{n:02}"), PointKind::Airport, 0.0, 0.0);
        small.at = here.moved(f64::from(n) * 12.0, 0.5 + f64::from(n) * 0.05);
        small
    });
    crew.flier.world.more.extend(small);
    crew.pass(6.0);
    assert_eq!(crew.unit.cache.landmark, Some(large));
    // Without a large one it is a station, however many small ones there are.
    crew.flier.world.more.retain(|point| !point.towered);
    crew.pass(6.0);
    let landmark = crew.unit.cache.landmark.as_ref();
    assert_eq!(landmark.unwrap().kind, PointKind::Vor);
}

#[test]
fn the_date_is_given_with_the_time_here_and_the_universal_time() {
    let mut crew = on_the_page();
    crew.tap(&Act::Tab(Tabs::Info, 0));
    assert_eq!(crew.lettered("15-JAN-27"), 1);
    assert_eq!([crew.lettered("08:31"), crew.lettered("UTC")], [1, 1]);
    // On the page and in the bar along the bottom.
    assert_eq!(crew.lettered("03:31:"), 2);
    crew.flier.gps = false;
    crew.pass(1.0);
    assert_eq!(crew.lettered("03:31:"), 2);
    crew.flier.fault = |sensed| sensed.utc_s = None;
    crew.pass(1.0);
    assert_eq!(crew.lettered("__-___-__"), 1);
}

#[test]
fn a_waypoint_is_marked_here_after_a_question_and_given_a_name() {
    let mut crew = on_the_page();
    let before = crew.flier.suite.fms.user_points.len();
    from_menu(&mut crew, |act| asks(act, "Store a waypoint"));
    crew.tap(&Act::Close);
    assert_eq!(crew.flier.suite.fms.user_points.len(), before);
    from_menu(&mut crew, |act| asks(act, "Store a waypoint"));
    let here = crew.flier.at;
    crew.confirm();
    let window = |name: &str| Popup::Point(PointWindow::User(name.to_owned()));
    let stored = crew.flier.suite.fms.user_points.last().unwrap();
    assert!(stored.at.distance_nm(here) < 0.05);
    assert_eq!(crew.top(), Some(&window(&stored.ident)));
    let named = |act: &Act| matches!(act, Act::Enter(Entry::Text(TextFor::UserName(_))));
    crew.tap_on(named);
    crew.enter("FARM");
    let stored = crew.flier.suite.fms.user_points.last().unwrap();
    assert_eq!(stored.ident, "FARM");
    assert_eq!(crew.top(), Some(&window("FARM")));
    assert!(crew.lettered("FARM") >= 1);
}

#[test]
fn the_place_itself_is_touched_to_mark_a_waypoint() {
    let mut crew = on_the_page();
    crew.tap_on(|act| asks(act, "Store a waypoint"));
    crew.confirm();
    crew.tap_on(|act| matches!(act, Act::Enter(Entry::Text(TextFor::UserName(_)))));
    crew.enter("FARM");
    let stored = crew.flier.suite.fms.user_points.last().unwrap();
    assert_eq!(stored.ident, "FARM");
    assert!(stored.at.distance_nm(crew.flier.at) < 0.05);
    crew.key(Key::Back);
    assert_eq!((crew.top(), crew.unit.state.page), (None, Page::Info));
}

#[test]
fn the_fields_of_the_sun_and_the_weather_are_chosen_from_the_list() {
    let mut crew = on_the_page();
    crew.tap(&Act::Tab(Tabs::Info, 1));
    let chosen = [
        (DataField::Place(PlaceField::Sunrise), "07:2"),
        (DataField::Place(PlaceField::Sunset), "17:0"),
        (DataField::Place(PlaceField::ReportedTemperature), "14 °C"),
        (DataField::Place(PlaceField::ReportedDewPoint), "8 °C"),
        (DataField::Place(PlaceField::ReportedHumidity), "67 %"),
        (DataField::Flight(FlightField::VerticalSpeed), " FPM"),
    ];
    for (index, (field, text)) in chosen.into_iter().enumerate() {
        crew.tap(&Act::Open(Popup::Field(FieldPlace::Page(index))));
        crew.reach(|act| *act == Act::Field(field));
        crew.tap(&Act::Field(field));
        assert_eq!(crew.top(), None);
        assert_eq!(crew.flier.suite.settings.info_fields.0[index], field);
        assert!(crew.lettered(field.title()) >= 1, "{field:?}");
        let shown = fields::value(&crew.flier.suite, field);
        let named = format!("{} {}", shown.text, shown.unit);
        assert!(named.contains(text), "{field:?} {named}");
        let ink = Ink::of(crew.frame());
        assert!(
            ink.figures(&shown.text, shown.unit) >= 1,
            "{field:?} {named}"
        );
    }
}

/// The climb is that of the satellites. What is left of the fuel, what was used of it and how
/// long it lasts are counted from the flow, without a reserve.
#[test]
fn the_fields_of_the_climb_and_of_the_fuel_are_what_their_names_say() {
    let mut crew = Crew::aboard();
    let engine = |command| Command::Engine(command);
    crew.flier.send(engine(EngineCommand::FuelRemaining(20.0)));
    crew.flier.send(engine(EngineCommand::ResetUsed));
    let shown = |crew: &Crew, field| {
        let shown = fields::value(&crew.flier.suite, field);
        [shown.text, shown.unit.to_owned()]
    };
    // Two gallons a minute.
    crew.flier.fault = |sensed| {
        sensed.engine.fuel_flow_gph = Some(120.0);
        sensed.gps.as_mut().unwrap().vertical_fpm = 420.0;
        sensed.air.as_mut().unwrap().vs_fpm = -300.0;
    };
    crew.pass(150.0);
    for (field, wanted) in [
        (
            DataField::Flight(FlightField::VerticalSpeed),
            ["420", "FPM"],
        ),
        (DataField::Fuel(FuelField::Remaining), ["15.0", "GAL"]),
        (DataField::Fuel(FuelField::Used), ["5.0", "GAL"]),
        (DataField::Fuel(FuelField::Endurance), ["07:30", ""]),
    ] {
        assert_eq!(shown(&crew, field), wanted, "{field:?}");
    }
    crew.flier.fault = |sensed| sensed.engine.fuel_flow_gph = Some(10.0);
    crew.pass(0.1);
    let endurance = shown(&crew, DataField::Fuel(FuelField::Endurance));
    assert_eq!(endurance, ["1+30", ""]);
}

#[test]
fn the_course_to_steer_is_a_field_of_the_page_in_magnetic_degrees() {
    let mut crew = on_the_page();
    // Two miles off the course, which leads back to it.
    crew.flier.at = crew.flier.at.moved(180.0, 2.0);
    crew.pass(1.0);
    crew.tap(&Act::Tab(Tabs::Info, 1));
    crew.tap(&Act::Open(Popup::Field(FieldPlace::Page(0))));
    let field = DataField::Plan(PlanField::CourseToSteer);
    crew.reach(|act| *act == Act::Field(field));
    crew.tap(&Act::Field(field));
    assert_eq!(crew.words(field.title()).len(), 1);
    let value = |field| fields::value(&crew.flier.suite, field);
    let (steer, track) = (
        value(field),
        value(DataField::Plan(PlanField::DesiredTrack)),
    );
    let ink = Ink::of(crew.frame());
    assert_eq!(steer.unit, "°M");
    assert!(ink.figures(&steer.text, steer.unit) >= 1, "{}", steer.text);
    let degrees = |text: &str| text.parse::<f64>().unwrap();
    let turned = wrap_180(degrees(&steer.text) - degrees(&track.text));
    assert!((-90.0..-5.0).contains(&turned), "{turned}");
}

#[test]
fn the_height_above_the_ground_is_not_shown_close_to_it() {
    let mut crew = Crew::aboard();
    let field = DataField::Flight(FlightField::AboveGround);
    let least = crew.flier.suite.aircraft.least_height_ft;
    let mut at = |height: f64| {
        crew.flier.suite.flight.above_ground_ft = Some(height);
        fields::value(&crew.flier.suite, field).text
    };
    assert_eq!(at(least + 20.0), format!("{:.0}", least + 20.0));
    assert!(at(least - 1.0).starts_with('_'));
}

#[test]
fn the_glide_ratio_has_one_decimal_and_there_is_none_in_level_flight() {
    let mut crew = Crew::aboard();
    let field = DataField::Flight(FlightField::GlideRatio);
    let mut at = |vs_fpm: f64| {
        let sensed = &mut crew.flier.suite.sensed;
        sensed.air.as_mut().unwrap().vs_fpm = vs_fpm;
        // A nautical mile a minute and a half.
        sensed.gps.as_mut().unwrap().ground_speed_kt = 90.0;
        let shown = fields::value(&crew.flier.suite, field);
        (shown.text, shown.unit)
    };
    // 6076 feet ahead for 500 feet down.
    let descending = at(-750.0);
    assert_eq!(descending.0, "12.2");
    assert_eq!(descending.1, ":1");
    assert!(at(0.0).0.starts_with('_'));
}
