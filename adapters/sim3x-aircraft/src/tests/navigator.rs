//! The navigator beside the display in flight: its receivers have the antennas of the aircraft,
//! and the databases tell it of the stations around it.

use avionics_base::readings::Volts;
use sim3x_avionics::command::{RadioCommand, TunerId};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::failures::{DisplayFailure, Failure, NavigatorFailure};
use sim3x_avionics::sensed::units::ComFault;
use sim3x_avionics::suite::fms::{NavigatorCommand, PlanCommand, PlanEdit, PlanSource};
use sim3x_lines::{ComChannel, Latitude, Longitude, Seconds};
use sim3x_navigator::{
    Action, AirportKey, ColumnTouch, FindKey, HomeKey, InfoKey, InfoTouch, InfoView, Key, Message,
    MessageLine, Navigator, PageView, PlanColumn, PlanKey, PlanLine, PlanPageView, PlanTouch,
    PlanValue, PointLine, PredictionResult, PredictionTouch, ProcedureKind, ProcedureTouch,
    ProceduresView, RadioSign, Screen, SelectionKey, Setup, SkyAsked, Touch, UtilitiesView,
    UtilityKey, UtilityTouch, View, WaypointKind, WhenTouch,
};
use sim3x_stack::aircraft::n642sp;
use sim3x_stack::{Fitting, Kept};

use super::*;
use crate::satellites;

mod sky;

/// The aeroplane in flight on a live bus, with a navigator among the units beside the display.
fn fitted() -> Flown {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.electrics.avionics_bus = Some(Volts(28.0));
    let fitting = Fitting {
        navigator: Some(Setup::default()),
        ..n642sp()
    };
    flown.deck.fit_units(&fitting, &Kept::default()).unwrap();
    flown.fly(1.0);
    flown
}

impl Flown {
    fn navigator(&self) -> &Navigator {
        self.deck.stack().navigator().unwrap()
    }

    /// What its radio for speech is on.
    fn tuned_khz(&self) -> Option<u32> {
        self.navigator().com_tuned().map(ComChannel::khz)
    }

    fn picture(&self) -> View {
        match self.navigator().screen() {
            Some(Screen::Page(view)) => view,
            other => panic!("{other:?}"),
        }
    }

    fn steer(&mut self, action: Action) {
        let unit = self.deck.stack_mut().navigator_mut().unwrap();
        unit.act(action).unwrap();
    }

    /// Tunes the first radio of the display to the broadcast of the field.
    fn tune_broadcast(&mut self) -> u32 {
        let airport = self.world.airport("KTST").unwrap();
        let mut known = airport.frequencies.iter();
        let khz = known.find(|f| f.service.contains("ATIS")).unwrap().khz;
        let command = RadioCommand::Active(TunerId::Com(0), khz);
        self.deck
            .command(Command::Radio(command), &self.world)
            .unwrap();
        self.fly(0.5);
        khz
    }

    fn touch(&mut self, touch: Touch) {
        self.steer(Action::Touch(touch));
        self.fly(0.1);
    }

    /// The points of the plan that are in view on the page of the navigator.
    fn planned(&self) -> Vec<PointLine> {
        let PageView::Planning(PlanPageView::List(list)) = self.picture().page else {
            panic!("the plan is open");
        };
        let lines = list.lines.into_iter().flatten();
        lines
            .filter_map(|line| match line {
                PlanLine::Point(line) => Some(line),
                PlanLine::Head(_) | PlanLine::Add => None,
            })
            .collect()
    }
}

#[test]
fn the_navigator_receives_where_the_display_has_tuned_it_and_names_the_station() {
    let mut flown = fitted();
    let khz = flown.tune_broadcast();
    assert_eq!(flown.tuned_khz(), Some(khz));
    let radio = flown.picture().radio;
    assert_eq!(radio.sign, Some(RadioSign::Receiving));
    let station = radio.stations.active.unwrap();
    let named = (station.station.as_str(), station.kind.as_str());
    assert_eq!(named, ("KTST", "ATIS"));
    assert!(flown.deck.suite.sensed.com_receiving[0]);
}

