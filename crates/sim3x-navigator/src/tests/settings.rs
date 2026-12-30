use sim3x_lines::ComSpacing;

use super::*;

const SETUP: SystemKey = SystemKey::Setup;

/// The units in their order (fig. 15-41 and 15-44).
const UNITS: [&str; 8] = [
    "Altitude/Vertical Speed",
    "Distance/Speed",
    "Fuel",
    "Magnetic Variation",
    "NAV Angle",
    "Position Format",
    "Pressure",
    "Temperature",
];

/// A unit on the page behind `key`, and behind `sub` on it.
fn on(key: SystemKey, sub: Option<SubKey>) -> Bench {
    let mut bench = Bench::new();
    bench.touch(Touch::Home(HomeKey::System)).unwrap();
    bench.touch(Touch::System(key)).unwrap();
    if let Some(sub) = sub {
        bench.touch(Touch::Sub(sub)).unwrap();
    }
    bench
}

fn settings(bench: &Bench) -> Settings {
    bench.unit.memory().settings
}

fn lines(bench: &Bench) -> Vec<Line> {
    match bench.page() {
        PageView::Settings(view) => view.lines.into_iter().flatten().collect(),
        other => panic!("{other:?}"),
    }
}

/// Every line of a list, however few are in view.
fn whole_list(bench: &mut Bench) -> Vec<Line> {
    while bench.touch(Touch::Up).is_ok() {}
    let mut all = lines(bench);
    while bench.touch(Touch::Down).is_ok() {
        all.extend(lines(bench).last());
    }
    all
}

fn choose(bench: &mut Bench, setting: Setting, place: usize) -> Result<(), Refused> {
    bench.touch(Touch::Setting(setting)).unwrap();
    bench.touch(Touch::Choice(place))
}

fn enter(bench: &mut Bench, amount: Amount, digits: &[u8]) -> Result<(), Refused> {
    bench.touch(Touch::Amount(amount)).unwrap();
    bench.digits(digits);
    bench.touch(Touch::Enter)
}

// NSY-009, NSY-014
#[test]
fn the_scale_of_the_course_indicator_is_chosen_from_four() {
    let mut bench = on(SETUP, Some(SubKey::Course));
    assert_eq!(settings(&bench).scale, CourseScale::Auto);
    let words = ["0.30 NM", "1.00 NM", "2.00 NM", "Auto"];
    assert_eq!(Setting::Scale.words(), words);
    choose(&mut bench, Setting::Scale, 0).unwrap();
    assert_eq!(settings(&bench).scale.widest_nm(), Some(0.3));
    let line = Line::Choice(Setting::Scale, "CDI Scale", "0.30 NM");
    assert_eq!(lines(&bench)[0], line);
    let widest = [Some(0.3), Some(1.0), Some(2.0), None];
    assert!(
        CourseScale::ALL
            .iter()
            .map(|scale| scale.widest_nm())
            .eq(widest)
    );
}

// Fig. 15-21.
#[test]
fn a_touch_changes_how_the_needle_comes_to_a_localizer() {
    let mut bench = on(SETUP, Some(SubKey::Course));
    let key = Switch::LocalizerCapture;
    for words in ["Auto Switch", "Manual", "Auto Switch"] {
        let line = Line::Next(key, "ILS CDI Capture", words);
        assert_eq!(lines(&bench)[1..], [line]);
        bench.touch(Touch::Switch(key)).unwrap();
    }
    assert_eq!(settings(&bench).localizer, LocalizerCapture::Manual);
}

