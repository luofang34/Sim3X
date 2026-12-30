//! The satellites on the navigator, and the time that it has from them.

use std::f64::consts::PI;

use sim3x_avionics::calendar;
use sim3x_avionics::demo::point;
use sim3x_avionics::navdata::{NavPoint, PointKind};
use sim3x_avionics::sensed::Satellite;
use sim3x_navigator::{
    Line, PredictionResult, PredictionTouch, ReminderKind, ReminderTouch, SkyAsked, SubKey,
    SystemKey, Tracking, UtilitiesView, UtilityKey, UtilityTouch, WhenTouch,
};

use super::*;
use crate::satellites;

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
    flown.says_of_them = Some(Vec::new());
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
    flown.says_of_them = None;
    flown.fly(1.0);
    assert_eq!(flown.time_shown(), time(&flown));
}

impl Flown {
    /// The number of each satellite on the page of the navigator, how far the unit is with it, the
    /// height of its bar and whether it has a D.
    fn on_the_page(&self) -> Vec<(u8, Tracking, f64, bool)> {
        let PageView::GpsStatus(page) = self.picture().page else {
            panic!("another page");
        };
        let satellites = page.satellites.into_iter().flatten();
        satellites
            .map(|it| (it.number, it.tracking, it.strength, it.is_corrected))
            .collect()
    }
}

/// A satellite of the simulator's receiver, 30 degrees high in the east.
const fn seen(prn: u8, stage: Stage) -> SatelliteInView {
    let is_heard = !matches!(stage, Stage::Sought);
    SatelliteInView {
        prn,
        elevation_rad: PI / 6.0,
        azimuth_rad: PI / 2.0,
        cn0_db_hz: if is_heard { Some(40.0) } else { None },
        stage,
        corrected: matches!(stage, Stage::Used) && prn < 120,
    }
}

/// The display and the navigator are told the same. The number 133 is shown less 87.
#[test]
fn the_satellites_are_those_of_which_the_receiver_tells() {
    let mut flown = fitted();
    flown.touch(Touch::Home(HomeKey::System));
    flown.touch(Touch::System(SystemKey::GpsStatus));
    flown.says_of_them = Some(vec![
        seen(2, Stage::Sought),
        seen(5, Stage::Collecting),
        seen(11, Stage::Ready),
        seen(20, Stage::Excluded),
        seen(24, Stage::Used),
        seen(133, Stage::Used),
    ]);
    flown.fly(0.1);
    let bar = f64::from(40.0_f32 / 50.0);
    assert_eq!(
        flown.on_the_page(),
        [
            (2, Tracking::Searching, 0.0, false),
            (5, Tracking::Collecting, bar, false),
            (11, Tracking::Ready, bar, true),
            (20, Tracking::Excluded, bar, false),
            (24, Tracking::Used, bar, true),
            (46, Tracking::Used, bar, true),
        ]
    );
    let on_the_display = &flown.deck.suite.sensed.satellites;
    let numbers: Vec<_> = on_the_display.iter().map(|seen| seen.prn).collect();
    assert_eq!(numbers, [2, 5, 11, 20, 24, 46]);
    let first = on_the_display[0];
    assert_eq!((first.signal_db_hz, first.bar()), (None, 0.0));
    let place = [first.elevation_deg, first.azimuth_deg];
    assert!((place[0] - 30.0).abs() < 1e-3 && (place[1] - 90.0).abs() < 1e-3);
    // One that tells of none has none, and nobody makes any up for it.
    flown.says_of_them = Some(Vec::new());
    flown.fly(0.1);
    assert_eq!(flown.on_the_page(), []);
    assert!(flown.deck.suite.sensed.satellites.is_empty());
}

/// Opens the page of the prediction, and chooses `ident` for it.
fn predicting(ident: &str) -> Flown {
    let mut flown = fitted();
    flown.world.more.push(NavPoint {
        at: THIN,
        ..point("THINN", PointKind::Fix, 0.0, 0.0)
    });
    flown.touch(Touch::Home(HomeKey::Utilities));
    flown.touch(utility(UtilityTouch::Key(UtilityKey::Prediction)));
    flown.touch(predict(PredictionTouch::Waypoint));
    for sign in ident.chars() {
        flown.touch(Touch::Sign(sign));
    }
    flown.touch(Touch::Enter);
    flown
}

