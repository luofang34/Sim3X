//! The pages with the flight plan.

use sim_glass::Theme;
use sim3x_navigator::{
    Action, HomeKey, PlanColumn, PlanKey, PlanLine, PlanPageView, PlanTouch, Text, Touch,
    WaypointKey, WaypointKind,
};

use super::super::ink::Ink;
use super::bench::Bench;
use super::route::waypoint;
use super::{PageView, Shots, faces, ink, touched};

/// What the walk over the pages does not come to: the list at both ends and with nothing in it.
pub(super) fn shots() -> Shots {
    let mut first = planning();
    press(&mut first, Touch::Up);
    let mut last = planning();
    for _ in 0..7 {
        press(&mut last, Touch::Down);
    }
    let mut outside = planning();
    let mut empty = planning();
    if let Some(plan) = &mut outside.inputs.plan {
        plan.direct = Some(waypoint("MAPWPT", WaypointKind::User));
        plan.active = None;
        for row in plan.rows.iter_mut().flatten() {
            [row.distance, row.total] = [None; 2];
            row.track = None;
        }
    }
    if let Some(plan) = &mut empty.inputs.plan {
        plan.ends = [Text::EMPTY; 2];
        [plan.count, plan.lines] = [0; 2];
        plan.active = None;
        plan.rows.fill(None);
    }
    let shots = [
        ("first", first),
        ("last", last),
        ("outside", outside),
        ("empty", empty),
    ];
    let shots = shots.into_iter().map(|(name, mut bench)| {
        bench.wait(0.25);
        (format!("plan_list_{name}"), bench)
    });
    shots.collect()
}

/// The bench with the list of the plan on its screen.
pub(super) fn planning() -> Bench {
    let mut bench = Bench::new();
    press(&mut bench, Touch::Home(HomeKey::FlightPlan));
    bench
}

pub(super) fn press(bench: &mut Bench, touch: Touch) {
    bench.act(Action::Touch(touch));
    bench.wait(0.25);
}

/// `bench` after these touches.
pub(super) fn then(mut bench: Bench, touches: &[Touch]) -> Bench {
    for touch in touches {
        press(&mut bench, *touch);
    }
    bench
}

/// What a finger does on each of these words.
pub(super) fn does(bench: &Bench, words: &[(&str, Option<Touch>)]) {
    let page = ink(bench);
    let screen = bench.unit.screen().unwrap();
    for (word, does) in words {
        let at = page.word(word).over.centre();
        assert_eq!(touched(&screen, [at.x, at.y]), *does, "{word}");
    }
}

/// Touches the word and sees that it is the key for `touch`.
pub(super) fn press_word(bench: &mut Bench, word: &str, touch: PlanTouch) {
    let at = ink(bench).word(word).over.centre();
    let screen = bench.unit.screen().unwrap();
    let touch = Touch::Plan(touch);
    assert_eq!(touched(&screen, [at.x, at.y]), Some(touch), "{word}");
    press(bench, touch);
}

// Fig. 4-7.
#[test]
fn the_point_to_which_the_aircraft_flies_is_magenta_with_its_figures() {
    let shown = ink(&planning());
    assert!(shown.says("KSLE / KDLS"));
    assert!(shown.says("DTK / DIS"));
    // The first in view was flown already, and the leg begins there.
    assert_eq!(shown.word("UBG").colour, Theme::CYAN);
    assert!(shown.says("___\u{b0}") && shown.says("____ NM"));
    // 74 degrees true are 59 where the variation is 15 to the east.
    for word in ["059\u{b0}", "13.0 NM"] {
        assert_eq!(shown.word(word).colour, Theme::MAGENTA, "{word}");
    }
    let magenta = shown
        .fills
        .iter()
        .filter(|shape| shape.colour == Theme::MAGENTA);
    let heads: Vec<_> = magenta.map(|shape| shape.over.centre()).collect();
    let [head] = heads[..] else {
        panic!("{heads:?}");
    };
    let name = shown.word("Portland Troutdale").over;
    assert!(
        head.x < name.x && (head.y - name.y).abs() < 36.0,
        "{head:?}"
    );
}

// Fig. 4-8 and 4-10.
#[test]
fn a_leg_is_chosen_and_flown_with_the_finger() {
    let mut bench = planning();
    press_word(&mut bench, "Newberg", PlanTouch::Point(0));
    assert!(ink(&bench).says("UBG - Waypoint Options"));
    let activate = PlanTouch::Waypoint(WaypointKey::Activate);
    press_word(&mut bench, "Activate Leg", activate);
    let asked = ink(&bench);
    for word in ["Activate Leg?", "KSLE", "UBG"] {
        assert!(asked.says(word), "{word}");
    }
    press_word(&mut bench, "OK", PlanTouch::Accept);
    let PageView::Planning(PlanPageView::List(_)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
}

// Fig. 1-26 to 1-28.
#[test]
fn what_completes_an_identifier_is_dimmed_and_the_nearest_is_a_key() {
    let mut bench = planning();
    for _ in 0..7 {
        press(&mut bench, Touch::Down);
    }
    press_word(&mut bench, PlanLine::ADD, PlanTouch::Add);
    for sign in "KP".chars() {
        press(&mut bench, Touch::Sign(sign));
    }
    let shown = ink(&bench);
    assert_eq!(shown.word("KP").colour, Theme::CYAN);
    assert_eq!(shown.word("AE").colour, Theme::DISABLED);
    assert!(shown.says("Snohomish Co"));
    press_word(&mut bench, "KPDX", PlanTouch::Predicted);
    let PageView::Planning(PlanPageView::List(list)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(list.lines[2], Some(PlanLine::Add));
}

// Fig. 4-3.
#[test]
fn the_menu_has_the_keys_of_the_figure() {
    let mut bench = planning();
    press(&mut bench, Touch::Plan(PlanTouch::Menu));
    press_word(&mut bench, "Delete", PlanTouch::Key(PlanKey::Delete));
    press_word(&mut bench, "OK", PlanTouch::Accept);
    let mut plan = bench.inputs.plan.unwrap();
    plan.count = 0;
    bench.inputs.plan = Some(plan);
    bench.wait(0.25);
    press(&mut bench, Touch::Plan(PlanTouch::Menu));
    let dead = ink(&bench);
    for word in ["Delete", "Invert", "Preview"] {
        assert_eq!(dead.word(word).colour, Theme::DISABLED, "{word}");
    }
}

// Fig. 5-10.
#[test]
fn a_point_outside_the_plan_stands_in_its_title() {
    let mut bench = planning();
    let mut plan = bench.inputs.plan.unwrap();
    plan.direct = Some(waypoint("MAPWPT", WaypointKind::User));
    plan.active = None;
    bench.inputs.plan = Some(plan);
    bench.wait(0.25);
    let shown = Ink::of(&bench.picture(&mut faces()));
    assert!(shown.says("MAPWPT") && shown.says("D"));
    assert!(!shown.says("KSLE / KDLS"));
    let PageView::Planning(PlanPageView::List(list)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(list.columns, PlanColumn::USUAL);
}
