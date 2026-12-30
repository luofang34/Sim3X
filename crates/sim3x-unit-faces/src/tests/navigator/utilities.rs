//! The pages of the utilities (190-01004-03 Rev. P, sec. 14).

use sim_glass::Theme;
use sim3x_lines::{GroundSpeed, Seconds};
use sim3x_navigator::{
    FieldData, FieldTab, HomeKey, Message, Screen, SystemKey, Touch, TripTouch, UtilityKey,
    UtilityTouch,
};

use super::bench::Bench;
use super::entered::shows;
use super::planning::press;
use super::walk::touches;
use super::{Shots, ink, touched};

fn work(bench: &mut Bench, touch: UtilityTouch) {
    press(bench, Touch::Utility(touch));
}

fn timing() -> Bench {
    let mut bench = Bench::new();
    press(&mut bench, Touch::Home(HomeKey::Utilities));
    work(&mut bench, UtilityTouch::Key(UtilityKey::Timers));
    bench
}

/// One that has counted down from three seconds.
fn expired() -> Bench {
    let mut bench = timing();
    work(&mut bench, UtilityTouch::Direction);
    work(&mut bench, UtilityTouch::Preset);
    press(&mut bench, Touch::Digit(3));
    press(&mut bench, Touch::Enter);
    work(&mut bench, UtilityTouch::Run);
    bench.wait(3.0);
    bench
}

/// One that runs, with its time in the field at the right too.
fn running() -> Bench {
    let mut bench = Bench::new();
    let nth = FieldData::ALL
        .iter()
        .position(|data| *data == FieldData::GenericTimer);
    for touch in [
        Touch::Home(HomeKey::System),
        Touch::System(SystemKey::UserFields),
        Touch::Field,
        Touch::Tab(FieldTab::Data),
        Touch::Choice(nth.unwrap()),
        Touch::Back,
        Touch::Back,
        Touch::Home(HomeKey::Utilities),
        Touch::Utility(UtilityTouch::Key(UtilityKey::Timers)),
        Touch::Utility(UtilityTouch::Run),
    ] {
        press(&mut bench, touch);
    }
    bench.wait(17.0);
    bench
}

fn work_trip(bench: &mut Bench, touch: TripTouch) {
    work(bench, UtilityTouch::Trip(touch));
}

/// The page of the trip before the aircraft has flown, where that counts for the departure too.
fn on_the_ground() -> Bench {
    let mut bench = Bench::new();
    let report = bench.inputs.satellites.report.as_mut().unwrap();
    report.ground_speed = GroundSpeed::new(0.0).ok();
    bench.start_again();
    for touch in [
        Touch::Anywhere,
        Touch::Continue,
        Touch::Continue,
        Touch::Home(HomeKey::Utilities),
        Touch::Utility(UtilityTouch::Key(UtilityKey::Timers)),
        Touch::Utility(UtilityTouch::OtherTimers),
        Touch::Utility(UtilityTouch::Trip(TripTouch::DepartureStart)),
    ] {
        press(&mut bench, touch);
    }
    bench
}

/// The same after 58 minutes in the air.
fn flown() -> Bench {
    let mut bench = timing();
    work(&mut bench, UtilityTouch::OtherTimers);
    let report = bench.inputs.satellites.report.as_mut().unwrap();
    report.utc = Seconds::new(20_812.0 * 86_400.0 + 58_030.0).ok();
    for touch in [TripTouch::ResetTimer, TripTouch::ResetTime] {
        work_trip(&mut bench, touch);
    }
    bench.wait(3_480.0);
    bench
}

pub(super) fn shots() -> Shots {
    let mut told = expired();
    press(&mut told, Touch::Messages);
    let mut typing = timing();
    work(&mut typing, UtilityTouch::Preset);
    for digit in [1, 3, 0] {
        press(&mut typing, Touch::Digit(digit));
    }
    let timers = [
        ("trip", flown()),
        ("trip_new", on_the_ground()),
        ("running", running()),
        ("expired", expired()),
        ("told", told),
        ("typing", typing),
    ]
    .map(|(name, bench)| (format!("timer_{name}"), bench));
    let mut shots = Shots::from(timers);
    shots.push(("cleaning".to_owned(), cleaning()));
    shots
}

fn cleaning() -> Bench {
    let mut bench = Bench::new();
    press(&mut bench, Touch::Home(HomeKey::Utilities));
    work(&mut bench, UtilityTouch::Key(UtilityKey::CleanScreen));
    bench
}

// Fig. 14-48
#[test]
fn a_screen_that_is_cleaned_says_how_that_ends_and_has_no_key() {
    let bench = cleaning();
    let page = ink(&bench);
    let words: Vec<_> = page.words.iter().map(|word| word.text.as_str()).collect();
    assert_eq!(words, Screen::CLEANING);
    let screen = bench.unit.screen().unwrap();
    for word in &page.words {
        let at = word.over.centre();
        assert_eq!(touched(&screen, [at.x, at.y]), None);
    }
}