// Fig. 15-22 and 15-26. In the figures of all the lists whose chosen value is neither the first nor
// the last, it stands in the middle.
#[test]
fn a_list_of_values_opens_round_the_one_that_holds() {
    let mut bench = on(SETUP, Some(SubKey::Course));
    let words = |bench: &Bench| match bench.view().page {
        PageView::Choice(page) => page
            .lines
            .map(|line| line.map_or("", |(_, words, _)| words)),
        page => panic!("{page:?}"),
    };
    let scale = Touch::Setting(Setting::Scale);
    bench.touch(scale).unwrap();
    assert_eq!(
        words(&bench),
        ["1.00 NM", "2.00 NM", "Auto", ""],
        "the last"
    );
    for place in [0, 1] {
        bench.touch(Touch::Choice(place)).unwrap();
        bench.touch(scale).unwrap();
        assert_eq!(words(&bench), ["0.30 NM", "1.00 NM", "2.00 NM", ""]);
    }
    bench.touch(Touch::Choice(2)).unwrap();
    bench.touch(scale).unwrap();
    assert_eq!(words(&bench), ["1.00 NM", "2.00 NM", "Auto", ""]);

    let mut bench = on(SETUP, Some(SubKey::NearestAirport));
    bench.touch(Touch::Setting(Setting::Surface)).unwrap();
    assert_eq!(words(&bench), ["Any", "Hard Only", "Hard / Soft", "Water"]);

    let mut bench = on(SystemKey::UserFields, None);
    let place = FieldData::ALL.iter().position(|it| *it == FieldData::Off);
    bench.touch(Touch::Field).unwrap();
    bench.touch(Touch::Choice(place.unwrap())).unwrap();
    bench.touch(Touch::Field).unwrap();
    assert!(words(&bench).contains(&FieldData::Off.as_str()));
    bench.touch(Touch::Tab(FieldTab::Page)).unwrap();
    assert_eq!(
        words(&bench)[0],
        FieldTab::Page.words()[0],
        "none of these holds"
    );
    bench.touch(Touch::Tab(FieldTab::Data)).unwrap();
    assert!(words(&bench).contains(&FieldData::Off.as_str()));
}

// NSY-037, NSY-038
#[test]
fn every_value_of_every_list_can_be_chosen_and_none_beyond() {
    let on_units = [
        Setting::Altitude,
        Setting::Distance,
        Setting::Fuel,
        Setting::NavAngle,
        Setting::Pressure,
        Setting::Temperature,
    ];
    let mut bench = on(SystemKey::Units, None);
    assert_eq!(whole_list(&mut bench).len(), 8);
    for setting in on_units {
        for (place, words) in setting.words().iter().enumerate() {
            choose(&mut bench, setting, place).unwrap();
            let shown = whole_list(&mut bench)
                .into_iter()
                .find_map(|line| match line {
                    Line::Choice(of, _, value) if of == setting => Some(value),
                    _ => None,
                });
            assert_eq!(shown, Some(*words));
            bench.touch(Touch::Setting(setting)).unwrap();
            let PageView::Choice(list) = bench.page() else {
                panic!("{:?}", bench.page());
            };
            let chosen = list.lines.into_iter().flatten().find(|line| line.2);
            assert!(place > 3 || chosen == Some((place, *words, true)));
            bench.touch(Touch::Back).unwrap();
        }
        let beyond = choose(&mut bench, setting, setting.words().len());
        assert_eq!(beyond, Err(Refused::KeyInhibited));
        bench.touch(Touch::Back).unwrap();
    }
    assert_eq!(settings(&bench).units.fuel, FuelUnit::Pounds);
}

// NUN-021, NUN-022, NSY-037
#[test]
fn a_list_of_settings_moves_and_stays_where_it_was_when_the_crew_comes_back() {
    let mut bench = on(SystemKey::Units, None);
    let keys = |bench: &Bench| match bench.view().right {
        Right::Scroll(keys) => [keys.up(), keys.down()],
        other => panic!("{other:?}"),
    };
    let first = |bench: &Bench| match lines(bench)[..] {
        [Line::Choice(_, name, _) | Line::Amount(_, name, ..), _, _] => name,
        ref other => panic!("{other:?}"),
    };
    assert_eq!((first(&bench), keys(&bench)), (UNITS[0], [false, true]));
    assert_eq!(bench.touch(Touch::Up), Err(Refused::KeyInhibited));
    bench.touch(Touch::Drag(3)).unwrap();
    assert_eq!((first(&bench), keys(&bench)), (UNITS[3], [true, true]));
    choose(&mut bench, Setting::NavAngle, 2).unwrap();
    assert_eq!(first(&bench), UNITS[3]);
    bench.touch(Touch::Amount(Amount::Variation)).unwrap();
    bench.touch(Touch::Back).unwrap();
    assert_eq!(first(&bench), UNITS[3]);
    bench.touch(Touch::Drag(9)).unwrap();
    assert_eq!((first(&bench), keys(&bench)), (UNITS[5], [true, false]));
    assert_eq!(bench.touch(Touch::Down), Err(Refused::KeyInhibited));
    let names = whole_list(&mut bench).into_iter().map(|line| match line {
        Line::Choice(_, name, _) | Line::Amount(_, name, ..) => name,
        other => panic!("{other:?}"),
    });
    assert!(names.eq(UNITS));
    // A page that is no list does not move.
    let mut bench = on(SystemKey::Audio, None);
    assert_eq!(bench.view().right, Right::Empty);
    assert_eq!(bench.touch(Touch::Drag(1)), Err(Refused::KeyInhibited));
}

