extern crate std;

use std::format;
use std::string::String;

use super::*;

/// A unit whose timer has the knob.
fn timing() -> Bench {
    let mut bench = Bench::with(Function::Timer);
    bench.press(Key::DoubleKnob).unwrap();
    bench
}

/// The same with the countdown chosen.
fn counting_down() -> Bench {
    let mut bench = timing();
    bench.act(Action::Outer(1)).unwrap();
    assert_eq!(timer(&bench).count.value, "CNT DN");
    bench
}

fn timer(bench: &Bench) -> TimerView {
    match bench.nav_view().lower {
        Lower::Timer(timer) => timer,
        other => panic!("{other:?}"),
    }
}

/// The time as it is read.
fn time(bench: &Bench) -> String {
    let reading = timer(bench).reading.value;
    let sign = if reading.is_over { "-" } else { "" };
    let Reading {
        hours,
        minutes,
        seconds,
        ..
    } = reading;
    format!("{sign}{hours:02}:{minutes:02}:{seconds:02}")
}

fn start(bench: &mut Bench) {
    assert_eq!(bench.names(), ["Reset", "Start"]);
    bench.press(Key::LowerSoft).unwrap();
    assert_eq!(bench.names(), ["Reset", "Stop"]);
}

// 190-02766-02, "View Timers" and "Set Count Up Timer"
#[test]
fn the_timer_counts_up_from_zero_until_it_is_stopped_and_goes_on_from_there() {
    let mut bench = timing();
    assert_eq!(timer(&bench).count.value, "CNT UP");
    assert_eq!(time(&bench), "00:00:00");
    bench.wait(5.0);
    assert_eq!(time(&bench), "00:00:00", "it was not started");
    start(&mut bench);
    bench.wait(0.75);
    assert_eq!(time(&bench), "00:00:00");
    bench.wait(0.25);
    assert_eq!(time(&bench), "00:00:01");
    bench.wait(3_721.5);
    assert_eq!(time(&bench), "01:02:02");
    bench.press(Key::LowerSoft).unwrap();
    bench.wait(9.0);
    assert_eq!(time(&bench), "01:02:02");
    start(&mut bench);
    bench.wait(0.5);
    assert_eq!(time(&bench), "01:02:03", "no half of a second is lost");
}

// 190-02766-02, "Customize Display Layout"
#[test]
fn reset_stops_and_clears() {
    let mut bench = timing();
    start(&mut bench);
    bench.wait(7.0);
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(
        (time(&bench).as_str(), bench.names()[1]),
        ("00:00:00", "Start")
    );
    bench.wait(7.0);
    assert_eq!(time(&bench), "00:00:00");
    let mut bench = counting_down();
    start(&mut bench);
    bench.wait(7.0);
    assert_eq!(time(&bench), "00:00:53");
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(time(&bench), "00:01:00");
    assert_eq!(timer(&bench).count.value, "CNT DN");
}

// 190-02766-02, "View Timers"
#[test]
fn it_is_grey_until_it_is_used_cyan_with_the_knob_and_white_without() {
    let look = |bench: &Bench| {
        let timer = timer(bench);
        (timer.reading.ink, timer.count.ink, timer.look)
    };
    let mut bench = Bench::with(Function::Timer);
    assert_eq!(look(&bench), (Ink::Grey, Ink::Grey, Look::Plain));
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(look(&bench), (Ink::Cyan, Ink::Cyan, Look::Framed));
    start(&mut bench);
    // The knob cannot change which way it counts now.
    assert_eq!(look(&bench), (Ink::Cyan, Ink::Grey, Look::Framed));
    bench.press(Key::DoubleKnob).unwrap();
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(look(&bench), (Ink::White, Ink::Grey, Look::Plain));
    bench.wait(31.0);
    assert_eq!(time(&bench), "00:00:31");
}