#[test]
fn the_nearest_airports_stand_on_the_page_that_asks_for_them() {
    let mut flown = fitted();
    for key in [
        Touch::StandbyWindow,
        Touch::Find,
        Touch::FindBy(FindKey::Nearest),
    ] {
        flown.steer(Action::Touch(key));
    }
    flown.fly(0.2);
    let PageView::NearestFrequencies(page) = flown.picture().page else {
        panic!("the list is open");
    };
    let first = page.lines[0].unwrap().entry;
    assert_eq!(first.station.as_str(), "KTST");
    assert!(first.distance.get() < 1.0, "it flies over the field");
}

/// What the display finds of a dark unit are its silent radios.
#[test]
fn a_navigator_without_power_is_dark_and_not_heard() {
    let mut flown = fitted();
    let khz = flown.tune_broadcast();
    flown
        .deck
        .failures
        .fail(Failure::Navigator(NavigatorFailure::Lost));
    flown.fly(6.0);
    assert_eq!(flown.navigator().screen(), None);
    let sensed = &flown.deck.suite.sensed;
    assert_eq!(sensed.units.com[0], Some(ComFault::Silent));
    assert_eq!(sensed.units.com[1], None, "the second radio goes on");
    assert!(!sensed.com_receiving[0]);
    flown.deck.failures.repair_all();
    flown.fly(1.0);
    assert!(matches!(flown.navigator().screen(), Some(Screen::Start(_))));
    assert_eq!(flown.tuned_khz(), Some(khz), "it has kept it");
}

/// The flight goes back as a whole, so what the crew has done since is undone in the unit too.
#[test]
fn a_flight_that_is_taken_back_takes_the_navigator_back() {
    let mut flown = fitted();
    let before = flown.deck.clone();
    flown.steer(Action::Down(Key::Home));
    flown.steer(Action::Up(Key::Home));
    flown.steer(Action::Touch(Touch::Messages));
    flown.fly(1.0);
    assert_ne!(flown.deck, before);
    flown.deck = before.clone();
    assert_eq!(flown.deck, before);
    assert!(matches!(flown.picture().page, PageView::Home(_)));
}

/// Both screens have the one plan of the navigator, whichever of them the crew works.
#[test]
fn a_plan_that_is_made_at_the_navigator_goes_on_at_the_display() {
    let mut flown = fitted();
    flown.touch(Touch::Home(HomeKey::FlightPlan));
    for ident in ["KTST", "ALPHA"] {
        flown.touch(Touch::Plan(PlanTouch::Add));
        for sign in ident.chars() {
            flown.touch(Touch::Sign(sign));
        }
        flown.touch(Touch::Enter);
    }
    let on_display = |flown: &Flown| {
        let legs = flown.deck.suite.fms.navigator.flown.plan.legs.iter();
        let idents = legs.map(|leg| leg.point().unwrap().ident.to_string());
        idents.collect::<Vec<_>>()
    };
    let on_unit = |flown: &Flown| {
        let lines = flown.planned().into_iter();
        let idents = lines.map(|line| line.ident.as_str().to_owned());
        idents.collect::<Vec<_>>()
    };
    assert_eq!(on_display(&flown), ["KTST", "ALPHA"]);
    assert_eq!(on_unit(&flown), ["KTST", "ALPHA"]);
    let bravo = flown.world.named("BRAVO", FIELD).remove(0);
    let insert = PlanCommand::Edit(PlanEdit::Insert(1, bravo.into()));
    let command = Command::Navigator(NavigatorCommand::Plan(insert));
    flown.deck.command(command, &flown.world).unwrap();
    // The list stood at its end.
    flown.touch(Touch::Drag(-2));
    assert_eq!(on_unit(&flown), ["KTST", "BRAVO", "ALPHA"]);
    // From BRAVO it goes on to the west, which is written from magnetic north.
    let [track, _] = flown.planned()[2].values;
    let PlanValue::Angle(Some(track)) = track else {
        panic!("{track:?}");
    };
    let west_deg = 270.0 - VARIATION_DEG;
    assert!(wrap_180(track.direction.get() - west_deg).abs() < 1.0);
}

