use super::*;

const KEYS: [(Key, Message); 4] = [
    (Key::Home, Message::HomeStuck),
    (Key::DirectTo, Message::DirectToStuck),
    (Key::VolumeKnob, Message::VolumeKnobStuck),
    (Key::SmallKnob, Message::SmallKnobStuck),
];

// NUN-016, NUN-017
#[test]
fn home_held_for_half_a_second_opens_the_page_with_the_guidance() {
    let mut bench = Bench::new();
    bench.touch(Touch::Messages).unwrap();
    bench.down(Key::Home);
    bench.wait(0.25);
    assert!(matches!(bench.page(), PageView::Messages(_)));
    bench.wait(0.25);
    let is_there = |page| matches!(page, PageView::Guidance(GuidanceView::Shown(_)));
    assert!(is_there(bench.page()));
    bench.up(Key::Home).unwrap();
    assert!(is_there(bench.page()));
    bench.touch(Touch::Back).unwrap();
    assert!(bench.is_home());
}

// NUN-015
#[test]
fn a_brief_press_of_home_works_when_it_is_let_go() {
    let mut bench = Bench::new();
    bench.touch(Touch::Messages).unwrap();
    bench.down(Key::Home);
    assert!(!bench.is_home());
    bench.wait(0.25);
    bench.up(Key::Home).unwrap();
    assert!(bench.is_home());
}

// NFL-008, NFL-009, NFL-011, NFL-012, NFL-014, NMS-057 to NMS-060
#[test]
fn a_key_pressed_for_thirty_seconds_is_told_and_no_longer_when_it_is_let_go() {
    for (key, message) in KEYS {
        let mut bench = Bench::new();
        bench.down(key);
        bench.wait(29.75);
        assert_eq!(bench.messages(), [], "{key:?}");
        bench.wait(0.25);
        assert_eq!(bench.messages(), [message]);
        assert_eq!(bench.up(key), Ok(()), "it does nothing more");
        bench.wait(STEP_S);
        assert_eq!(bench.messages(), []);
    }
}

// NFL-010
#[test]
fn home_works_again_once_it_was_let_go() {
    let mut bench = Bench::new();
    bench.touch(Touch::Messages).unwrap();
    bench.down(Key::Home);
    bench.wait(40.0);
    bench.up(Key::Home).unwrap();
    assert!(!bench.is_home());
    bench.press(Key::Home).unwrap();
    assert!(bench.is_home());
}

#[test]
fn a_key_that_was_down_when_power_came_does_nothing_until_it_was_let_go() {
    let mut bench = Bench::new();
    bench.down(Key::Home);
    bench.lose_supply();
    for touch in [
        Touch::Anywhere,
        Touch::Continue,
        Touch::Continue,
        Touch::Messages,
    ] {
        bench.touch(touch).unwrap();
    }
    bench.wait(2.0);
    assert_eq!(bench.view().notice, None);
    bench.up(Key::Home).unwrap();
    assert!(matches!(bench.page(), PageView::Messages(_)));
    bench.press(Key::Home).unwrap();
    assert!(bench.is_home());
}

#[test]
fn a_key_that_went_down_just_before_power_came_counts_as_held_too() {
    let mut bench = Bench::new();
    bench.inputs.is_fed = false;
    bench.wait(STEP_S);
    let refused = bench.unit.act(Action::Down(Key::Home));
    assert_eq!(refused, Err(Refused::UnitSilent));
    bench.inputs.is_fed = true;
    bench.wait(STEP_S);
    for touch in [
        Touch::Anywhere,
        Touch::Continue,
        Touch::Continue,
        Touch::Messages,
    ] {
        bench.touch(touch).unwrap();
    }
    bench.up(Key::Home).unwrap();
    assert!(matches!(bench.page(), PageView::Messages(_)));
}

#[test]
fn a_second_message_that_a_key_is_down_does_not_begin_its_time_again() {
    let mut bench = Bench::new();
    bench.down(Key::DirectTo);
    bench.wait(20.0);
    bench.down(Key::DirectTo);
    bench.wait(10.0);
    assert_eq!(bench.messages(), [Message::DirectToStuck]);
}

// NUN-018
#[test]
fn the_key_for_a_direct_course_opens_its_page_when_it_is_let_go() {
    let mut bench = Bench::new();
    bench.down(Key::DirectTo);
    assert!(bench.is_home());
    bench.up(Key::DirectTo).unwrap();
    let PageView::Planning(PlanPageView::Direct(page)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(page.tab(), DirectTab::Waypoint);
    bench.press(Key::Home).unwrap();
    assert!(bench.is_home());
}
