use super::*;

/// A unit with everything that its installation may bring, at the page that is the `item` on
/// `tab`, both counted from zero.
fn at(tab: i32, item: i32) -> Bench {
    let setup = Setup {
        has_shortcuts: true,
        ..Setup::default()
    };
    open(Bench::of(kept(), setup), tab, item)
}

fn open(mut bench: Bench, tab: i32, item: i32) -> Bench {
    bench.press(Key::Menu).unwrap();
    bench.act(Action::Outer(tab)).unwrap();
    bench.act(Action::Inner(item)).unwrap();
    bench.press(Key::DoubleKnob).unwrap();
    bench
}

fn sheet(bench: &Bench) -> SheetView {
    match bench.page() {
        Some(PageView::Sheet(sheet)) => sheet,
        other => panic!("{other:?}"),
    }
}

/// What stands in the line that is `line`.
fn fact(bench: &Bench, line: Line) -> Option<Fact> {
    let lines = sheet(bench).lines;
    let mut lines = lines.into_iter().flatten();
    lines.find(|(one, _)| *one == line).unwrap().1
}

fn told(text: &str) -> Option<Fact> {
    Some(Fact::Told(Text::new(text).unwrap()))
}

// 190-02766-02, "Customize Pilot Settings"
#[test]
fn the_tabs_lead_to_their_pages_and_back() {
    let expected: [(i32, i32, &str); 6] = [
        (1, 1, "Softkey Settings"),
        (1, 2, "Units"),
        (2, 1, "Backlight"),
        (2, 2, "Database"),
        (2, 3, "System Info"),
        (2, 4, "COM Status"),
    ];
    for (tab, item, name) in expected {
        let mut bench = at(tab, item);
        assert_eq!(sheet(&bench).sheet.as_str(), name);
        assert_eq!(bench.names(), ["Home", "Back"]);
        bench.press(Key::LowerSoft).unwrap();
        assert!(matches!(bench.page(), Some(PageView::Menu(_))), "{name}");
    }
}

// 190-02766-02, "Customize Unit Settings"
#[test]
fn distances_are_given_in_the_unit_the_crew_has_chosen() {
    let mut bench = at(1, 2);
    bench.inputs.known = Some(KnownStation {
        channel: nav(117_400),
        distance: sim3x_lines::Miles::new(10.0).unwrap(),
    });
    bench.wait(STEP_S);
    for (clicks, name, sign, number) in [
        (0, "Nautical Miles", "NM", 10.0),
        (1, "Statute Miles", "sm", 11.507_794),
        (5, "Kilometers", "km", 18.52),
        (-1, "Statute Miles", "sm", 11.507_794),
    ] {
        bench.act(Action::Inner(clicks)).unwrap();
        assert_eq!(fact(&bench, Line::Distance), Some(Fact::Word(name)));
        let mut memory = bench.radio.memory();
        memory.vor_info = VorInfo::To;
        let mut seen = Bench::of(memory, Setup::default());
        seen.inputs = bench.inputs;
        seen.wait(STEP_S);
        let distance = seen.nav_view().distance.unwrap().value;
        assert_eq!(distance.unit.sign(), sign);
        assert!((distance.number - number).abs() < 1e-5, "{distance:?}");
    }
}

// 190-02766-02, "Assign Soft Key Shortcuts"
#[test]
fn the_soft_keys_do_what_the_crew_has_chosen() {
    let mut bench = at(1, 1);
    assert_eq!(fact(&bench, Line::TopKey), Some(Fact::Word("Find")));
    assert_eq!(fact(&bench, Line::BottomKey), Some(Fact::Word("NAV VOL")));
    bench.act(Action::Inner(1)).unwrap();
    bench.act(Action::Outer(1)).unwrap();
    assert_eq!(sheet(&bench).marked, Some(Line::BottomKey));
    bench.act(Action::Inner(-1)).unwrap();
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(bench.names(), ["NAV VOL", "Find COM"]);
    bench.press(Key::LowerSoft).unwrap();
    assert_eq!(bench.searches(), Some(Band::Com));
    bench.lose_supply(1.0);
    assert_eq!(bench.names(), ["NAV VOL", "Find COM"], "they are kept");
}

#[test]
fn a_soft_key_can_be_a_talk_key_or_do_nothing() {
    let mut bench = at(1, 1);
    bench.act(Action::Inner(2)).unwrap();
    bench.act(Action::Outer(1)).unwrap();
    bench.act(Action::Inner(9)).unwrap();
    bench.press(Key::UpperSoft).unwrap();
    assert_eq!(bench.names(), ["PTT", ""]);
    assert_eq!(bench.press(Key::LowerSoft), Err(Refused::KeyInhibited));
    let sends = |bench: &Bench| bench.radio.transmission().is_some();
    bench.act(Action::Down(Key::UpperSoft)).unwrap();
    bench.wait(STEP_S);
    assert!(sends(&bench));
    bench.wait(29.75);
    assert!(sends(&bench));
    bench.wait(STEP_S);
    assert!(!sends(&bench), "like any talk key that is held too long");
    bench.act(Action::Up(Key::UpperSoft)).unwrap();
    bench.wait(STEP_S);
    bench.act(Action::Down(Key::UpperSoft)).unwrap();
    bench.wait(STEP_S);
    assert!(sends(&bench));
    bench.act(Action::Up(Key::UpperSoft)).unwrap();
    bench.wait(STEP_S);
    assert!(!sends(&bench));
}