/// What the crew of the aeroplane plans at the display goes to the navigator, which says so when
/// it hears that one no more.
#[test]
fn the_navigator_takes_the_plan_of_the_display_as_long_as_it_hears_that() {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.electrics.avionics_bus = Some(Volts(28.0));
    flown.deck.fit_units(&n642sp(), &Kept::default()).unwrap();
    flown.fly(1.0);
    let inserted = ["BRAVO", "ALPHA"].map(|ident| {
        let point = flown.world.named(ident, FIELD).remove(0);
        PlanCommand::Edit(PlanEdit::Insert(usize::MAX, point.into()))
    });
    let source = PlanCommand::Source(PlanSource::Internal);
    for command in [source].into_iter().chain(inserted) {
        let (deck, world) = (&mut flown.deck, &flown.world);
        deck.command(Command::Plan(command), world).unwrap();
    }
    flown.fly(0.5);
    let taken = flown.deck.suite.fms.navigator.flown.plan.legs.len();
    assert_eq!(taken, 2);
    let says_so = |flown: &Flown| {
        let mut unit = *flown.navigator();
        unit.act(Action::Touch(Touch::Messages)).unwrap();
        let Some(Screen::Page(view)) = unit.screen() else {
            panic!("it is on");
        };
        let lost = Some(MessageLine::Unit(Message::PlansLost));
        matches!(view.page, PageView::Messages(list) if list.lines.contains(&lost))
    };
    assert!(!says_so(&flown));
    for failure in [
        Failure::Navigator(NavigatorFailure::PlanLine),
        Failure::Display(DisplayFailure::Power),
    ] {
        flown.deck.failures.fail(failure);
        flown.fly(6.0);
        assert!(says_so(&flown), "{failure:?}");
        flown.deck.failures.repair_all();
        flown.fly(30.0);
        assert!(!says_so(&flown), "{failure:?}");
    }
}

/// What the databases of the installation have of an airport stands on its page.
#[test]
fn the_page_of_a_waypoint_is_filled_from_the_databases() {
    let mut flown = fitted();
    let airport = InfoKey::Kind(WaypointKind::Airport);
    flown.touch(Touch::Home(HomeKey::WaypointInfo));
    flown.touch(Touch::Info(InfoTouch::Menu(airport)));
    flown.touch(Touch::Info(InfoTouch::Waypoint));
    for sign in "KTST".chars() {
        flown.touch(Touch::Sign(sign));
    }
    flown.touch(Touch::Enter);
    flown.touch(Touch::Info(InfoTouch::Airport(AirportKey::Services)));
    let PageView::Info(InfoView::Services(page)) = flown.picture().page else {
        panic!("{:?}", flown.picture().page);
    };
    let known = flown.world.airport("KTST").unwrap().frequencies;
    let shown = page.lines.iter().flatten();
    let shown: Vec<_> = shown.map(|line| line.name.as_str().to_owned()).collect();
    let known: Vec<_> = known.into_iter().take(3).map(|line| line.service).collect();
    assert_eq!(shown, known);
}

/// The procedures of an airport come from the databases of the installation, and what is loaded
/// from the plan of the display.
#[test]
fn an_approach_goes_from_the_databases_into_the_plan_of_the_display() {
    let mut flown = fitted();
    let load = |flown: &mut Flown, touch| flown.touch(Touch::Procedures(touch));
    let field = flown.world.named("KTST", FIELD).remove(0);
    let insert = PlanCommand::Edit(PlanEdit::Insert(0, field.into()));
    let command = Command::Navigator(NavigatorCommand::Plan(insert));
    flown.deck.command(command, &flown.world).unwrap();
    flown.fly(0.2);
    flown.touch(Touch::Home(HomeKey::Procedures));
    load(&mut flown, ProcedureTouch::Kind(ProcedureKind::Approach));
    load(
        &mut flown,
        ProcedureTouch::Selection(SelectionKey::Procedure),
    );
    load(&mut flown, ProcedureTouch::Choose(1));
    load(&mut flown, ProcedureTouch::Selection(SelectionKey::Load));
    flown.touch(Touch::Back);
    flown.touch(Touch::Home(HomeKey::Procedures));
    let PageView::Procedures(ProceduresView::Overview(page)) = flown.picture().page else {
        panic!("{:?}", flown.picture().page);
    };
    let [.., (_, approach)] = page.kinds;
    assert_eq!(approach.unwrap().name.as_str(), "RNAV 09");
}

