//! Buttons of the yoke that are pressed: at a panel between two records, and in the aircraft.

use sim3x_avionics::suite::afcs::Disconnected;

use super::*;

const NOSE_UP: Yoke = Yoke {
    disconnect: false,
    trim: 1,
};
const FREE: Yoke = Yoke {
    disconnect: false,
    trim: 0,
};

impl Bench {
    fn tap(&mut self, yoke: Yoke) {
        for held in [yoke, FREE] {
            self.host.deck.work(CrewAction::Hold(held));
        }
    }

    /// Has the disconnect in the aircraft held or free for so many records.
    fn button(&mut self, held: bool, records: u32) {
        for _ in 0..records {
            self.clock_s += FRAME.as_secs_f64();
            self.hear(self.record(held));
        }
    }

    fn alert(&self) -> Option<Disconnected> {
        self.host.suite().afcs.disconnected()
    }

    fn servos(&self) -> [bool; 2] {
        let servos = self.host.suite().sensed.servos;
        [servos.trim_switch, servos.disconnect_held]
    }
}

/// The simulator took longer over a frame than the pilot over the switch.
#[test]
fn a_tap_between_two_records_counts_for_one() {
    let mut bench = Bench::engaged();
    bench.tap(NOSE_UP);
    // The frame is only late.
    bench.hear(Heard::Nothing);
    bench.fly(FRAME.as_secs_f64());
    assert_eq!(bench.servos(), [true, false]);
    assert!(!bench.host.suite().afcs.is_engaged(), "the tap was lost");
    bench.fly(FRAME.as_secs_f64());
    assert_eq!(bench.servos(), [false; 2], "it is free again");
}

#[test]
fn a_tap_on_the_disconnect_reaches_the_servos_too() {
    let mut bench = Bench::engaged();
    bench.tap(Yoke {
        disconnect: true,
        ..FREE
    });
    bench.fly(FRAME.as_secs_f64());
    assert_eq!(bench.servos(), [false, true]);
    assert!(!bench.host.suite().afcs.is_engaged());
}

#[test]
fn a_switch_that_stays_held_counts_until_it_is_let_go() {
    let mut bench = Bench::new();
    bench.host.deck.work(CrewAction::Hold(NOSE_UP));
    for _ in 0..3 {
        bench.fly(FRAME.as_secs_f64());
        assert_eq!(bench.servos(), [true, false]);
    }
    bench.host.deck.work(CrewAction::Hold(FREE));
    bench.fly(FRAME.as_secs_f64());
    assert_eq!(bench.servos(), [false; 2]);
}

/// What was done while the simulator was gone is not done to it when it is back.
#[test]
fn a_tap_during_a_silence_is_forgotten() {
    let mut bench = Bench::new();
    bench.fly(1.0);
    for _ in 0..50 {
        bench.hear(Heard::Nothing);
    }
    bench.tap(NOSE_UP);
    bench.hear(Heard::Nothing);
    bench.fly(FRAME.as_secs_f64());
    assert_eq!(bench.servos(), [false; 2]);
}

#[test]
fn the_disconnect_in_the_aircraft_silences_the_alert_with_its_next_press() {
    let mut bench = Bench::engaged();
    bench.button(true, 20);
    assert!(!bench.host.suite().afcs.is_engaged());
    let alert = bench.alert();
    assert!(
        alert.is_some_and(|how| !how.by_itself),
        "one press, however long: {alert:?}"
    );
    bench.button(false, 5);
    assert!(bench.alert().is_some(), "letting go is no press");
    bench.button(true, 1);
    assert_eq!(bench.alert(), None);
}

/// That one alerts until somebody answers it.
#[test]
fn the_disconnect_in_the_aircraft_silences_an_autopilot_that_went_off_by_itself() {
    let mut bench = Bench::engaged();
    let attitude = bench.sensed.attitude.take();
    bench.button(false, 5);
    bench.sensed.attitude = attitude;
    bench.button(false, 200);
    assert!(bench.alert().unwrap().by_itself);
    bench.button(true, 1);
    assert_eq!(bench.alert(), None);
    assert!(!bench.host.suite().afcs.is_engaged());
}
