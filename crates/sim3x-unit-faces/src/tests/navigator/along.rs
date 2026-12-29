//! The keypad for a point along the plan (190-01004-03 Rev. P, fig. 4-16).

use sim_glass::Theme;
use sim3x_navigator::{PlanTouch, Touch, WaypointKey};

use super::bench::Bench;
use super::ink;
use super::planning::{planning, press, press_word};

fn opened() -> Bench {
    let mut bench = planning();
    press(&mut bench, Touch::Plan(PlanTouch::Point(1)));
    let key = PlanTouch::Waypoint(WaypointKey::AlongTrack);
    press(&mut bench, Touch::Plan(key));
    bench
}

#[test]
fn the_side_is_a_key_and_a_sign() {
    let mut bench = opened();
    let page = ink(&bench);
    assert!(page.says("Along Track Offset"));
    assert_eq!(page.word("Before").colour, Theme::CYAN);
    assert!(page.says("-000 NM"));
    press(&mut bench, Touch::Digit(4));
    assert!(ink(&bench).says("-004 NM"));
    press_word(&mut bench, "Mode", PlanTouch::Mode);
    let page = ink(&bench);
    assert!(page.says("After"));
    assert!(page.says("+004 NM"));
}