const fn utility(touch: UtilityTouch) -> Touch {
    Touch::Utility(touch)
}

const fn predict(touch: PredictionTouch) -> Touch {
    utility(UtilityTouch::Prediction(touch))
}

/// The prediction and the page have one sky, also while the hour of the weather is held.
#[test]
fn the_prediction_for_here_and_now_has_the_satellites_of_the_page() {
    let mut flown = predicting("KTST");
    flown.held_hour_s = Some(START_UNIX_S - 40_000.0);
    flown.fly(1.0);
    flown.steer(Action::Touch(predict(PredictionTouch::Compute)));
    let now_s = START_UNIX_S + flown.elapsed_s;
    let mut nearest = None::<SkyAsked>;
    while let Some(asked) = flown.navigator().asks_sky() {
        let off_s = |asked: &SkyAsked| (asked.utc.get() - now_s).abs();
        if nearest.is_none_or(|nearest| off_s(&asked) < off_s(&nearest)) {
            nearest = Some(asked);
        }
        flown.step();
    }
    let asked = nearest.unwrap();
    assert!((asked.utc.get() - now_s).abs() <= 60.0, "{asked:?}");
    let there = satellites::predicted(asked);
    let here = &flown.deck.suite.sensed.satellites;
    let numbers = |sky: &[Satellite]| {
        let used = sky.iter().filter(|seen| seen.gives_distance());
        used.map(|seen| seen.prn).collect::<Vec<_>>()
    };
    assert!(numbers(here).len() >= 5, "{here:?}");
    assert_eq!(numbers(&there), numbers(here));
    for (there, here) in there.iter().zip(here) {
        assert!((there.elevation_deg - here.elevation_deg).abs() < 1.0);
    }
}

/// Where a receiver cannot check itself in the flight's own sky. Over the field there are always
/// satellites enough for that. Here only six stand over the horizon at a quarter to eleven, and
/// without one of them the others lie too close together to tell whether it is wrong: by hand a
/// fault of 0.39 nautical miles would go unseen, and 0.3 are allowed.
const THIN: LatLon = LatLon::new(36.0, -60.0);

/// The sky that the navigator judges is that of the place and the time for which it asks.
#[test]
fn the_satellites_of_another_time_are_told_to_the_navigator() {
    let mut flown = predicting("THINN");
    let compute = |flown: &mut Flown| {
        flown.touch(predict(PredictionTouch::Compute));
        flown.fly(1.0);
        match flown.picture().page {
            PageView::Utilities(UtilitiesView::Prediction(page)) => page.result,
            page => panic!("{page:?}"),
        }
    };
    assert_eq!(compute(&mut flown), PredictionResult::Available);
    flown.touch(utility(UtilityTouch::When(WhenTouch::Time)));
    for digit in [1, 0, 4, 5] {
        flown.touch(Touch::Digit(digit));
    }
    flown.touch(Touch::Enter);
    assert_eq!(compute(&mut flown), PredictionResult::Unavailable);
}

/// The navigator's vertical uncertainty comes from the receiver's reported height accuracy when
/// present, rather than assuming a fixed multiple of horizontal accuracy.
#[test]
fn vertical_uncertainty_comes_from_the_receiver_solution() {
    let mut flown = fitted();
    flown.touch(Touch::Home(HomeKey::System));
    flown.touch(Touch::System(SystemKey::GpsStatus));
    flown.fly(0.1);
    let fix = flown.deck.suite.sensed.navigator.fix.unwrap();
    let reported_ft = fix
        .height_accuracy_ft
        .expect("height accuracy from receiver");
    let PageView::GpsStatus(page) = flown.picture().page else {
        panic!("another page");
    };
    let quality = page.quality.expect("quality shown");
    assert!((quality.horizontal_ft - fix.accuracy_ft).abs() < 1e-6);
    assert!((quality.vertical_ft - reported_ft).abs() < 1e-6);
}
