//! The navigator beside the display in flight: its receivers have the antennas of the aircraft,
//! and the databases tell it of the stations around it.

use avionics_base::readings::Volts;
use sim3x_avionics::command::{RadioCommand, TunerId};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::failures::{Failure, NavigatorFailure};
use sim3x_avionics::sensed::units::ComFault;
use sim3x_lines::ComChannel;
use sim3x_navigator::{
    Action, FindKey, Key, Navigator, PageView, RadioSign, Screen, Setup, Touch, View,
};
use sim3x_stack::aircraft::n642sp;
use sim3x_stack::{Fitting, Kept};

use super::*;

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
    let PageView::Nearest(page) = flown.picture().page else {
        panic!("the list is open");
    };
    let first = page.lines[0].unwrap().0;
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