/// The time goes on while the crew does something else, and the knob stays with the timer.
#[test]
fn it_goes_on_while_another_thing_stands_in_its_place() {
    let mut bench = timing();
    start(&mut bench);
    bench.wait(40.0);
    assert_eq!(timer(&bench).look, Look::Framed);
    bench.press(Key::DoubleKnob).unwrap();
    assert!(matches!(bench.nav_view().lower, Lower::Standby { .. }));
    bench.press(Key::Menu).unwrap();
    bench.wait(5.0);
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(time(&bench), "00:00:45");
}

/// Sets the countdown to one minute and `seconds`.
fn set_seconds(bench: &mut Bench, seconds: i32) {
    for action in [Action::Inner(1), Action::Outer(1), Action::Inner(seconds)] {
        bench.act(action).unwrap();
    }
    bench.press(Key::DoubleKnob).unwrap();
}

// 190-02766-02, "Set Countdown Timer" and "Set Countdown Time via Control Knob"
#[test]
fn the_knobs_set_the_countdown_and_a_push_enters_it() {
    let mut bench = counting_down();
    assert_eq!(time(&bench), "00:01:00", "as it comes from the maker");
    bench.act(Action::Inner(1)).unwrap();
    assert_eq!(bench.double(), ["Time", "", "Push ENT"]);
    assert_eq!(bench.names(), ["", "Cancel"]);
    assert_eq!(timer(&bench).cursor, Some(Part::Minutes));
    for (action, cursor, expected) in [
        (Action::Inner(4), Part::Minutes, "00:05:00"),
        (Action::Outer(1), Part::Seconds, "00:05:00"),
        (Action::Outer(1), Part::Seconds, "00:05:00"),
        (Action::Inner(-1), Part::Seconds, "00:05:59"),
        (Action::Inner(2), Part::Seconds, "00:05:01"),
        (Action::Outer(-2), Part::Hours, "00:05:01"),
        (Action::Inner(2), Part::Hours, "02:05:01"),
        (Action::Inner(-3), Part::Hours, "99:05:01"),
    ] {
        bench.act(action).unwrap();
        assert_eq!(timer(&bench).cursor, Some(cursor), "{action:?}");
        assert_eq!(time(&bench), expected, "{action:?}");
    }
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(timer(&bench).cursor, None);
    assert_eq!(timer(&bench).look, Look::Framed, "the push only enters it");
    start(&mut bench);
    bench.wait(2.0);
    assert_eq!(time(&bench), "99:04:59");
}

// 190-02766-02, "Timer Controls"
#[test]
fn cancel_leaves_the_countdown_as_it_was() {
    let leave: [fn(&mut Bench); 2] = [
        |bench| bench.press(Key::LowerSoft).unwrap(),
        |bench| {
            bench.press(Key::Menu).unwrap();
            bench.press(Key::UpperSoft).unwrap();
        },
    ];
    for leave in leave {
        let mut bench = counting_down();
        bench.act(Action::Inner(1)).unwrap();
        bench.act(Action::Inner(9)).unwrap();
        assert_eq!(time(&bench), "00:10:00");
        leave(&mut bench);
        assert_eq!(
            (time(&bench).as_str(), timer(&bench).cursor),
            ("00:01:00", None)
        );
    }
}

/// Nothing is set while the timer runs, nor where it counts up from zero.
#[test]
fn only_a_countdown_that_stands_still_is_set() {
    let mut up = timing();
    assert_eq!(up.act(Action::Inner(1)), Err(Refused::KeyInhibited));
    let mut down = counting_down();
    start(&mut down);
    for action in [Action::Inner(1), Action::Outer(1)] {
        assert_eq!(down.act(action), Err(Refused::KeyInhibited), "{action:?}");
    }
    // One that would be over at once does not start.
    let mut none = counting_down();
    none.act(Action::Inner(1)).unwrap();
    none.act(Action::Inner(-1)).unwrap();
    none.press(Key::DoubleKnob).unwrap();
    assert_eq!(
        (time(&none).as_str(), none.names()),
        ("00:00:00", ["Reset", ""])
    );
    assert_eq!(none.press(Key::LowerSoft), Err(Refused::KeyInhibited));
}