// Fig. 14-1
#[test]
fn a_long_name_on_a_key_takes_two_lines() {
    let mut bench = Bench::new();
    press(&mut bench, Touch::Home(HomeKey::Utilities));
    let page = ink(&bench);
    for [first, last] in [["DALT / TAS /", "Winds"], ["RAIM", "Prediction"]] {
        let [first, last] = [first, last].map(|word| page.word(word).over);
        assert!(first.y < last.y);
    }
}

// Fig. 14-11
#[test]
fn the_time_stands_beside_its_four_keys() {
    let bench = running();
    let page = ink(&bench);
    let times = page.words.iter().filter(|word| word.text == "00:00:17");
    let colours: Vec<_> = times.map(|word| word.colour).collect();
    assert_eq!(colours, [Theme::WHITE; 2], "on the page and in the field");
    for value in ["Up", "00:30:00"] {
        assert_eq!(page.word(value).colour, Theme::CYAN, "{value}");
    }
    let screen = bench.unit.screen().unwrap();
    let touch_on = |word: &str| {
        let at = page.word(word).over.centre();
        touched(&screen, [at.x, at.y])
    };
    for (word, does) in [
        ("Direction", UtilityTouch::Direction),
        ("Stop", UtilityTouch::Run),
        ("Preset", UtilityTouch::Preset),
        ("Reset", UtilityTouch::Return),
        ("Trip / DEP", UtilityTouch::OtherTimers),
    ] {
        assert_eq!(touch_on(word), Some(Touch::Utility(does)), "{word}");
    }
}

// Fig. 14-12
#[test]
fn the_trip_and_the_departure_have_a_window_each() {
    let bench = flown();
    let page = ink(&bench);
    for value in ["In Air", "Power On"] {
        assert_eq!(page.word(value).colour, Theme::CYAN, "{value}");
    }
    let timer = page.word("00:58:00").over;
    let departure = page
        .words
        .iter()
        .find(|word| word.text.starts_with("16:07 "));
    let departure = departure.unwrap().over;
    assert!(page.word("Trip Timer").over.y < timer.y);
    assert!(timer.y < page.word("Departure Time").over.y);
    assert!(page.word("Departure Time").over.y < departure.y);
    let screen = bench.unit.screen().unwrap();
    for (word, does) in [
        ("In Air", UtilityTouch::Trip(TripTouch::TimerStart)),
        ("Power On", UtilityTouch::Trip(TripTouch::DepartureStart)),
        ("Generic", UtilityTouch::OtherTimers),
    ] {
        let at = page.word(word).over.centre();
        let does = Some(Touch::Utility(does));
        assert_eq!(touched(&screen, [at.x, at.y]), does, "{word}");
    }
    // 'Reset' stands on both, in the window of the one that it leads back.
    let resets = page.words.iter().filter(|word| word.text == "Reset");
    let does: Vec<_> = resets
        .map(|word| word.over.centre())
        .map(|at| touched(&screen, [at.x, at.y]))
        .collect();
    let each = [TripTouch::ResetTimer, TripTouch::ResetTime];
    let each = each.map(|touch| Some(Touch::Utility(UtilityTouch::Trip(touch))));
    assert_eq!(does, each);
}

#[test]
fn before_the_first_flight_nothing_is_timed_and_no_departure_known() {
    let page = ink(&on_the_ground());
    assert!(page.says("00:00:00"));
    assert!(page.says("__:__"));
}

#[test]
fn a_timer_at_nothing_cannot_be_started_to_count_down() {
    let bench = expired();
    let page = ink(&bench);
    assert_eq!(page.word("Start").colour, Theme::DISABLED);
    let run = Touch::Utility(UtilityTouch::Run);
    assert!(touches(&bench).iter().all(|(touch, _)| *touch != run));
    let mut told = bench.clone();
    press(&mut told, Touch::Messages);
    let title = Message::TimerExpired.title("NAV").to_string();
    assert!(ink(&told).says(&title));
}

#[test]
fn the_preset_is_written_as_a_time_while_it_is_typed() {
    let mut bench = timing();
    work(&mut bench, UtilityTouch::Preset);
    assert!(ink(&bench).says("00:30:00"));
    for (digit, written, marks) in [
        (1, "00:00:01", "dddddddl"),
        (3, "00:00:13", "ddddddtl"),
        (0, "00:01:30", "ddddtttl"),
    ] {
        press(&mut bench, Touch::Digit(digit));
        shows(&bench, written, marks);
    }
    for _ in 0..3 {
        press(&mut bench, Touch::Erase);
    }
    shows(&bench, "00:00:00", "dddddddl");
}
