//! The page for a hold (190-01004-03 Rev. P, sec. 4.2.3.1 and 5.8).

use sim_glass::Theme;
use sim3x_navigator::{
    Action, DirectTouch, HoldNumber, HoldTouch, Key, PlanTouch, Touch, WaypointKey,
};

use super::super::ink::Ink;
use super::bench::Bench;
use super::entered::shows;
use super::planning::{planning, press, press_word};
use super::{Shots, ink};

const NUMBER: fn(HoldNumber) -> PlanTouch = |number| PlanTouch::Hold(HoldTouch::Number(number));

fn enter(bench: &mut Bench, number: HoldNumber, digits: &[u8]) {
    press_word(bench, number.as_str(), NUMBER(number));
    for digit in digits {
        press(bench, Touch::Digit(*digit));
    }
}

fn at_waypoint() -> Bench {
    let mut bench = planning();
    press(&mut bench, Touch::Plan(PlanTouch::Point(1)));
    let key = PlanTouch::Waypoint(WaypointKey::Hold);
    press_word(&mut bench, "Hold at", key);
    bench
}

fn direct(touch: DirectTouch) -> PlanTouch {
    PlanTouch::Direct(touch)
}

/// The page for a direct course with a waypoint on it.
fn at_direct() -> Bench {
    let mut bench = planning();
    bench.act(Action::Down(Key::DirectTo));
    bench.act(Action::Up(Key::DirectTo));
    bench.wait(0.25);
    press(&mut bench, Touch::Plan(direct(DirectTouch::Waypoint)));
    for sign in "KFRG".chars() {
        press(&mut bench, Touch::Sign(sign));
    }
    press(&mut bench, Touch::Enter);
    bench
}

fn loaded_at_direct() -> Bench {
    let mut bench = at_direct();
    press_word(&mut bench, "Hold", direct(DirectTouch::Hold));
    enter(&mut bench, HoldNumber::Course, &[4, 1]);
    press(&mut bench, Touch::Enter);
    press_word(&mut bench, "Load Hold", PlanTouch::Hold(HoldTouch::Load));
    bench
}

/// The pages with what the crew has set.
pub(super) fn shots() -> Shots {
    let mut set = at_waypoint();
    enter(&mut set, HoldNumber::Course, &[3, 4, 1]);
    press(&mut set, Touch::Enter);
    enter(&mut set, HoldNumber::Cleared, &[2, 3, 4, 3]);
    press(&mut set, Touch::Enter);
    vec![
        ("plan_hold_set".to_owned(), set),
        ("plan_direct_hold".to_owned(), loaded_at_direct()),
    ]
}

// Fig. 4-30.
#[test]
fn a_hold_is_set_with_the_keys_and_told_in_words() {
    let mut bench = at_waypoint();
    let page = ink(&bench);
    for word in ["Inbound", "Right Turn", "Time", "01:00", "__:__ UTC"] {
        assert_eq!(page.word(word).colour, Theme::CYAN, "{word}");
    }
    assert!(page.says("Hold At Waypoint"));

    enter(&mut bench, HoldNumber::Course, &[3, 4, 1]);
    shows(&bench, "341\u{b0}", "ttlt");
    press(&mut bench, Touch::Enter);
    enter(&mut bench, HoldNumber::Cleared, &[2, 3, 4, 3]);
    shows(&bench, "23:43 UTC", "ttttltttt");
    press(&mut bench, Touch::Enter);
    let page = ink(&bench);
    assert_eq!(page.word("23:43 UTC").colour, Theme::CYAN);
    assert_eq!(page.word("Hold S of KTTD").colour, Theme::WHITE);

    press_word(&mut bench, "Leg Type", PlanTouch::Hold(HoldTouch::Legs));
    let page = ink(&bench);
    assert_eq!(page.word("Load Hold").colour, Theme::DISABLED);
    enter(&mut bench, HoldNumber::Distance, &[6]);
    press(&mut bench, Touch::Point);
    press(&mut bench, Touch::Digit(5));
    shows(&bench, "06.5 NM", "dttlttt");
    press(&mut bench, Touch::Enter);
    press_word(&mut bench, "Load Hold", PlanTouch::Hold(HoldTouch::Load));
}

// Fig. 5-11 to 5-13.
#[test]
fn a_direct_course_with_a_hold_says_so_on_its_key() {
    let holds = |page: &Ink| page.words.iter().filter(|word| word.text == "Hold").count();
    assert_eq!(holds(&ink(&at_direct())), 1, "the key that opens its page");
    let mut bench = loaded_at_direct();
    let page = ink(&bench);
    assert_eq!(holds(&page), 2);
    assert_eq!(page.word("221\u{b0}").colour, Theme::CYAN);
    press_word(&mut bench, "Activate", direct(DirectTouch::Activate));
}
