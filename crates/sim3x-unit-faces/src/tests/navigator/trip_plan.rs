//! The pages for the planning of a trip (190-01004-03 Rev. P, sec. 14.4).

use sim_glass::Theme;
use sim3x_navigator::{
    HomeKey, StretchSide, StretchTouch, Touch, TripPlanTouch, UtilityKey, UtilityTouch, WhenTouch,
};

use super::bench::Bench;
use super::planning::{does, press, then};
use super::{Shots, ink};

const COMPUTE: Touch = Touch::Utility(UtilityTouch::Compute);
const DATE: Touch = Touch::Utility(UtilityTouch::When(WhenTouch::Date));
const TIME: Touch = Touch::Utility(UtilityTouch::When(WhenTouch::Time));
const SENSORS: Touch = Touch::Utility(UtilityTouch::TripPlan(TripPlanTouch::Sensors));
const SPEED: Touch = Touch::Utility(UtilityTouch::TripPlan(TripPlanTouch::GroundSpeed));

const fn stretch(touch: StretchTouch) -> Touch {
    Touch::Utility(UtilityTouch::Stretch(touch))
}

fn begun() -> Bench {
    let key = Touch::Utility(UtilityTouch::Key(UtilityKey::TripPlan));
    then(Bench::new(), &[Touch::Home(HomeKey::Utilities), key])
}

/// From 21:33 on at 135 knots (fig. 14-21 and 14-22).
pub(super) fn entered() -> Bench {
    let typed =
        |digits: &[u8]| -> Vec<Touch> { digits.iter().copied().map(Touch::Digit).collect() };
    let mut bench = begun();
    for (key, digits) in [(TIME, &[2, 1, 3, 3][..]), (SPEED, &[1, 3, 5])] {
        press(&mut bench, key);
        bench = then(bench, &typed(digits));
        press(&mut bench, Touch::Enter);
    }
    bench
}

fn from_here() -> Bench {
    then(entered(), &[stretch(StretchTouch::Here)])
}

fn along_the_plan() -> Bench {
    then(entered(), &[stretch(StretchTouch::Mode)])
}

/// Along the first plan of the catalogue.
fn along_a_stored_one() -> Bench {
    let list = stretch(StretchTouch::Plan);
    then(along_the_plan(), &[list, stretch(StretchTouch::Line(1))])
}

pub(super) fn shots() -> Shots {
    let shots = [
        ("begun", begun()),
        ("points", entered()),
        ("points_results", then(entered(), &[COMPUTE])),
        ("from_here", from_here()),
        ("from_here_results", then(from_here(), &[COMPUTE])),
        ("plan", along_the_plan()),
        ("plan_results", then(along_the_plan(), &[COMPUTE])),
        (
            "plans",
            then(along_the_plan(), &[stretch(StretchTouch::Plan)]),
        ),
        ("stored", along_a_stored_one()),
        ("stored_results", then(along_a_stored_one(), &[COMPUTE])),
        ("leg_results", {
            let next = stretch(StretchTouch::Behind);
            then(along_the_plan(), &[COMPUTE, next, next, next, next])
        }),
        ("told", then(along_the_plan(), &[SENSORS])),
        ("time", then(entered(), &[TIME])),
        ("speed", then(entered(), &[SPEED])),
    ];
    shots
        .into_iter()
        .map(|(name, bench)| (format!("trip_plan_{name}"), bench))
        .collect()
}

// Fig. 14-15 and 14-22
#[test]
fn the_departure_stands_beside_the_speed_under_the_way() {
    let bench = entered();
    let end = |side| Some(stretch(StretchTouch::End(side)));
    does(
        &bench,
        &[
            ("Utilities - Trip Planning", None),
            ("P.POS", Some(stretch(StretchTouch::Here))),
            ("KBKE", end(StretchSide::From)),
            ("KPUC", end(StretchSide::To)),
            ("Use Sensor", Some(SENSORS)),
            ("Point to Point", Some(stretch(StretchTouch::Mode))),
            ("FOR PLANNING", None),
            ("21:33 UTC", Some(TIME)),
            ("25-DEC-26", Some(DATE)),
            ("135 KT", Some(SPEED)),
        ],
    );
    let page = ink(&bench);
    let at = |word: &str| page.word(word).over.centre();
    let names = ["Depart Time", "Depart Date", "Ground Speed"].map(at);
    assert!(names[0].x < names[1].x && names[1].x < names[2].x);
    assert!(at("Point to Point").y < names[1].y && names[1].y < at("25-DEC-26").y);
    does(
        &along_the_plan(),
        &[("Active FPL", Some(stretch(StretchTouch::Plan)))],
    );
}

