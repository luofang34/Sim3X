//! The units beside the display in flight: they have the buses, the antennas and the talk keys of
//! the aircraft, and the display has what they tell of themselves.

use avionics_base::readings::Volts;
use sim3x_avionics::command::{RadioCommand, TunerId};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::sensed::failures::Failure;
use sim3x_avionics::sensed::units::{ComFault, TransponderFault};
use sim3x_avionics::suite::DisplayPower;
use sim3x_lines::TransponderMode;
use sim3x_second_radio::{Action, Key};
use sim3x_stack::aircraft::n642sp;
use sim3x_stack::{Fitting, Kept};
use sim3x_transponder::{Key as TransponderKey, Order};

use super::*;

const LIVE_V: f64 = 28.0;

/// The aeroplane in flight on a live bus, with both units beside the display.
fn fitted() -> Flown {
    let mut flown = Flown::at(FIELD, 70.0);
    flown.electrics.avionics_bus = Some(Volts(LIVE_V));
    flown.deck.fit_units(&n642sp(), &Kept::default()).unwrap();
    flown.step();
    flown
}

impl Flown {
    fn ask(&mut self, command: RadioCommand) {
        let command = Command::Radio(command);
        self.deck.command(command, &self.world).unwrap();
    }

    /// The hand works the second radio.
    fn work(&mut self, action: Action) {
        let radio = self.deck.stack_mut().second_radio_mut().unwrap();
        radio.act(action).unwrap();
    }

    fn press_transponder(&mut self, key: TransponderKey) {
        let unit = self.deck.stack_mut().transponder_mut().unwrap();
        unit.work(Order::Key(key)).unwrap();
    }
}

fn sensed(flown: &Flown) -> &Sensed {
    &flown.deck.suite.sensed
}

/// The frequency of the broadcast of the weather at the field, kilohertz.
fn broadcast_khz(flown: &Flown) -> u32 {
    let airport = flown.world.airport("KTST").unwrap();
    let mut known = airport.frequencies.iter();
    known.find(|f| f.service.contains("ATIS")).unwrap().khz
}

/// The receiver is in the unit, so it goes where the unit's own knobs take it, though the
/// display hears nothing of that.
#[test]
fn the_receiver_goes_by_the_second_radio_and_not_by_what_the_display_has_heard() {
    let mut flown = fitted();
    let khz = broadcast_khz(&flown);
    flown.ask(RadioCommand::Standby(TunerId::Com(1), khz));
    flown.step();
    let quiet = flown.deck.suite.radios.com[1].active_khz;
    let line = Failure::RadioLine(2);
    flown.deck.failures.fail(line);
    flown.step();
    assert_eq!(sensed(&flown).units.com[1], Some(ComFault::Silent));
    flown.work(Action::Down(Key::Transfer));
    flown.step();
    flown.work(Action::Up(Key::Transfer));
    flown.fly(0.5);
    assert_eq!(flown.deck.suite.radios.com[1].active_khz, quiet);
    let view = flown.deck.stack().second_radio().unwrap().view().unwrap();
    assert_eq!(view.com.active.value.khz(), khz);
    assert_eq!(view.com.traffic.map(|sign| sign.value), Some("RX"));
    flown.deck.failures.repair_all();
    flown.step();
    assert_eq!(flown.deck.suite.radios.com[1].active_khz, khz);
    assert!(sensed(&flown).com_receiving[1]);
}

/// The talk key leads to the radio the microphone is on, and the unit does the sending.
#[test]
fn the_second_radio_sends_with_the_talk_keys_that_lead_to_it() {
    let mut flown = fitted();
    let sends = |flown: &Flown| {
        let radio = flown.deck.stack().second_radio().unwrap();
        let state = radio.state().unwrap();
        (state.com.sending, sensed(flown).com_transmitting)
    };
    flown.cockpit.push_to_talk = [true, false];
    flown.fly(0.2);
    assert_eq!(sends(&flown), (false, [true, false]));
    flown.ask(RadioCommand::Microphone(1));
    flown.fly(0.2);
    assert_eq!(sends(&flown), (true, [false, true]));
}

/// The radars hear the transponder, whatever the display has heard of it.
#[test]
fn radar_is_answered_by_the_mode_of_the_transponder_itself() {
    let mut flown = fitted();
    let answered = |flown: &mut Flown| {
        let mut answered = false;
        flown.watch(48.0, |flown| answered |= sensed(flown).units.replying);
        answered
    };
    assert!(answered(&mut flown));
    flown.press_transponder(TransponderKey::Mode(TransponderMode::Standby));
    assert!(!answered(&mut flown));
}