/// What the rows of the plan do not have is told by the installation, from the plan of the display
/// and from the databases.
#[test]
fn the_times_and_the_safe_heights_of_the_legs_reach_the_page() {
    let mut flown = fitted();
    for (place, ident) in ["KTST", "ALPHA"].into_iter().enumerate() {
        let point = flown.world.named(ident, FIELD).remove(0);
        let insert = PlanCommand::Edit(PlanEdit::Insert(place, point.into()));
        let command = Command::Navigator(NavigatorCommand::Plan(insert));
        flown.deck.command(command, &flown.world).unwrap();
    }
    flown.touch(Touch::Home(HomeKey::FlightPlan));
    flown.touch(Touch::Plan(PlanTouch::Menu));
    flown.touch(Touch::Plan(PlanTouch::Key(PlanKey::DataFields)));
    for (place, column) in [PlanColumn::Enroute, PlanColumn::SafeAltitude]
        .iter()
        .enumerate()
    {
        flown.touch(Touch::Plan(PlanTouch::Column(ColumnTouch::Field(place))));
        let nth = PlanColumn::ALL.iter().position(|one| one == column);
        flown.touch(Touch::Choice(nth.unwrap()));
    }
    flown.touch(Touch::Back);
    flown.touch(Touch::Back);
    let [.., last] = flown.planned()[..] else {
        panic!("the plan has points");
    };
    let [PlanValue::Duration(enroute), PlanValue::Height(safe)] = last.values else {
        panic!("{last:?}");
    };
    assert!(enroute.is_some() && safe.is_some(), "{last:?}");
}

/// The sky that the navigator judges is that of the place and the time for which it asks. Around
/// the present time the satellites check each other over the field, and at a quarter past six they
/// do not.
#[test]
fn the_satellites_of_a_later_time_are_told_to_the_navigator() {
    let mut flown = fitted();
    let work = |flown: &mut Flown, touch| flown.touch(Touch::Utility(touch));
    flown.touch(Touch::Home(HomeKey::Utilities));
    work(&mut flown, UtilityTouch::Key(UtilityKey::Prediction));
    work(
        &mut flown,
        UtilityTouch::Prediction(PredictionTouch::Waypoint),
    );
    for sign in "KTST".chars() {
        flown.touch(Touch::Sign(sign));
    }
    flown.touch(Touch::Enter);
    let compute = |flown: &mut Flown| {
        work(flown, UtilityTouch::Prediction(PredictionTouch::Compute));
        flown.fly(1.0);
        match flown.picture().page {
            PageView::Utilities(UtilitiesView::Prediction(page)) => page.result,
            page => panic!("{page:?}"),
        }
    };
    assert_eq!(compute(&mut flown), PredictionResult::Available);
    work(&mut flown, UtilityTouch::When(WhenTouch::Time));
    for digit in [1, 8, 1, 5] {
        flown.touch(Touch::Digit(digit));
    }
    flown.touch(Touch::Enter);
    assert_eq!(compute(&mut flown), PredictionResult::Unavailable);
}

#[test]
fn the_sky_of_another_place_is_that_place_s_own() {
    let asked = SkyAsked {
        latitude: Latitude::new(-33.0).unwrap(),
        longitude: Longitude::new(151.0).unwrap(),
        utc: Seconds::new(START_UNIX_S + 3_600.0).unwrap(),
    };
    let there = Geodetic::from_degrees(-33.0, 151.0, 0.0);
    let expected = satellites::in_view(there, START_UNIX_S + 3_600.0, true);
    assert_eq!(satellites::predicted(asked), expected);
}