// Fig. 14-21
#[test]
fn what_is_worked_out_stands_in_three_rows() {
    let page = ink(&then(entered(), &[COMPUTE]));
    // Counted from the magnetic north, which lies 15 degrees to the east.
    let rows = [
        &[("DIS", "444 NM"), ("DTK", "133\u{b0}"), ("ESA", "14000 FT")][..],
        &[("ETE", "03:17:17"), ("ETA", "00:50 UTC")],
        &[("Sunrise / Sunset (Dest)", "14:08 UTC / 01:53 UTC")],
    ];
    // The column beside the page has a time enroute of its own.
    let at = |word: &str| {
        let mut found = page.words.iter().filter(|found| found.text == word);
        let on_page = found.find(|word| word.over.right() < 480.0);
        on_page.unwrap().over.centre()
    };
    let mut last_y = at("KBKE").y;
    for row in rows {
        let mut last_x = 0.0;
        for (name, value) in row {
            let [name, value] = [name, value].map(|word| at(word));
            assert!(last_y < name.y && name.y < value.y);
            assert!((name.x - value.x).abs() < 1.0 && last_x < name.x);
            last_x = name.x;
        }
        last_y = at(row[0].1).y;
    }
}

// Fig. 14-25 and 14-26
#[test]
fn all_of_the_plan_has_no_track_and_one_leg_has() {
    let bench = then(along_the_plan(), &[COMPUTE]);
    let next = stretch(StretchTouch::Behind);
    does(
        &bench,
        &[("Prev", None), ("Next", Some(next)), ("(Cum)", None)],
    );
    let page = ink(&bench);
    assert!(page.says("___\u{b0}") && !page.says("133\u{b0}"));
    let bench = then(bench, &[next, next, next]);
    let before = stretch(StretchTouch::Before);
    does(&bench, &[("Prev", Some(before)), ("133\u{b0}", None)]);
}

// Fig. 14-18 and 14-20
#[test]
fn the_time_and_the_speed_have_keypads_with_their_own_titles() {
    let enter = ("Enter", Some(Touch::Enter));
    let time = then(entered(), &[TIME]);
    does(
        &time,
        &[("Departure Time", None), ("21:33 UTC", None), enter],
    );
    let date = then(entered(), &[DATE]);
    does(&date, &[("Departure Date", None), enter]);
    let speed = then(entered(), &[SPEED]);
    does(&speed, &[("Ground Speed", None), ("135 KT", None), enter]);
    assert_eq!(ink(&speed).word("135 KT").colour, Theme::BLACK);
}

#[test]
fn the_measured_speed_is_no_key() {
    let bench = then(entered(), &[SENSORS]);
    does(&bench, &[("Ground Speed", None), ("118 KT", None)]);
    does(
        &bench,
        &[("Use Sensor", Some(SENSORS)), ("21:33 UTC", Some(TIME))],
    );
    let page = ink(&then(bench, &[COMPUTE]));
    assert!(page.says("03:45:43"), "444 miles at 118 knots");
}

#[test]
fn dashes_stand_for_what_is_not_known() {
    let mut bench = begun();
    bench.inputs.plan = None;
    bench.inputs.satellites.report = None;
    bench.wait(0.25);
    does(&bench, &[("Depart Time", None), ("Depart Date", None)]);
    let page = ink(&then(bench, &[COMPUTE]));
    for words in [
        "____ NM",
        "___\u{b0}",
        "____ FT",
        "__:__:__",
        "__:__ / __:__",
    ] {
        assert!(page.says(words), "{words}");
    }
}