/// Older software has no such page.
#[test]
fn without_newer_software_the_page_for_the_soft_keys_is_not_there() {
    let bench = open(Bench::new(), 1, 1);
    assert_eq!(sheet(&bench).sheet, Sheet::Units);
}

// 190-02766-02, "Adjust Display Brightness"
#[test]
fn the_light_goes_by_the_cockpit_and_by_what_the_crew_has_moved_it() {
    let mut bench = at(2, 1);
    assert_eq!(bench.radio.light(), None, "nobody tells how light it is");
    assert_eq!(
        [Line::LightSource, Line::LightLevel].map(|line| fact(&bench, line)),
        [None; 2]
    );
    bench.inputs.cockpit_light = Some(0.5);
    bench.wait(STEP_S);
    assert_eq!(
        fact(&bench, Line::LightSource),
        Some(Fact::Word("Photocell"))
    );
    for (clicks, level) in [(0, 50), (10, 60), (99, 100), (-110, 5)] {
        bench.act(Action::Inner(clicks)).unwrap();
        assert_eq!(
            fact(&bench, Line::LightLevel),
            Some(Fact::Level(Percent::new(level)))
        );
        assert_eq!(bench.radio.light(), Some(f64::from(level) / 100.0));
    }
    let offset = Some(Fact::Offset(LightOffset::new(-50)));
    assert_eq!(fact(&bench, Line::LightOffset), offset);
    bench.inputs.is_fed = false;
    bench.wait(STEP_S);
    assert_eq!(bench.radio.light(), None);
    assert_eq!(bench.radio.memory().choices.light.get(), -50);
}

// 190-02766-02, "View Database Information"
#[test]
fn the_database_in_use_is_told_by_whoever_has_it() {
    let mut bench = at(2, 2);
    assert!(bench.radio.wants_edition());
    let lines = [Line::Cycle, Line::Region, Line::Effective, Line::Expires];
    assert_eq!(lines.map(|line| fact(&bench, line)), [None; 4]);
    let [cycle, region, effective, expires] =
        ["2611", "USA", "29-OCT-2026", "26-NOV-2026"].map(|text| Text::new(text).unwrap());
    bench.inputs.edition = Some(Edition {
        cycle,
        region,
        effective,
        expires,
    });
    bench.wait(STEP_S);
    let expected = ["2611", "USA", "29-OCT-2026", "26-NOV-2026"].map(told);
    assert_eq!(lines.map(|line| fact(&bench, line)), expected);
    bench.inputs.lacks_database = true;
    bench.wait(STEP_S);
    assert_eq!(lines.map(|line| fact(&bench, line)), [None; 4]);
    assert_eq!(bench.act(Action::Inner(1)), Err(Refused::KeyInhibited));
    bench.press(Key::LowerSoft).unwrap();
    assert!(!bench.radio.wants_edition());
}

// 190-02766-02, "View System Information" and "View COM Status"
#[test]
fn what_the_unit_has_no_number_for_stays_open() {
    let bench = at(2, 3);
    let missing = [Line::SerialNumber, Line::SystemId].map(|line| fact(&bench, line));
    assert_eq!(missing, [None; 2]);
    assert!(matches!(fact(&bench, Line::Version), Some(Fact::Word(_))));
    let bench = at(2, 4);
    assert_eq!(fact(&bench, Line::ReceiverNoise), None);
    assert_eq!(fact(&bench, Line::TransmitPower), Some(Fact::Watts(10)));
}

/// A unit whose first talk key is stuck.
fn stuck() -> Bench {
    let mut bench = Bench::new();
    bench.inputs.talk = [true, false];
    bench.wait(30.25);
    bench
}

// 190-02766-02, "Active Message Indication"
#[test]
fn the_lower_soft_key_blinks_for_a_new_message_and_stands_still_once_it_was_read() {
    let mut bench = stuck();
    assert_eq!(bench.names(), ["Find COM", "MSG"]);
    let blinks = |bench: &mut Bench| {
        [(); 8].map(|()| {
            bench.wait(STEP_S);
            bench.view().is_key_dark
        })
    };
    let seen = blinks(&mut bench);
    assert!(seen.contains(&true) && seen.contains(&false), "{seen:?}");
    bench.press(Key::LowerSoft).unwrap();
    assert!(matches!(bench.page(), Some(PageView::Messages(_))));
    assert_eq!(bench.names(), ["Home", "MSG"]);
    bench.press(Key::LowerSoft).unwrap();
    assert_eq!(bench.page(), None);
    assert_eq!(bench.names()[1], "MSG", "the key is still stuck");
    assert_eq!(blinks(&mut bench), [false; 8]);
    bench.inputs.talk = [false; 2];
    bench.wait(STEP_S);
    assert_eq!(bench.names()[1], "NAV VOL");
}

/// What a page or a function needs its keys for goes first.
#[test]
fn a_message_takes_no_key_that_is_in_use() {
    let mut bench = Bench::with(Function::Timer);
    bench.inputs.talk = [true, false];
    bench.wait(30.25);
    assert_eq!(bench.names()[1], "MSG");
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(bench.names(), ["Reset", "Start"]);
    bench.press(Key::Menu).unwrap();
    assert_eq!(bench.names(), ["Home", "Back"]);
}
