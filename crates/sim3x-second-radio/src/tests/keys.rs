use super::*;

// RKN-001, RKN-002
#[test]
fn every_key_of_the_front_does_something_of_its_own() {
    let after = |key| {
        let mut bench = Bench::new();
        assert_eq!(bench.press(key), Ok(()), "{key:?}");
        bench
    };
    let home = Bench::new();
    assert_eq!(after(Key::UpperSoft).searches(), Some(Band::Com));
    let lower = after(Key::LowerSoft).nav_view().lower;
    assert!(matches!(lower, Lower::Volume(_)), "{lower:?}");
    assert_eq!(after(Key::Transfer).com(), [121_900, 119_100]);
    assert!(matches!(after(Key::Menu).page(), Some(PageView::Menu(_))));
    let com = |bench: Bench| bench.radio.state().unwrap().com;
    assert!(com(after(Key::Monitor)).monitoring && !com(home).monitoring);
    assert!(com(after(Key::SmallKnob)).squelch_open && !com(home).squelch_open);
    assert_eq!(after(Key::DoubleKnob).double(), ["Freq", "", "Push COM"]);
}

// RKN-002
#[test]
fn the_transfer_key_exchanges_the_radio_in_use_only() {
    let mut bench = Bench::new();
    bench.press(Key::Transfer).unwrap();
    assert_eq!(
        (bench.com(), bench.nav()),
        ([121_900, 119_100], [117_400, 115_400])
    );
    bench.press(Key::DoubleKnob).unwrap();
    bench.press(Key::Transfer).unwrap();
    assert_eq!(
        (bench.com(), bench.nav()),
        ([121_900, 119_100], [115_400, 117_400])
    );
}

// RKN-003, RKN-004, RCM-026, RCM-027
#[test]
fn small_knob_and_transfer_key_tune_the_emergency_frequency_after_a_second_and_a_half() {
    for key in [Key::SmallKnob, Key::Transfer] {
        let mut bench = Bench::new();
        bench.act(Action::Down(key)).unwrap();
        bench.wait(1.25);
        assert_eq!(bench.com(), [119_100, 121_900], "{key:?}");
        bench.wait(STEP_S);
        assert_eq!(bench.com(), [121_500, 119_100], "{key:?}");
        bench.wait(10.0);
        bench.act(Action::Up(key)).unwrap();
        assert_eq!(
            bench.com(),
            [121_500, 119_100],
            "once, and no more: {key:?}"
        );
        let state = bench.radio.state().unwrap();
        assert!(!state.com.squelch_open, "{key:?}");
    }
}

// RKN-005
#[test]
fn a_transfer_key_let_go_in_time_exchanges_when_it_is_let_go() {
    let mut bench = Bench::new();
    bench.act(Action::Down(Key::Transfer)).unwrap();
    bench.wait(1.25);
    assert_eq!(bench.com(), [119_100, 121_900]);
    bench.act(Action::Up(Key::Transfer)).unwrap();
    assert_eq!(bench.com(), [121_900, 119_100]);
    bench.wait(5.0);
    assert_eq!(bench.com(), [121_900, 119_100]);
}

// RKN-007, RKN-043, RKN-044, RKN-045
#[test]
fn the_names_beside_the_soft_keys_follow_what_is_in_use() {
    let mut bench = Bench::with(Function::Timer);
    assert_eq!(bench.names(), ["Find COM", "NAV VOL"]);
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(bench.names(), ["Reset", "Start"]);
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(bench.names(), ["Find NAV", "NAV VOL"]);
    bench.press(Key::Menu).unwrap();
    assert_eq!(bench.names(), ["Home", "Back"]);
}

/// Opens the menu and from it the list of messages.
fn at_messages() -> Bench {
    let mut bench = Bench::new();
    bench.press(Key::Menu).unwrap();
    bench.act(Action::Outer(2)).unwrap();
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(bench.page(), Some(PageView::Messages([None; MESSAGES])));
    bench
}

// RKN-008
#[test]
fn back_leads_to_the_page_before() {
    let mut bench = at_messages();
    bench.act(Action::Down(Key::DoubleKnob)).unwrap();
    bench.wait(1.5);
    assert_eq!(bench.searches(), Some(Band::Com));
    bench.act(Action::Up(Key::DoubleKnob)).unwrap();
    bench.press(Key::LowerSoft).unwrap();
    assert_eq!(bench.page(), Some(PageView::Messages([None; MESSAGES])));
    bench.press(Key::LowerSoft).unwrap();
    let Some(PageView::Menu(menu)) = bench.page() else {
        panic!("no menu");
    };
    assert_eq!(
        (menu.tab, menu.marked),
        (Tab::System, Some(MenuItem::Messages))
    );
    bench.press(Key::LowerSoft).unwrap();
    assert_eq!(bench.page(), None);
}

