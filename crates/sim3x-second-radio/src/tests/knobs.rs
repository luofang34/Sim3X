use super::*;

fn com_percent(bench: &Bench) -> f32 {
    (bench.radio.memory().com.volume.get() * 100.0).round()
}

// RKN-011
#[test]
fn the_small_knob_sets_the_volume_for_speech_between_nothing_and_all() {
    let mut bench = Bench::new();
    bench.act(Action::Small(3)).unwrap();
    assert_eq!(com_percent(&bench), 53.0);
    bench.act(Action::Small(-13)).unwrap();
    assert_eq!(com_percent(&bench), 40.0);
    for (clicks, end) in [(i32::MAX, 100.0), (i32::MIN, 0.0)] {
        bench.act(Action::Small(clicks)).unwrap();
        assert_eq!(com_percent(&bench), end);
    }
    assert_eq!(bench.radio.memory().nav.volume, kept().nav.volume);
}

// RKN-012
#[test]
fn volume_and_squelch_work_while_a_page_is_open() {
    let mut bench = Bench::new();
    bench.press(Key::Menu).unwrap();
    bench.act(Action::Small(10)).unwrap();
    bench.press(Key::SmallKnob).unwrap();
    let com = bench.radio.state().unwrap().com;
    assert_eq!((com_percent(&bench), com.squelch_open), (60.0, true));
}

// RKN-013, RKN-014, RCM-006, RNV-007
#[test]
fn the_outer_knob_tunes_the_large_figures_and_the_inner_one_the_small_ones() {
    let mut bench = Bench::new();
    bench.act(Action::Outer(2)).unwrap();
    bench.act(Action::Inner(3)).unwrap();
    assert_eq!(bench.com(), [119_100, 123_975]);
    bench.press(Key::DoubleKnob).unwrap();
    bench.act(Action::Outer(-3)).unwrap();
    bench.act(Action::Inner(-1)).unwrap();
    assert_eq!(bench.nav(), [117_400, 112_350]);
    assert_eq!(bench.com(), [119_100, 123_975]);
}

fn menu(bench: &Bench) -> MenuView {
    match bench.page() {
        Some(PageView::Menu(menu)) => menu,
        other => panic!("{other:?}"),
    }
}

// RKN-013, RKN-014, RKN-015, RKN-019
#[test]
fn in_the_menu_the_outer_knob_changes_the_tab_the_inner_one_the_item_and_a_push_selects_it() {
    let mut bench = Bench::new();
    bench.press(Key::Menu).unwrap();
    assert_eq!(bench.double(), ["Tab", "Item", ""]);
    assert_eq!(menu(&bench).marked, Some(MenuItem::VorInfo(VorInfo::Off)));
    bench.act(Action::Inner(1)).unwrap();
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(menu(&bench).vor_info, VorInfo::To);
    bench.act(Action::Inner(4)).unwrap();
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(menu(&bench).function, Function::Timer);
    assert_eq!(menu(&bench).vor_info, VorInfo::To);
    let tabs = [1, 1, 1, -1, -5].map(|clicks| {
        bench.act(Action::Outer(clicks)).unwrap();
        menu(&bench).tab.as_str()
    });
    assert_eq!(tabs, ["Setup", "System", "System", "Setup", "Display"]);
}

#[test]
fn the_needle_is_offered_only_where_the_setup_allows_it() {
    let offered = |has_cdi| {
        let setup = Setup {
            has_cdi,
            ..Setup::default()
        };
        let mut bench = Bench::of(kept(), setup);
        bench.press(Key::Menu).unwrap();
        menu(&bench).items.iter().any(|item| item.as_str() == "CDI")
    };
    assert_eq!([true, false].map(offered), [true, false]);
}

// RKN-021
#[test]
fn on_the_list_of_messages_the_bar_says_scroll() {
    let mut bench = Bench::new();
    bench.press(Key::Menu).unwrap();
    bench.act(Action::Outer(2)).unwrap();
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(bench.double(), ["Scroll", "", ""]);
}