#[test]
fn a_unit_whose_own_power_has_failed_is_dark_and_not_heard() {
    let mut flown = fitted();
    let on = |flown: &Flown| {
        let stack = flown.deck.stack();
        let radio = stack.second_radio().unwrap().view().is_some();
        (radio, stack.transponder().unwrap().screen().is_some())
    };
    assert_eq!(on(&flown), (true, true));
    flown.deck.failures.fail(Failure::Com(2, ComFault::Silent));
    flown.fly(1.0);
    assert_eq!(on(&flown), (false, true));
    assert_eq!(sensed(&flown).units.com[1], Some(ComFault::Silent));
    assert_eq!(sensed(&flown).units.transponder, None);
    flown.deck.failures.repair_all();
    flown.deck.failures.fail(Failure::TransponderPower);
    flown.fly(6.0);
    assert_eq!(on(&flown), (true, false));
    assert_eq!(sensed(&flown).units.com[1], None);
    let silent = Some(TransponderFault::Silent);
    assert_eq!(sensed(&flown).units.transponder, silent);
}

/// The bar has no box for the second radio while it still starts.
#[test]
fn the_display_knows_of_the_second_radio_once_that_has_started() {
    let mut flown = fitted();
    flown.electrics.avionics_bus = Some(Volts(0.0));
    flown.fly(1.0);
    flown.electrics.avionics_bus = Some(Volts(LIVE_V));
    let radio = |flown: &Flown| flown.deck.stack().second_radio().unwrap().is_working();
    let mut was_unheard = false;
    flown.watch(8.0, |flown| {
        let units = &sensed(flown).units;
        let id = TunerId::Com(1);
        assert_eq!(units.is_unheard(id), !radio(flown));
        assert!(!units.is_unheard(TunerId::Com(0)));
        was_unheard |= units.is_unheard(id);
    });
    assert!(was_unheard && radio(&flown));
}

/// Everything goes dark with the bus, and each comes back with what it keeps.
#[test]
fn a_dead_bus_takes_the_units_with_the_display_and_gives_both_back_as_they_were() {
    let mut flown = fitted();
    for digit in [4, 2, 7, 1] {
        flown.press_transponder(TransponderKey::Digit(digit));
    }
    flown.work(Action::Outer(2));
    flown.fly(0.5);
    let [_, com] = flown.deck.suite.radios.com.clone();
    flown.electrics.avionics_bus = Some(Volts(0.0));
    flown.fly(2.0);
    let stack = flown.deck.stack();
    assert_eq!(flown.deck.suite.status.display, DisplayPower::Off);
    assert_eq!(stack.second_radio().unwrap().view(), None);
    assert_eq!(stack.transponder().unwrap().screen(), None);
    flown.electrics.avionics_bus = Some(Volts(LIVE_V));
    flown.step();
    let radio = flown.deck.stack().second_radio().unwrap();
    assert!(radio.start_picture().is_some(), "it starts by itself");
    flown.fly(6.0);
    let radios = &flown.deck.suite.radios;
    assert_eq!(radios.transponder.code, 0o4271);
    let khz = |tuner: &sim3x_avionics::suite::radios::Tuner| [tuner.active_khz, tuner.standby_khz];
    assert_eq!(khz(&radios.com[1]), khz(&com));
    let stack = flown.deck.stack();
    assert!(stack.second_radio().unwrap().view().is_some());
    assert!(stack.transponder().unwrap().screen().is_some());
}

/// The aircraft that has none flies on as it always did.
#[test]
fn an_installation_without_units_goes_on_with_what_the_display_has_within_itself() {
    let mut bare = Flown::at(FIELD, 70.0);
    let none = Fitting::default();
    let mut fitted = Flown::at(FIELD, 70.0);
    fitted.deck.fit_units(&none, &Kept::default()).unwrap();
    for flown in [&mut bare, &mut fitted] {
        flown.ask(RadioCommand::Active(TunerId::Com(1), 124_350));
        flown.ask(RadioCommand::Code(0o4271));
        flown.fly(2.0);
    }
    assert_eq!(bare.deck, fitted.deck);
    assert_eq!(bare.deck.stack().second_radio(), None);
}