// NSY-018 to NSY-020
#[test]
fn time_comes_from_the_satellites_and_is_written_as_chosen() {
    let mut bench = on(SETUP, Some(SubKey::DateTime));
    let written = |bench: &Bench| match lines(bench)[0] {
        Line::Clock(clock) => clock.map(|clock| format!("{} {clock}", clock.day)),
        other => panic!("{other:?}"),
    };
    assert_eq!(written(&bench), None, "no time was received");
    let noon = 20_812.0 * 86_400.0 + 12.0 * 3_600.0 + 125.0;
    bench.inputs.satellites.report = Some(PositionReport {
        utc: Seconds::new(noon).ok(),
        ..report()
    });
    bench.wait(STEP_S);
    assert_eq!(written(&bench).as_deref(), Some("25-DEC-26 12:02:05 UTC"));
    enter(&mut bench, Amount::LocalOffset, &[1, 2, 3, 0]).unwrap();
    assert_eq!(written(&bench).as_deref(), Some("25-DEC-26 12:02:05 UTC"));
    choose(&mut bench, Setting::TimeFormat, 0).unwrap();
    assert_eq!(written(&bench).as_deref(), Some("26-DEC-26 12:32:05 AM"));
    bench.touch(Touch::Amount(Amount::LocalOffset)).unwrap();
    bench.touch(Touch::OtherSide).unwrap();
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(settings(&bench).offset_min, -750);
    assert_eq!(written(&bench).as_deref(), Some("24-DEC-26 11:32:05 PM"));
    choose(&mut bench, Setting::TimeFormat, 1).unwrap();
    assert_eq!(written(&bench).as_deref(), Some("24-DEC-26 23:32:05 LCL"));
    for wrong in [[1, 4, 0, 1], [0, 1, 6, 0]] {
        let refused = enter(&mut bench, Amount::LocalOffset, &wrong);
        assert_eq!(refused, Err(Refused::ValueOutOfRange));
        bench.touch(Touch::Back).unwrap();
    }
    assert_eq!(settings(&bench).offset_min, -750);
    // Of a receiver that does not answer nothing is taken, whatever still stands on its line.
    bench.inputs.faults.satellites.is_silent = true;
    bench.wait(STEP_S);
    assert_eq!(written(&bench), None);
}

// NSY-021 to NSY-023
#[test]
fn the_nearest_airports_are_limited_by_surface_length_and_maker() {
    let mut bench = on(SETUP, Some(SubKey::NearestAirport));
    let all = settings(&bench).nearest;
    assert!(
        Surface::ALL
            .iter()
            .all(|surface| all.admits(*surface, 0, true))
    );
    let admitted = [
        [true, true, true],
        [true, false, false],
        [true, true, false],
        [false, false, true],
    ];
    for (place, expected) in admitted.into_iter().enumerate() {
        choose(&mut bench, Setting::Surface, place).unwrap();
        let limits = settings(&bench).nearest;
        let admits = Surface::ALL.iter().map(|one| limits.admits(*one, 0, true));
        assert!(admits.eq(expected), "{place}");
    }
    choose(&mut bench, Setting::Surface, 0).unwrap();
    enter(&mut bench, Amount::RunwayLength, &[2, 5, 0, 0]).unwrap();
    bench
        .touch(Touch::Switch(Switch::IncludeOwnAirports))
        .unwrap();
    let limits = settings(&bench).nearest;
    assert!(limits.admits(Surface::Soft, 2_500, false));
    assert!(!limits.admits(Surface::Soft, 2_499, false));
    assert!(!limits.admits(Surface::Soft, 2_500, true));
}

#[test]
fn a_length_in_metres_is_kept_in_feet_and_not_rounded_by_a_look() {
    let mut bench = on(SystemKey::Units, None);
    choose(&mut bench, Setting::Altitude, 1).unwrap();
    bench.press(Key::Home).unwrap();
    bench.touch(Touch::Home(HomeKey::System)).unwrap();
    bench.touch(Touch::System(SETUP)).unwrap();
    bench.touch(Touch::Sub(SubKey::NearestAirport)).unwrap();
    enter(&mut bench, Amount::RunwayLength, &[1, 0, 0, 0]).unwrap();
    assert_eq!(settings(&bench).nearest.length_ft, 3_281);
    enter(&mut bench, Amount::RunwayLength, &[]).unwrap();
    assert_eq!(settings(&bench).nearest.length_ft, 3_281);
}

