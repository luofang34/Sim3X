//! What the navigator has from the satellites.

use sim3x_avionics::calendar;
use sim3x_navigator::{
    Line, ReminderKind, ReminderTouch, SubKey, SystemKey, UtilityKey, UtilityTouch, WhenTouch,
};

use super::*;

/// The time of day in the flight as a clock writes it.
fn time(flown: &Flown) -> Option<String> {
    let [hour, minute, second] = calendar::time_of_day(START_UNIX_S + flown.elapsed_s);
    Some(format!("{hour:02}:{minute:02}:{second:02} UTC"))
}

impl Flown {
    /// Has the page open on which the navigator writes the time.
    fn open_time(&mut self) {
        self.go_home();
        for touch in [
            Touch::Home(HomeKey::System),
            Touch::System(SystemKey::Setup),
            Touch::Sub(SubKey::DateTime),
        ] {
            self.touch(touch);
        }
    }

    fn go_home(&mut self) {
        self.steer(Action::Down(Key::Home));
        self.steer(Action::Up(Key::Home));
        self.fly(0.1);
    }

    /// The time on that page.
    fn time_shown(&self) -> Option<String> {
        let PageView::Settings(page) = self.picture().page else {
            panic!("another page");
        };
        let mut lines = page.lines.into_iter().flatten();
        let clock = lines.find_map(|line| match line {
            Line::Clock(clock) => Some(clock),
            _ => None,
        });
        clock.unwrap().map(|clock| clock.to_string())
    }

    /// Whether the crew finds words of its own among the messages, which it reads and leaves.
    fn finds_own_words(&mut self) -> bool {
        self.touch(Touch::Messages);
        let PageView::Messages(page) = self.picture().page else {
            panic!("another page");
        };
        self.touch(Touch::Messages);
        let mut lines = page.lines.into_iter().flatten();
        lines.any(|line| matches!(line, MessageLine::Crew(_)))
    }
}

/// The hour of the weather can be held while the flight goes on. The satellites do not wait for it,
/// and their receiver has the time from them.
#[test]
fn the_navigator_has_the_time_of_the_satellites_whatever_the_hour_of_the_weather() {
    let mut flown = fitted();
    flown.open_time();
    assert_eq!(flown.time_shown(), time(&flown));
    flown.held_hour_s = Some(START_UNIX_S - 40_000.0);
    flown.fly(1.0);
    assert_eq!(flown.time_shown(), time(&flown));
}

/// Has the crew write a message for ten minutes to two, which is some minutes ahead.
fn write_message(flown: &mut Flown) {
    let utility = |touch| Touch::Utility(touch);
    let reminder = |touch| utility(UtilityTouch::Reminder(touch));
    for touch in [
        Touch::Home(HomeKey::Utilities),
        utility(UtilityTouch::Key(UtilityKey::ScheduledMessages)),
        reminder(ReminderTouch::Create),
        reminder(ReminderTouch::Words),
        Touch::Sign('A'),
        Touch::Enter,
        reminder(ReminderTouch::Kind),
        reminder(ReminderTouch::Choose(ReminderKind::Event)),
        utility(UtilityTouch::When(WhenTouch::Time)),
    ] {
        flown.touch(touch);
    }
    for digit in [1, 3, 5, 0] {
        flown.touch(Touch::Digit(digit));
    }
    flown.touch(Touch::Enter);
    flown.touch(Touch::Enter);
}

/// The clock in the receiver goes on by itself. While nothing confirms it neither unit writes the
/// time, but what the crew wants to be told at a time is told then.
#[test]
fn a_message_comes_at_its_time_though_the_satellites_were_lost_minutes_before() {
    let mut flown = fitted();
    write_message(&mut flown);
    flown.broken.no_fix = true;
    flown.held_hour_s = Some(START_UNIX_S - 40_000.0);
    let until_s = |flown: &Flown, minute: f64, second: f64| {
        let since_midnight_s = (START_UNIX_S + flown.elapsed_s) % 86_400.0;
        13.0 * 3_600.0 + minute * 60.0 + second - since_midnight_s
    };
    let wait_s = until_s(&flown, 49.0, 55.0);
    assert!(wait_s > 150.0, "{wait_s} seconds without a satellite");
    flown.fly(wait_s);
    assert!(!flown.finds_own_words());
    flown.fly(until_s(&flown, 50.0, 1.0));
    assert!(flown.finds_own_words());
    flown.open_time();
    assert_eq!(
        (flown.time_shown(), flown.deck.suite.sensed.utc_s),
        (None, None)
    );
    flown.broken.no_fix = false;
    flown.fly(1.0);
    assert_eq!(flown.time_shown(), time(&flown));
}
