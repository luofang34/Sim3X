//! What is tuned on a unit stands on the display, and the other way round.

use sim3x_avionics::sensed::units::ComFault;
use sim3x_avionics::suite::radios::TransponderMode;
use sim3x_transponder::{Key as TransponderKey, Order};

use super::*;

impl Bench {
    /// The transfer key is pressed and let go.
    fn transfer(&mut self) {
        self.work(Action::Down(Key::Transfer));
        self.step();
        self.work(Action::Up(Key::Transfer));
    }

    fn press(&mut self, key: TransponderKey) {
        let unit = self.stack.transponder_mut().unwrap();
        unit.work(Order::Key(key)).unwrap();
    }

    fn dial(&mut self, digits: [u8; 4]) {
        for digit in digits {
            self.press(TransponderKey::Digit(digit));
        }
    }
}

#[test]
fn a_unit_nobody_knows_of_begins_as_the_display_has_it() {
    let bench = Bench::new();
    let display = Suite::new(c172s("N12345")).radios;
    let ([_, com], [_, nav]) = (&display.com, &display.nav);
    let has = [
        com.active_khz,
        com.standby_khz,
        nav.active_khz,
        nav.standby_khz,
    ];
    assert_eq!(bench.tuned(), has);
    let transponder = bench.stack.transponder().unwrap().memory();
    assert_eq!(transponder.code.get(), display.transponder.code);
    assert_eq!(transponder.flight_id.as_str(), "N12345");
}

#[test]
fn what_is_tuned_on_the_second_radio_stands_on_the_display_after_the_same_step() {
    let mut bench = Bench::new();
    let [active, standby, nav, nav_standby] = bench.shown();
    bench.work(Action::Outer(3));
    bench.work(Action::Inner(2));
    bench.step();
    let turned = standby + 3_050;
    assert_eq!(bench.shown(), [active, turned, nav, nav_standby]);
    bench.transfer();
    bench.step();
    assert_eq!(bench.shown(), [turned, active, nav, nav_standby]);
    assert_eq!(bench.listening().com_khz, turned);
    bench.work(Action::Small(-20));
    bench.step();
    let [_, com] = &bench.suite.radios.com;
    assert_eq!(com.volume, 0.5);
}

#[test]
fn what_is_asked_at_the_display_the_second_radio_does_and_the_first_is_left_alone() {
    let mut bench = Bench::new();
    let [first, _] = bench.suite.radios.com.clone();
    for command in [
        RadioCommand::Active(COM2, 124_700),
        RadioCommand::Standby(COM2, 119_100),
        RadioCommand::Active(NAV2, 112_900),
        RadioCommand::Monitor(COM2, true),
    ] {
        assert_eq!(bench.ask(command), Ok(()));
        assert_eq!(bench.shown(), bench.tuned(), "without a step in between");
    }
    assert_eq!(bench.tuned()[..3], [124_700, 119_100, 112_900]);
    assert!(
        bench
            .stack
            .second_radio()
            .unwrap()
            .state()
            .unwrap()
            .com
            .monitoring
    );
    assert_eq!(bench.suite.radios.com[0], first);
    let com1 = RadioCommand::Active(TunerId::Com(0), 125_500);
    assert_eq!(bench.ask(com1), Ok(()));
    assert_eq!(bench.suite.radios.com[0].active_khz, 125_500);
    assert_eq!(bench.tuned()[0], 124_700);
}

#[test]
fn a_channel_the_second_radio_is_not_set_up_for_is_refused_whole() {
    let mut bench = Bench::new();
    let before = bench.shown();
    let narrow = RadioCommand::Active(COM2, 118_005);
    assert_eq!(bench.ask(narrow), Err(Refusal::FrequencyOutOfRange));
    assert_eq!((bench.shown(), bench.tuned()), (before, before));
}

