//! The page for a direct course (190-01004-03 Rev. P, sec. 5).

use sim_glass::Theme;
use sim3x_navigator::{
    Action, DirectTab, DirectTouch, DirectView, Key, LeftKey, PlanNumber, PlanPageView, PlanTouch,
    Touch, WaypointKind,
};

use super::bench::Bench;
use super::entered::shows;
use super::planning::{planning, press, press_word};
use super::route::waypoint;
use super::{PageView, ink, touched};

/// The key with the course.
const COURSE: &str = PlanNumber::Course.as_str();

fn opened(mut bench: Bench) -> Bench {
    bench.act(Action::Down(Key::DirectTo));
    bench.act(Action::Up(Key::DirectTo));
    bench.wait(0.25);
    bench
}

fn press_direct(bench: &mut Bench, word: &str, touch: DirectTouch) {
    press_word(bench, word, PlanTouch::Direct(touch));
}

// Fig. 5-2, 5-4 and 5-5.
#[test]
fn a_waypoint_of_the_plan_is_chosen_with_a_course_and_flown_to() {
    let mut bench = opened(planning());
    press_direct(&mut bench, "FPL", DirectTouch::Tab(DirectTab::Plan));
    let list = ink(&bench);
    assert_eq!(list.word("Newberg").colour, Theme::WHITE);
    // The hold cannot be flown to by itself (sec. 5.2).
    let hold = list.word("Holding pattern");
    assert_eq!(hold.colour, Theme::DISABLED);
    let at = hold.over.centre();
    let screen = bench.unit.screen().unwrap();
    assert_eq!(touched(&screen, [at.x, at.y]), None);

    press_direct(&mut bench, "Newberg", DirectTouch::Line(0));
    let page = ink(&bench);
    assert_eq!(page.word("UBG").colour, Theme::CYAN);
    // 40 degrees true, where the variation is 15 to the east.
    for word in ["BRG:", "DIS:", "12.5 NM", "Oregon", "025\u{b0}"] {
        assert!(page.says(word), "{word}");
    }
    press_direct(&mut bench, COURSE, DirectTouch::Course);
    for digit in [2, 0, 4] {
        press(&mut bench, Touch::Digit(digit));
    }
    shows(&bench, "204\u{b0}", "ttlt");
    press(&mut bench, Touch::Enter);
    assert_eq!(ink(&bench).word("204\u{b0}").colour, Theme::CYAN);
    press_direct(&mut bench, "Activate", DirectTouch::Activate);
    let PageView::Planning(PlanPageView::List(_)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
}

// Fig. 5-1 and 5-8.
#[test]
fn what_cannot_be_done_yet_is_grey() {
    let bench = opened(planning());
    let empty = ink(&bench);
    assert!(empty.says(DirectView::EMPTY));
    let remove = LeftKey::RemoveDirect { works: false }.as_str();
    for word in ["Activate", "Hold", COURSE, remove] {
        let shown = empty.word(word);
        assert_eq!(shown.colour, Theme::DISABLED, "{word}");
        let at = shown.over.centre();
        let screen = bench.unit.screen().unwrap();
        assert_eq!(touched(&screen, [at.x, at.y]), None, "{word}");
    }

    let mut bench = planning();
    let mut plan = bench.inputs.plan.unwrap();
    plan.direct = Some(waypoint("KMTH", WaypointKind::Airport));
    plan.active = None;
    bench.inputs.plan = Some(plan);
    bench.wait(0.25);
    let mut bench = opened(bench);
    assert!(ink(&bench).says("KMTH"));
    press_direct(&mut bench, remove, DirectTouch::Remove);
}

// Fig. 5-6.
#[test]
fn a_nearest_airport_is_chosen_with_the_finger() {
    let mut bench = opened(planning());
    press_direct(&mut bench, "NRST APT", DirectTouch::Tab(DirectTab::Nearest));
    assert!(ink(&bench).says("12.5 NM"));
    press(&mut bench, Touch::Down);
    press_direct(&mut bench, "K02S", DirectTouch::Line(1));
    assert_eq!(ink(&bench).word("K02S").colour, Theme::CYAN);
}