// NSY-024, NCM-002
#[test]
fn the_page_for_the_radios_switches_spacing_and_names() {
    let mut bench = on(SETUP, Some(SubKey::Radios));
    assert!(bench.unit.looks_up().is_some());
    bench.touch(Touch::Switch(Switch::StationNames)).unwrap();
    assert_eq!(bench.unit.looks_up(), None);
    let next = |value| Line::Next(Switch::Spacing, "COM Channel Spacing", value);
    assert_eq!(lines(&bench)[0], next("25.0 kHz"));
    bench.touch(Touch::Switch(Switch::Spacing)).unwrap();
    assert_eq!(lines(&bench)[0], next("8.33 kHz"));
    assert_eq!(bench.unit.state().unwrap().com.spacing, ComSpacing::Narrow);
    bench.turn(Knob::Small, 1).unwrap();
    assert_eq!(bench.khz(Side::Com)[1], 124_855);
    bench.touch(Touch::Switch(Switch::Spacing)).unwrap();
    assert_eq!(bench.unit.state().unwrap().com.spacing, ComSpacing::Wide);
    assert_eq!(bench.khz(Side::Com)[1], 124_855);
}

// NSY-025, NSY-046, NSY-047
#[test]
fn the_keyboard_goes_through_three_kinds_and_a_sweep_changes_its_keys() {
    let mut bench = on(SETUP, None);
    let sets = [
        (
            Keyboard::Abc,
            vec![("A-M", 13), ("N-Z", 13), ("123", 10), ("123", 10)],
        ),
        (
            Keyboard::Qwerty,
            vec![("ABC", 26), ("123", 10), ("123", 10)],
        ),
    ];
    let names = |bench: &Bench| {
        let mut copy = *bench;
        copy.press(Key::Home).unwrap();
        for touch in [
            Touch::StandbyWindow,
            Touch::Find,
            Touch::FindBy(FindKey::User),
            Touch::AddOwn,
            Touch::OwnName,
        ] {
            copy.touch(touch).unwrap();
        }
        copy
    };
    let keys = |bench: &Bench| match bench.page() {
        PageView::OwnName(view) => view.keys,
        other => panic!("{other:?}"),
    };
    for (keyboard, expected) in sets {
        assert_eq!(settings(&bench).keyboard, keyboard);
        let mut copy = names(&bench);
        for (name, count) in expected {
            let shown = keys(&copy);
            assert_eq!((shown.name, shown.keys.len()), (name, count));
            copy.touch(Touch::Sweep(1)).unwrap();
        }
        copy.touch(Touch::Sweep(i32::MIN)).unwrap();
        assert!(!keys(&copy).keys.contains('1'));
        bench.touch(Touch::Switch(Switch::Keyboard)).unwrap();
    }
    let mut copy = names(&bench);
    assert_eq!(keys(&copy).keys, "ABCDE");
    copy.touch(Touch::Sweep(3)).unwrap();
    assert_eq!(keys(&copy).keys, "DEFGH");
    copy.touch(Touch::Sweep(i32::MAX)).unwrap();
    assert_eq!(keys(&copy).keys, "56789");
    copy.touch(Touch::Sweep(-1)).unwrap();
    assert_eq!(keys(&copy).keys, "45678");
    bench.touch(Touch::Switch(Switch::Keyboard)).unwrap();
    assert_eq!(settings(&bench).keyboard, Keyboard::Abc);
}