// RKN-009
#[test]
fn home_leads_to_the_frequencies_from_any_depth() {
    let mut bench = at_messages();
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(bench.page(), None);
    bench.press(Key::Menu).unwrap();
    let Some(PageView::Menu(menu)) = bench.page() else {
        panic!("no menu");
    };
    assert_eq!(menu.tab, Tab::Display, "the menu begins anew");
}

// RKN-006, RKN-025, RKN-034
#[test]
fn the_double_knob_held_opens_the_search_after_a_second_and_a_half() {
    let mut bench = Bench::new();
    bench.act(Action::Down(Key::DoubleKnob)).unwrap();
    assert_eq!(bench.double(), ["Hold for Find", "", ""]);
    bench.wait(1.25);
    assert_eq!(bench.page(), None);
    assert_eq!(bench.double(), ["Hold for Find", "", ""]);
    bench.wait(STEP_S);
    assert_eq!(bench.searches(), Some(Band::Com));
    assert_eq!(bench.double(), ["Category", "Freq", ""]);
    bench.act(Action::Up(Key::DoubleKnob)).unwrap();
    assert_eq!(bench.searches(), Some(Band::Com));
}

// RKN-033
#[test]
fn with_navigation_in_use_the_double_knob_held_searches_for_navigation() {
    let mut bench = Bench::new();
    bench.press(Key::DoubleKnob).unwrap();
    bench.act(Action::Down(Key::DoubleKnob)).unwrap();
    bench.wait(1.5);
    assert_eq!(bench.searches(), Some(Band::Nav));
    let mut bench = Bench::new();
    bench.press(Key::DoubleKnob).unwrap();
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(bench.searches(), Some(Band::Nav));
}

// RKN-024
#[test]
fn while_the_small_knob_is_held_the_bar_says_what_is_coming() {
    let mut bench = Bench::new();
    bench.press(Key::Menu).unwrap();
    assert_eq!(bench.small(), NOTHING);
    bench.act(Action::Down(Key::SmallKnob)).unwrap();
    assert_eq!(bench.small(), ["Hold for 121.50", "", ""]);
    bench.wait(1.25);
    assert_eq!(bench.small(), ["Hold for 121.50", "", ""]);
    bench.wait(STEP_S);
    assert_eq!(bench.small(), NOTHING);
}

/// The monitor key held, the upper soft key pushed and let go.
fn take_picture(bench: &mut Bench) -> Result<(), Refused> {
    bench.act(Action::Down(Key::Monitor)).unwrap();
    let taken = bench.press(Key::UpperSoft);
    bench.act(Action::Up(Key::Monitor)).unwrap();
    taken
}

// RKN-036, RKN-037
#[test]
fn a_picture_is_written_when_the_soft_key_is_let_go_and_a_camera_tells() {
    let mut bench = Bench::new();
    bench.inputs.has_card = true;
    bench.wait(STEP_S);
    bench.act(Action::Down(Key::Monitor)).unwrap();
    bench.act(Action::Down(Key::UpperSoft)).unwrap();
    assert_eq!(
        (bench.radio.pictures(), bench.view().bar.has_camera),
        (0, false)
    );
    bench.act(Action::Up(Key::UpperSoft)).unwrap();
    assert_eq!(
        (bench.radio.pictures(), bench.view().bar.has_camera),
        (1, true)
    );
    bench.act(Action::Up(Key::Monitor)).unwrap();
    assert_eq!(bench.page(), None, "the soft key opened nothing");
    assert!(!bench.radio.state().unwrap().com.monitoring);
    bench.wait(1.75);
    assert!(bench.view().bar.has_camera);
    bench.wait(STEP_S);
    assert!(!bench.view().bar.has_camera);
}

// RKN-038
#[test]
fn without_a_card_there_is_no_picture_and_no_camera() {
    let mut bench = Bench::new();
    assert_eq!(take_picture(&mut bench), Err(Refused::KeyInhibited));
    assert_eq!(
        (bench.radio.pictures(), bench.view().bar.has_camera),
        (0, false)
    );
    assert!(!bench.radio.state().unwrap().com.monitoring);
}

// RCM-041, RCM-042
#[test]
fn the_controls_of_a_failed_radio_for_speech_do_nothing_and_navigation_goes_on() {
    let mut bench = Bench::new();
    bench.inputs.com_failed = true;
    bench.wait(STEP_S);
    let before = bench.radio.memory();
    for action in [Action::Small(3), Action::Outer(1), Action::Inner(1)] {
        assert_eq!(bench.act(action), Err(Refused::UnitFailed), "{action:?}");
    }
    for key in [Key::Transfer, Key::Monitor, Key::SmallKnob] {
        assert_eq!(bench.press(key), Err(Refused::UnitFailed), "{key:?}");
    }
    bench.act(Action::Down(Key::SmallKnob)).unwrap();
    assert_eq!(bench.small(), SQUELCH);
    bench.wait(2.0);
    assert_eq!(bench.radio.memory(), before);
    bench.press(Key::DoubleKnob).unwrap();
    bench.press(Key::Transfer).unwrap();
    assert_eq!(bench.nav(), [115_400, 117_400]);
}