#[test]
fn a_broken_line_leaves_each_with_what_it_has_and_the_receivers_with_the_unit() {
    let mut bench = Bench::new();
    let before = bench.shown();
    bench.failures.fail(Failure::RadioLine(2));
    bench.step();
    bench.work(Action::Outer(1));
    bench.transfer();
    bench.step();
    let turned = before[1] + 1_000;
    assert_eq!(bench.shown(), before);
    assert_eq!(bench.listening().com_khz, turned);
    assert_eq!(
        bench.ask(RadioCommand::Swap(COM2)),
        Err(Refusal::UnitSilent)
    );
    assert_eq!(bench.suite.sensed.units.com[1], Some(ComFault::Silent));
    bench.failures.repair_all();
    bench.step();
    assert_eq!(bench.shown()[..2], [turned, before[0]]);
}

#[test]
fn a_code_dialled_at_the_transponder_stands_on_the_display_and_the_other_way_round() {
    let mut bench = Bench::new();
    bench.dial([4, 2, 7, 1]);
    bench.press(TransponderKey::Ident);
    bench.step();
    let shown = &bench.suite.radios.transponder;
    assert_eq!(shown.code, 0o4271);
    assert!(shown.ident_s > 17.0);
    bench.press(TransponderKey::Mode(sim3x_lines::TransponderMode::On));
    bench.step();
    assert_eq!(bench.suite.radios.transponder.mode, TransponderMode::On);
    for command in [
        RadioCommand::Code(0o0363),
        RadioCommand::Transponder(TransponderMode::Standby),
        RadioCommand::FlightId("TEST12".into()),
    ] {
        assert_eq!(bench.ask(command), Ok(()));
    }
    let kept = bench.stack.transponder().unwrap().memory();
    assert_eq!(kept.code.get(), 0o0363);
    assert_eq!(kept.mode, sim3x_lines::TransponderMode::Standby);
    assert_eq!(kept.flight_id.as_str(), "TEST12");
    assert_eq!(bench.suite.radios.transponder.flight_id, "TEST12");
}

#[test]
fn the_sign_of_a_reply_goes_out_when_the_transponder_says_so() {
    let mut bench = Bench::new();
    bench.readings.units.replying = true;
    bench.step();
    assert!(bench.suite.radios.transponder.replied());
    bench.readings.units.replying = false;
    bench.wait(0.3);
    assert!(bench.suite.radios.transponder.replied());
    bench.wait(0.4);
    assert!(!bench.suite.radios.transponder.replied());
}

#[test]
fn it_is_the_second_radio_that_sends_and_finds_its_keys_stuck() {
    let mut bench = Bench::new();
    bench.readings.com_receiving = [false, true];
    bench.step();
    assert!(bench.suite.sensed.com_receiving[1]);
    bench.told.talk[1] = [true, false];
    bench.step();
    assert!(bench.suite.sensed.com_transmitting[1]);
    assert!(
        !bench.suite.sensed.com_receiving[1],
        "it hears nothing meanwhile"
    );
    bench.wait(31.0);
    assert!(!bench.suite.sensed.com_transmitting[1]);
    assert_eq!(
        bench.suite.sensed.units.com[1],
        Some(ComFault::PilotKeyStuck)
    );
}

#[test]
fn a_dead_transmitter_sends_nothing() {
    let mut bench = Bench::new();
    let dead = Failure::Com(2, ComFault::Transmitter);
    bench.failures.fail(dead);
    bench.told.talk[1] = [true, false];
    bench.step();
    assert!(!bench.suite.sensed.com_transmitting[1]);
    assert_eq!(bench.suite.sensed.units.com[1], Some(ComFault::Transmitter));
}

#[test]
fn a_copy_goes_on_as_the_original_does() {
    let mut bench = Bench::new();
    bench.work(Action::Down(Key::Transfer));
    bench.dial([1, 2, 0, 0]);
    bench.press(TransponderKey::Digit(3));
    bench.wait(0.5);
    let mut copy = bench.clone();
    for bench in [&mut bench, &mut copy] {
        bench.wait(0.7);
        bench.press(TransponderKey::Digit(5));
        bench.work(Action::Up(Key::Transfer));
        bench.wait(1.0);
    }
    assert_eq!(bench.stack, copy.stack);
    assert_eq!(bench.suite, copy.suite);
}
