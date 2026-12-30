//! The pages that tell whether satellites will be there, and those for a day and a time
//! (190-01004-03 Rev. P, sec. 14.3).

use sim_glass::Theme;
use sim3x_navigator::{
    DatePart, HomeKey, Navigator, PredictionTouch, SATELLITES, Satellites, Setup, Sight, SkyAsked,
    SkyTold, TimeFormat, Touch, UtilityKey, UtilityTouch, WhenTouch,
};

use super::bench::Bench;
use super::entered::shows;
use super::planning::{does, press, then};
use super::walk::touches;
use super::{Shots, ink};

const WAYPOINT: Touch = predict(PredictionTouch::Waypoint);
const COMPUTE: Touch = predict(PredictionTouch::Compute);
const DATE: Touch = when(WhenTouch::Date);
const TIME: Touch = when(WhenTouch::Time);

const fn predict(touch: PredictionTouch) -> Touch {
    Touch::Utility(UtilityTouch::Prediction(touch))
}

const fn when(touch: WhenTouch) -> Touch {
    Touch::Utility(UtilityTouch::When(touch))
}

/// The answer to what the unit has `asked`: one satellite overhead and `count` round the place.
pub(super) fn sky(asked: SkyAsked, count: u8) -> SkyTold {
    let round = (0..count).map(|nth| Sight {
        azimuth_deg: f32::from(nth) * 360.0 / f32::from(count),
        elevation_deg: 40.0,
    });
    let overhead = Sight {
        azimuth_deg: 0.0,
        elevation_deg: 90.0,
    };
    let mut seen = [None; SATELLITES];
    for (place, sight) in seen.iter_mut().zip(round.chain([overhead])) {
        *place = Some(sight);
    }
    SkyTold { asked, seen }
}

pub(super) fn begun() -> Bench {
    let key = Touch::Utility(UtilityTouch::Key(UtilityKey::Prediction));
    then(Bench::new(), &[Touch::Home(HomeKey::Utilities), key])
}

/// An airport is chosen.
fn chosen() -> Bench {
    let signs = "KBKE".chars().map(Touch::Sign);
    let mut touches = vec![WAYPOINT];
    touches.extend(signs);
    touches.push(Touch::Enter);
    then(begun(), &touches)
}

/// It is worked out with so many satellites round the place.
fn known(count: u8) -> Bench {
    let mut bench = chosen();
    bench.satellites_there = count;
    press(&mut bench, COMPUTE);
    bench.wait(3.0);
    bench
}

/// The keypad for the time of a clock of twelve hours.
fn twelve() -> Bench {
    let mut bench = Bench::new();
    let mut memory = bench.unit.memory();
    memory.settings.time_format = TimeFormat::Local12;
    *bench.unit = Navigator::remembered(memory, Setup::default());
    bench.wait(0.25);
    let key = Touch::Utility(UtilityTouch::Key(UtilityKey::Prediction));
    then(bench, &[Touch::Home(HomeKey::Utilities), key, TIME])
}

fn years() -> Bench {
    then(begun(), &[DATE, when(WhenTouch::Part(DatePart::Year))])
}

pub(super) fn shots() -> Shots {
    let shots = [
        ("begun", begun()),
        ("chosen", chosen()),
        ("computing", then(chosen(), &[COMPUTE])),
        ("available", known(6)),
        ("unavailable", known(3)),
        ("date", then(begun(), &[DATE])),
        ("years", years()),
        ("time", then(begun(), &[TIME, Touch::Digit(9)])),
        ("time_twelve", twelve()),
    ];
    shots
        .into_iter()
        .map(|(name, bench)| (format!("prediction_{name}"), bench))
        .collect()
}

