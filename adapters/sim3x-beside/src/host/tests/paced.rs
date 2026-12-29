//! Frames that come faster or slower than the avionics step.

use sim3x_avionics::suite::timers::TimerCommand;

use super::*;

const STEP_S: f64 = 0.02;

impl Bench {
    /// One record, `dt_s` after the last.
    fn frame(&mut self, dt_s: f64) {
        self.clock_s += dt_s;
        self.hear(self.record(false));
    }

    fn counted_s(&self) -> f64 {
        self.host.suite().timers.user.elapsed_s
    }
}

/// A timer shows by how much the avionics go on at a time.
#[test]
fn the_avionics_step_alike_at_every_frame_rate() {
    for rate in [24, 60, 144] {
        let dt_s = 1.0 / f64::from(rate);
        let mut bench = Bench::new();
        bench.frame(dt_s);
        bench.command(Command::Timer(TimerCommand::Start));
        for _ in 0..rate * 2 {
            let before = bench.counted_s();
            bench.frame(dt_s);
            let steps = (bench.counted_s() - before) / STEP_S;
            assert!((steps - steps.round()).abs() < 1e-6, "{rate}: {steps}");
        }
        let counted_s = bench.counted_s();
        assert!(
            (counted_s - 2.0).abs() < 1.5 * STEP_S,
            "{rate}: {counted_s}"
        );
    }
}

/// At 144 frames a second most of them bring no step.
#[test]
fn a_tap_in_a_frame_without_a_step_is_not_lost() {
    for after in 0..6 {
        let mut bench = Bench::engaged();
        for _ in 0..after {
            bench.frame(1.0 / 144.0);
        }
        for trim in [1, 0] {
            bench.host.deck.work(CrewAction::Hold(Yoke {
                disconnect: false,
                trim,
            }));
        }
        for _ in 0..3 {
            bench.frame(1.0 / 144.0);
        }
        assert!(
            !bench.host.suite().afcs.is_engaged(),
            "after {after} frames"
        );
    }
}

/// How far the bug is turned by so many clicks of its knob in one record, and by the records
/// after it.
fn turned_deg(rate: u32, clicks: u32) -> [f64; 2] {
    let dt_s = 1.0 / f64::from(rate);
    let mut bench = Bench::new();
    bench.fly(1.0);
    bench.command(Command::Select(Select::Heading(100.0)));
    for _ in 0..clicks {
        bench.command(Command::Select(Select::TurnHeading(1)));
    }
    let mut turned = || {
        bench.frame(dt_s);
        bench.host.suite().selections.heading_deg - 100.0
    };
    let first = turned();
    (0..rate).for_each(|_| _ = turned());
    [first, turned()]
}

/// A record brings two or three steps at 24 frames a second, and often none at 144.
#[test]
fn a_key_counts_once_however_many_steps_its_record_brings() {
    for rate in [24, 144] {
        for (clicks, wanted) in [(1, 1.0), (2, 2.0)] {
            let turned = turned_deg(rate, clicks);
            for deg in turned {
                assert!((deg - wanted).abs() < 1e-9, "{rate}, {clicks}: {turned:?}");
            }
        }
    }
}

/// The first press takes the autopilot off, and only a second one silences its alert.
#[test]
fn one_disconnect_is_one_press_and_two_in_one_record_are_two() {
    for rate in [24, 144] {
        for (presses, alerts) in [(1, true), (2, false)] {
            for after in 0..6 {
                let dt_s = 1.0 / f64::from(rate);
                let mut bench = Bench::engaged();
                (0..after).for_each(|_| bench.frame(dt_s));
                for _ in 0..presses {
                    bench.command(Command::Afcs(AfcsKey::Disconnect));
                }
                for _ in 0..6 {
                    bench.frame(dt_s);
                    let afcs = &bench.host.suite().afcs;
                    let told = format!("{rate}, {presses} after {after}");
                    assert!(!afcs.is_engaged(), "{told}");
                    let alert = afcs.disconnected();
                    assert_eq!(alert.is_some(), alerts, "{told}: {alert:?}");
                }
            }
        }
    }
}

/// The button in the aircraft, held for one record that may bring no step.
#[test]
fn a_press_in_the_aircraft_for_one_record_is_one_press() {
    for rate in [24, 144] {
        let dt_s = 1.0 / f64::from(rate);
        for after in 0..6 {
            let mut bench = Bench::engaged();
            (0..after).for_each(|_| bench.frame(dt_s));
            bench.clock_s += dt_s;
            bench.hear(bench.record(true));
            for _ in 0..6 {
                bench.frame(dt_s);
            }
            let afcs = &bench.host.suite().afcs;
            assert!(!afcs.is_engaged(), "{rate}, after {after}");
            let alert = afcs.disconnected();
            assert!(
                alert.is_some_and(|how| !how.by_itself),
                "{rate}, after {after}: {alert:?}"
            );
        }
    }
}

/// The transponder tells of an answer in one record only.
#[test]
fn an_answer_in_a_frame_without_a_step_is_shown() {
    for after in 0..6 {
        let mut bench = Bench::new();
        bench.fly(1.0);
        (0..after).for_each(|_| bench.frame(1.0 / 144.0));
        assert!(!bench.host.suite().radios.transponder.replied());
        bench.sensed.units.replying = true;
        bench.frame(1.0 / 144.0);
        bench.sensed.units.replying = false;
        for _ in 0..3 {
            bench.frame(1.0 / 144.0);
        }
        let transponder = &bench.host.suite().radios.transponder;
        assert!(transponder.replied(), "after {after} frames");
    }
}

/// The avionics went on alone for longer than the simulator says it flew meanwhile. The record
/// only has them look again: it is no later for them than at their last step.
#[test]
fn no_time_goes_by_in_a_record_of_time_they_have_lived_through() {
    for after in 0..6 {
        let mut bench = Bench::new();
        bench.fly(1.0);
        for _ in 0..200 {
            bench.hear(Heard::Nothing);
        }
        // The last step is some time before the record then.
        bench.now += Duration::from_millis(3 * after);
        bench.hear(Heard::Nothing);
        assert!(bench.host.suite().sensed.attitude.is_none(), "{after}");
        let before = bench.host.suite().sensed.uptime_s;
        bench.frame(0.5);
        assert!(bench.host.suite().sensed.attitude.is_some(), "{after}");
        let now = bench.host.suite().sensed.uptime_s;
        assert!((now - before).abs() < 1e-9, "{after}: {now}, not {before}");
    }
}