// RKN-016, RKN-017, RKN-018, RKN-020, RKN-040
#[test]
fn the_bar_names_what_the_knobs_do() {
    let mut bench = Bench::new();
    assert_eq!(
        (bench.small(), bench.double()),
        (SQUELCH, ["Freq", "", "Push NAV"])
    );
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(
        (bench.small(), bench.double()),
        (SQUELCH, ["Freq", "", "Push COM"])
    );
    bench.press(Key::LowerSoft).unwrap();
    assert_eq!(bench.double(), ["NAV VOL", "", "Push ID"]);
    bench.press(Key::UpperSoft).unwrap();
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(
        (bench.small(), bench.double()),
        (NOTHING, ["Category", "Freq", ""])
    );
}

// RKN-026, RKN-027, RKN-030
#[test]
fn with_two_functions_the_push_goes_between_speech_and_navigation() {
    let mut bench = Bench::new();
    let seen = [(); 3].map(|()| {
        let bar = bench.view().bar;
        assert_eq!(bar.locator, None);
        let word = bench.double()[2];
        bench.press(Key::DoubleKnob).unwrap();
        word
    });
    assert_eq!(seen, ["Push NAV", "Push COM", "Push NAV"]);
}

// RKN-022, RKN-028, RKN-029, RKN-030, RKN-031, RKN-039
#[test]
fn with_three_functions_the_push_goes_round_and_the_bars_mark_the_one_in_use() {
    let timer = ["Timer Type", "Edit", "Push NAV"];
    let obs = ["OBS", "Adjust", "Push NAV"];
    for (function, next, own) in [
        (Function::Timer, "Push TMR", timer),
        (Function::Cdi, "Push CDI", obs),
    ] {
        let mut bench = Bench::with(function);
        let seen = [(); 4].map(|()| {
            let seen = (bench.view().bar.locator, bench.double());
            bench.press(Key::DoubleKnob).unwrap();
            seen
        });
        let com = (Some(Focus::Com), ["Freq", "", next]);
        let nav = (Some(Focus::Nav), ["Freq", "", "Push COM"]);
        assert_eq!(seen, [com, (Some(Focus::Function), own), nav, com]);
    }
}

// RKN-022, RKN-023, RKN-039
#[test]
fn the_needle_or_the_timer_has_the_frame_while_it_has_the_knob() {
    let mut bench = Bench::with(Function::Timer);
    let look = |bench: &Bench| match bench.nav_view().lower {
        Lower::Timer(timer) => timer.look,
        other => panic!("{other:?}"),
    };
    assert_eq!(look(&bench), Look::Plain);
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(look(&bench), Look::Framed);
    assert_eq!(bench.small(), NOTHING);
    let mut bench = Bench::with(Function::Cdi);
    bench.press(Key::DoubleKnob).unwrap();
    let Lower::Cdi(needle) = bench.nav_view().lower else {
        panic!("no needle");
    };
    assert_eq!(needle.look, Look::Framed);
    assert_eq!(bench.small(), SQUELCH);
}

// RKN-032
#[test]
fn back_gives_the_knob_to_speech() {
    let mut volume = Bench::new();
    volume.press(Key::DoubleKnob).unwrap();
    volume.press(Key::LowerSoft).unwrap();
    let mut course = Bench::with(Function::Cdi);
    course.press(Key::DoubleKnob).unwrap();
    for mut bench in [volume, course] {
        assert_eq!(bench.names()[1], "Back");
        bench.press(Key::LowerSoft).unwrap();
        assert_eq!(bench.view().com.standby.look, Look::Framed);
    }
}

// RKN-035
#[test]
fn navigation_gives_the_knob_back_after_thirty_seconds_without_a_touch() {
    let has_knob = |bench: &Bench| bench.view().com.standby.look == Look::Plain;
    let mut bench = Bench::new();
    bench.press(Key::DoubleKnob).unwrap();
    bench.wait(29.75);
    assert!(has_knob(&bench));
    bench.act(Action::Small(1)).unwrap();
    bench.wait(29.75);
    assert!(has_knob(&bench), "any touch counts");
    bench.wait(STEP_S);
    assert!(!has_knob(&bench));
}

#[test]
fn a_request_from_the_display_is_no_touch() {
    let mut bench = Bench::on_line();
    bench.press(Key::DoubleKnob).unwrap();
    bench.wait(29.0);
    let swap = sim3x_lines::NavRequest::Swap;
    let ask = sim3x_lines::RadioRequest::Nav(sim3x_lines::Radio::Second, swap);
    bench.act(Action::Ask(ask)).unwrap();
    bench.wait(1.0);
    assert_eq!(bench.view().com.standby.look, Look::Framed);
}