// NSY-028 to NSY-032, NSY-048, NUN-020
#[test]
fn alerts_are_switched_one_by_one_and_have_a_distance_and_a_buffer() {
    let mut bench = on(SystemKey::Alerts, None);
    bench.touch(Touch::Switch(Switch::Arrival)).unwrap();
    bench.touch(Touch::Amount(Amount::Proximity)).unwrap();
    bench.digits(&[1, 2]);
    bench.touch(Touch::Point).unwrap();
    bench.digits(&[5]);
    bench.touch(Touch::Enter).unwrap();
    bench.touch(Touch::Sub(SubKey::AirspaceOptions)).unwrap();
    let names = lines(&bench).into_iter().filter_map(|line| match line {
        Line::Switch(_, name, _) => Some(name),
        _ => None,
    });
    assert!(names.eq([
        "Class B / TMA",
        "Class C / TCA",
        "Class D",
        "Restricted",
        "MOA (Military)",
        "Other",
    ]));
    let switch = Switch::Airspace(Airspace::Restricted);
    bench.touch(Touch::Switch(switch)).unwrap();
    enter(&mut bench, Amount::AltitudeBuffer, &[5, 0, 0]).unwrap();
    let alerts = settings(&bench).alerts;
    assert_eq!(
        (alerts.arrival, alerts.proximity_tenths, alerts.buffer_ft),
        (true, 125, 500)
    );
    let on = Airspace::ALL
        .iter()
        .filter(|one| alerts.has_airspace(**one));
    assert!(on.eq([&Airspace::Restricted]));
    assert_eq!(lines(&bench)[3], Line::Switch(switch, "Restricted", true));
}

// NSY-039, NMS-065, NMS-066
#[test]
fn the_variation_can_be_edited_only_when_it_is_the_crews_own() {
    let mut bench = on(SystemKey::Units, None);
    let key = Touch::Amount(Amount::Variation);
    assert_eq!(bench.touch(key), Err(Refused::KeyInhibited));
    choose(&mut bench, Setting::NavAngle, 1).unwrap();
    bench.wait(STEP_S);
    assert_eq!(bench.messages(), [Message::AngleTrue]);
    assert_eq!(bench.touch(key), Err(Refused::KeyInhibited));
    choose(&mut bench, Setting::NavAngle, 2).unwrap();
    bench.wait(STEP_S);
    assert_eq!(bench.messages(), [Message::AngleUser]);
    bench.touch(key).unwrap();
    bench.digits(&[1, 7, 9]);
    bench.touch(Touch::OtherSide).unwrap();
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(settings(&bench).units.variation, -179);
    let refused = enter(&mut bench, Amount::Variation, &[1, 8, 0]);
    assert_eq!(refused, Err(Refused::ValueOutOfRange));
    assert_eq!(settings(&bench).units.variation, -179);
}

// NSY-041
#[test]
fn a_grid_that_is_not_built_says_so_and_changes_nothing() {
    let mut bench = on(SystemKey::Units, None);
    for place in 0..3 {
        choose(&mut bench, Setting::Position, place).unwrap();
    }
    let before = settings(&bench);
    for place in 3..8 {
        let refused = choose(&mut bench, Setting::Position, place);
        assert_eq!(refused, Err(Refused::KeyInhibited));
        assert_eq!(bench.view().notice, Some(Notice::NotAvailable));
        bench.touch(Touch::Back).unwrap();
    }
    assert_eq!(settings(&bench), before);
}

// NSY-043
#[test]
fn the_click_is_set_in_percent_by_two_arrows() {
    let mut bench = on(SystemKey::Audio, None);
    for (is_up, end) in [(true, 100), (false, 0)] {
        while bench.touch(Touch::Arrow { is_up }).is_ok() {}
        assert_eq!(settings(&bench).click, end);
        let arrows = [end > 0, end < 100];
        let line = Line::Level("Click Volume", i16::from(end), arrows);
        assert_eq!(lines(&bench), [line]);
    }
}

// NPW-033, NPW-034
#[test]
fn settings_outlast_the_supply() {
    let mut bench = on(SystemKey::Backlight, None);
    bench.touch(Touch::Arrow { is_up: true }).unwrap();
    let before = bench.unit.memory();
    assert_ne!(before, memory());
    bench.lose_supply();
    assert_eq!(bench.unit.memory(), before);
}

#[test]
fn a_key_does_nothing_on_a_page_where_it_does_not_stand() {
    let mut bench = on(SystemKey::Audio, None);
    for touch in [
        Touch::System(SETUP),
        Touch::Sub(SubKey::Course),
        Touch::Setting(Setting::Fuel),
        Touch::Tab(FieldTab::Page),
        Touch::Choice(0),
        Touch::Switch(Switch::Arrival),
        Touch::Amount(Amount::Proximity),
        Touch::OtherSide,
        Touch::Sweep(1),
    ] {
        assert_eq!(bench.touch(touch), Err(Refused::KeyInhibited), "{touch:?}");
    }
    assert_eq!(bench.unit.memory(), memory());
}