// Fig. 14-13
#[test]
fn what_is_chosen_stands_beside_what_comes_of_it() {
    let bench = begun();
    let words = [
        ("Utilities - RAIM Prediction", None),
        ("Waypoint", Some(WAYPOINT)),
        ("25-DEC-26", Some(DATE)),
        ("12:00 UTC", Some(TIME)),
        ("RAIM Status", None),
        ("Compute RAIM", None),
        ("____", None),
    ];
    does(&bench, &words);
    let page = ink(&bench);
    assert_eq!(page.word("Compute RAIM").colour, Theme::DISABLED);
    let at = |word: &str| page.word(word).over.centre();
    let keys = ["Waypoint", "Arrival Date", "Arrival Time"].map(at);
    assert!(keys[0].y < keys[1].y && keys[1].y < keys[2].y);
    let beside = ["RAIM Status", "Compute RAIM", "____"].map(at);
    assert!(beside[0].y < beside[1].y && beside[1].y < beside[2].y);
    assert!(beside.iter().all(|at| at.x > keys[0].x + 100.0));
    does(
        &chosen(),
        &[("KBKE", Some(WAYPOINT)), ("Compute RAIM", Some(COMPUTE))],
    );
}

/// Before the time is known there is none to choose from.
#[test]
fn without_the_time_its_keys_are_dead() {
    let mut bench = begun();
    bench.inputs.satellites = Satellites::NONE;
    bench.wait(0.25);
    let found = touches(&bench);
    let is_there = |touch| found.iter().any(|(there, _)| *there == touch);
    assert!(is_there(WAYPOINT) && !is_there(DATE) && !is_there(TIME));
}

// Fig. 14-14
#[test]
fn what_came_of_it_stands_under_the_key() {
    let bench = then(chosen(), &[COMPUTE]);
    does(&bench, &[("Computing", None), ("Compute RAIM", None)]);
    for (count, words, colour) in [
        (6, "RAIM Available", Theme::GREEN),
        (3, "RAIM Unavailable", Theme::YELLOW),
    ] {
        let bench = known(count);
        does(&bench, &[(words, None), ("Compute RAIM", Some(COMPUTE))]);
        assert_eq!(ink(&bench).word(words).colour, colour);
    }
}

// Fig. 14-19
#[test]
fn the_list_for_a_part_of_the_day_lies_over_its_key() {
    let part = |part| Some(when(WhenTouch::Part(part)));
    let day = then(begun(), &[DATE]);
    does(
        &day,
        &[
            ("Arrival Date", None),
            ("25", part(DatePart::Day)),
            ("December", part(DatePart::Month)),
            ("2026", part(DatePart::Year)),
            ("Enter", Some(Touch::Enter)),
        ],
    );
    let below = ink(&day).word("2026").over.centre();
    let list = years();
    let line = |nth| Some(when(WhenTouch::Line(nth)));
    does(
        &list,
        &[
            ("Select Year", None),
            ("2025", line(0)),
            ("2026", line(1)),
            ("2027", line(2)),
            ("December", None),
        ],
    );
    let page = ink(&list);
    let at = |word: &str| page.word(word).over.centre();
    assert!((at("2026").x - below.x).abs() < 1.0);
    assert!(at("Select Year").y < at("2025").y && at("2025").y < at("2026").y);
    assert!(page.says("25") && !page.says("Year"));
}

// Fig. 14-18
#[test]
fn a_time_is_written_with_what_it_is_counted_from() {
    let bench = then(begun(), &[TIME]);
    let words = [
        ("Arrival Time", None),
        ("12:00 UTC", None),
        ("Enter", Some(Touch::Enter)),
    ];
    does(&bench, &words);
    assert!(!ink(&bench).says("AM/PM"));
    let typed = then(bench, &[Touch::Digit(1), Touch::Digit(6), Touch::Digit(3)]);
    shows(&typed, "01:63 UTC", "dtttltttt");
    let bench = twelve();
    does(
        &bench,
        &[("12:00 PM", None), ("AM/PM", Some(Touch::OtherSide))],
    );
    assert!(ink(&then(bench, &[Touch::OtherSide])).says("12:00 AM"));
}
