//! The search of the second radio in flight: the navigator beside it tells it where it is, and
//! the databases of the display what is there.

use avionics_base::readings::Volts;
use sim3x_avionics::navdata::NavDb;
use sim3x_second_radio::{Action, Key, PageView, Shown, Side};
use sim3x_stack::Kept;
use sim3x_stack::aircraft::n642sp;

use super::*;

/// The aeroplane over the field on a live bus, long enough for the navigator to find itself.
fn fitted() -> Flown {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.electrics.avionics_bus = Some(Volts(28.0));
    flown.deck.fit_units(&n642sp(), &Kept::default()).unwrap();
    flown.fly(1.0);
    flown
}

impl Flown {
    /// The hands turn the outer knob and push the double knob of the second radio.
    fn turn_and_push(&mut self, clicks: i32) {
        let radio = self.deck.stack_mut().second_radio_mut().unwrap();
        for action in [
            Action::Outer(clicks),
            Action::Down(Key::DoubleKnob),
            Action::Up(Key::DoubleKnob),
        ] {
            radio.act(action).unwrap();
        }
        self.fly(0.2);
    }

    fn open_search(&mut self) {
        let radio = self.deck.stack_mut().second_radio_mut().unwrap();
        for action in [Action::Down(Key::UpperSoft), Action::Up(Key::UpperSoft)] {
            radio.act(action).unwrap();
        }
        radio.act(Action::Outer(3)).unwrap();
        self.fly(0.2);
    }

    fn found(&self) -> Shown {
        let radio = self.deck.stack().second_radio().unwrap();
        match radio.view().unwrap().side {
            Side::Page(PageView::Search(search)) => search.shown,
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn the_crew_finds_the_broadcast_of_the_field_below_and_tunes_it() {
    let mut flown = fitted();
    flown.open_search();
    let Shown::Station {
        station, distance, ..
    } = flown.found()
    else {
        panic!("{:?}", flown.found());
    };
    assert_eq!(station.as_str(), "KTST");
    assert!(distance.unwrap().value.number < 1.0);
    flown.turn_and_push(0);
    assert!(matches!(flown.found(), Shown::Frequency { name, .. } if name.as_str() == "ATIS"));
    flown.turn_and_push(0);
    let airport = flown.world.airport("KTST").unwrap();
    let mut given = airport.frequencies.iter();
    let khz = given.find(|given| given.is_automatic()).unwrap().khz;
    let [_, com] = &flown.deck.suite.radios.com;
    assert_eq!(com.standby_khz, khz);
}