// 190-02766-02, "Set Countdown Timer" and "Pilot Specified Advisories"
#[test]
fn at_zero_it_blinks_tells_the_crew_and_counts_on_below_zero() {
    let mut bench = counting_down();
    set_seconds(&mut bench, 1);
    start(&mut bench);
    bench.wait(60.75);
    assert_eq!((time(&bench).as_str(), bench.told().len()), ("00:00:01", 0));
    let blinks = [(); 4].map(|()| {
        bench.wait(STEP_S);
        assert_eq!(time(&bench), "00:00:00");
        timer(&bench).is_dark
    });
    assert_eq!(blinks, [false, true, false, true]);
    assert_eq!(bench.told(), [Message::TimeIsUp]);
    bench.wait(STEP_S);
    assert_eq!(time(&bench), "-00:00:01");
    assert_eq!(
        (timer(&bench).reading.ink, timer(&bench).is_dark),
        (Ink::Black, false)
    );
    bench.wait(75.0);
    assert_eq!(time(&bench), "-00:01:16");
    bench.press(Key::LowerSoft).unwrap();
    bench.wait(5.0);
    assert_eq!(time(&bench), "-00:01:16");
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(time(&bench), "00:01:01");
}

// 190-02766-02, "View System Messages"
#[test]
fn that_the_time_is_up_is_told_until_the_crew_has_read_it() {
    let mut bench = counting_down();
    start(&mut bench);
    bench.wait(90.0);
    // A talk key that is stuck from now on is told of first, and stays.
    bench.inputs.talk = [true, false];
    bench.wait(30.25);
    let both = [Message::FirstTalkKeyStuck, Message::TimeIsUp];
    assert_eq!(bench.told(), both);
    bench.press(Key::Menu).unwrap();
    bench.act(Action::Outer(2)).unwrap();
    assert_eq!(bench.told(), both, "the list was not opened");
    bench.press(Key::DoubleKnob).unwrap();
    bench.wait(1.0);
    assert_eq!(bench.told(), both, "it is being read");
    bench.press(Key::LowerSoft).unwrap();
    assert_eq!(bench.told(), [Message::FirstTalkKeyStuck]);
    bench.inputs.talk = [false; 2];
    bench.wait(STEP_S);
    assert_eq!(bench.told().len(), 0);
}

// 190-02766-02, "Set Countdown Timer"
#[test]
fn the_countdown_is_kept_without_power_and_the_time_is_not() {
    let mut bench = counting_down();
    set_seconds(&mut bench, 5);
    start(&mut bench);
    bench.wait(10.0);
    bench.lose_supply(1.0);
    assert_eq!(bench.radio.memory().countdown.get(), 65);
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(
        (time(&bench).as_str(), timer(&bench).count.value),
        ("00:00:00", "CNT UP")
    );
    bench.act(Action::Outer(-1)).unwrap();
    assert_eq!(time(&bench), "00:01:05");
    // A number from a file that was tampered with stays within what can be shown.
    assert_eq!(Countdown::from(u32::MAX).get(), 359_999);
}

// 190-02766-02, "Customize Display Layout" and "Customize Pilot Settings"
#[test]
fn choosing_the_timer_gives_it_the_knob_and_choosing_another_ends_it() {
    /// Selects what stands at `place` of the first tab.
    fn choose(bench: &mut Bench, place: i32) {
        bench.press(Key::Menu).unwrap();
        bench.act(Action::Inner(place)).unwrap();
        bench.press(Key::DoubleKnob).unwrap();
        bench.press(Key::UpperSoft).unwrap();
    }
    let mut bench = Bench::new();
    choose(&mut bench, 5);
    assert_eq!(timer(&bench).look, Look::Framed);
    start(&mut bench);
    bench.wait(3.0);
    choose(&mut bench, 5);
    assert_eq!(time(&bench), "00:00:03", "it is chosen already");
    choose(&mut bench, 4);
    choose(&mut bench, 5);
    assert_eq!(time(&bench), "00:00:00");
}

#[test]
fn the_time_stays_at_the_last_that_can_be_shown() {
    let mut bench = timing();
    start(&mut bench);
    bench.radio.step(&bench.inputs, 400_000.0);
    assert_eq!(time(&bench), "99:59:59");
}
