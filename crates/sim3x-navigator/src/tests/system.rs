use sim3x_lines::GroundSpeed;

use super::*;

fn on(key: SystemKey) -> Bench {
    let mut bench = Bench::new();
    bench.touch(Touch::Home(HomeKey::System)).unwrap();
    bench.touch(Touch::System(key)).unwrap();
    bench
}

/// The page 'Setup' of a unit in an aircraft that has the plans of its display so.
fn set_up(takes_plans: Option<bool>) -> Bench {
    let setup = Setup {
        takes_plans,
        ..setup()
    };
    let mut bench = Bench::of(memory(), setup);
    bench.touch(Touch::Home(HomeKey::System)).unwrap();
    bench.touch(Touch::System(SystemKey::Setup)).unwrap();
    bench
}

fn lines(bench: &Bench) -> Vec<Line> {
    match bench.page() {
        PageView::Settings(view) => view.lines.into_iter().flatten().collect(),
        other => panic!("{other:?}"),
    }
}

// NSY-001, NHM-005
#[test]
fn the_system_page_has_its_keys_in_their_order() {
    let mut bench = Bench::new();
    bench.touch(Touch::Home(HomeKey::System)).unwrap();
    let names = |bench: &Bench| {
        let PageView::System(page) = bench.page() else {
            panic!("{:?}", bench.page());
        };
        page.rows
            .map(|row| row.map(|key| key.map_or("", SystemKey::as_str)))
    };
    let first = ["System Status", "GPS Status", "External LRUs", "Setup"];
    let second = ["Alerts", "User Fields", "Units", "Audio"];
    assert_eq!(names(&bench), [first, second]);
    bench.touch(Touch::Down).unwrap();
    assert_eq!(names(&bench), [second, ["Backlight", "", "", ""]]);
    for key in SystemKey::ALL {
        bench.touch(Touch::System(*key)).unwrap();
        bench.touch(Touch::Back).unwrap();
    }
    bench.touch(Touch::Back).unwrap();
    assert!(bench.is_home());
}

// NSY-003
#[test]
fn system_info_shows_the_numbers_and_versions_of_the_setup() {
    let mut bench = on(SystemKey::SystemStatus);
    bench.touch(Touch::Sub(SubKey::SystemInfo)).unwrap();
    let expected = [
        Line::Words("Serial Number", "12345"),
        Line::Words("System ID", "ABCDE"),
        Line::Words("Main Software Version", "6.73"),
        Line::Words("GPS / WAAS Software Version", "5.2"),
        Line::Words("COM", "2.1"),
        Line::Words("NAV", "6.0"),
    ];
    assert_eq!(lines(&bench), expected);
}

fn database(kind: DatabaseKind, cycle: &str) -> Database {
    Database {
        kind,
        name: Text::new("Name").unwrap(),
        cycle: Text::new(cycle).unwrap(),
        from: None,
        until: None,
    }
}

fn list(databases: &[Database]) -> Databases {
    core::array::from_fn(|place| databases.get(place).copied())
}

// NSY-004
#[test]
fn databases_are_listed_as_active_standby_and_conflicts() {
    let mut memory = memory();
    let kept = database(DatabaseKind::Navigation, "2612");
    memory.databases = list(&[kept]);
    let mut bench = Bench::of(memory, setup());
    bench.inputs.card = Some(Card::Readable(list(&[
        kept,
        database(DatabaseKind::Navigation, "2613"),
        database(DatabaseKind::Terrain, "13T1"),
    ])));
    bench.inputs.conflicts = list(&[database(DatabaseKind::Obstacles, "26B8")]);
    bench.wait(STEP_S);
    bench.touch(Touch::Home(HomeKey::System)).unwrap();
    bench.touch(Touch::System(SystemKey::SystemStatus)).unwrap();
    for (key, expected) in [
        (SubKey::ActiveDatabases, vec!["2612", "13T1"]),
        (SubKey::StandbyDatabases, vec!["2613"]),
        (SubKey::Conflicts, vec!["26B8"]),
    ] {
        bench.touch(Touch::Sub(key)).unwrap();
        let shown = lines(&bench).into_iter().map(|line| match line {
            Line::Database(line) => line.cycle.as_str().to_owned(),
            other => panic!("{other:?}"),
        });
        assert!(shown.eq(expected), "{key:?}");
        bench.touch(Touch::Back).unwrap();
    }
}

// NSY-005, NFL-001
#[test]
fn each_connected_unit_has_its_mark() {
    let mut setup = setup();
    setup.connected[0] = Some("Display");
    setup.connected[2] = Some("Second radio");
    let mut bench = Bench::of(memory(), setup);
    bench.inputs.answers[0] = true;
    bench.inputs.answers[1] = true;
    bench.wait(STEP_S);
    bench.touch(Touch::Home(HomeKey::System)).unwrap();
    bench
        .touch(Touch::System(SystemKey::ExternalUnits))
        .unwrap();
    let expected = [
        Line::Unit("Display", true),
        Line::Unit("Second radio", false),
    ];
    assert_eq!(lines(&bench), expected);
}

// NSY-008
#[test]
fn setup_has_a_key_for_the_plans_of_the_display_and_none_for_a_second_navigator() {
    let every = [
        "CDI",
        "Date / Time",
        "Nearest Airport",
        "COM / NAV",
        "External FPL XFILL",
        "Keyboard",
    ];
    for has_display in [true, false] {
        let mut bench = set_up(has_display.then_some(false));
        let mut names = Vec::new();
        loop {
            for line in lines(&bench) {
                let name = match line {
                    Line::Page(key) => key.as_str(),
                    Line::Next(_, name, _) | Line::Switch(_, name, _) => name,
                    other => panic!("{other:?}"),
                };
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            if bench.touch(Touch::Down).is_err() {
                break;
            }
        }
        let is_there = |name: &&str| has_display || *name != "External FPL XFILL";
        assert!(names.into_iter().eq(every.into_iter().filter(is_there)));
        let touched = bench.touch(Touch::Switch(Switch::TakesPlans));
        assert_eq!(touched.is_ok(), has_display);
    }
}

// Sec. 15.4.6.3
#[test]
fn the_plans_of_the_display_are_taken_as_the_aircraft_has_it_until_the_crew_chooses() {
    let key = Touch::Switch(Switch::TakesPlans);
    for new in [true, false] {
        let mut bench = set_up(Some(new));
        assert_eq!(bench.unit.takes_plans(), new);
        bench.touch(key).unwrap();
        assert_eq!(bench.unit.takes_plans(), !new);
        bench.lose_supply();
        assert_eq!(bench.unit.takes_plans(), !new, "it stays without power");
        for touch in [Touch::Anywhere, Touch::Continue, Touch::Continue] {
            bench.touch(touch).unwrap();
        }
        bench.touch(Touch::Home(HomeKey::System)).unwrap();
        bench.touch(Touch::System(SystemKey::Setup)).unwrap();
        bench.touch(key).unwrap();
        assert_eq!(bench.unit.takes_plans(), new);
        assert_eq!(bench.unit.memory().settings.takes_plans, Some(new));
    }
    let mut kept = memory();
    kept.settings.takes_plans = Some(true);
    let without = Setup {
        takes_plans: None,
        ..setup()
    };
    assert!(!Bench::of(kept, without).unit.takes_plans(), "from nobody");
}

fn status(bench: &Bench) -> GpsStatusView {
    match bench.page() {
        PageView::GpsStatus(view) => view,
        other => panic!("{other:?}"),
    }
}

// NGP-001, NGP-012 to NGP-014
#[test]
fn the_page_with_the_satellites_tells_the_solution_and_whether_corrections_are_used() {
    let mut bench = on(SystemKey::GpsStatus);
    assert_eq!(status(&bench).solution.as_str(), "3D Nav");
    bench.inputs.satellites.corrected_by = Some(Provider::Waas);
    bench.wait(STEP_S);
    assert_eq!(status(&bench).solution.as_str(), "3D Diff Nav");
    assert_eq!(bench.view().left.key.map(LeftKey::as_str), Some("SBAS"));
    bench.touch(Touch::Sub(SubKey::Providers)).unwrap();
    for in_view in [["WAAS", "EGNOS", "MSAS"], ["EGNOS", "MSAS", "GAGAN"]] {
        let names = lines(&bench).into_iter().map(|line| match line {
            Line::Switch(_, name, is_on) => (name, is_on),
            other => panic!("{other:?}"),
        });
        assert!(names.eq(in_view.map(|name| (name, true))));
        bench.touch(Touch::Drag(1)).unwrap();
    }
    let switch = |provider| Touch::Switch(Switch::Provider(provider));
    bench.touch(switch(Provider::Egnos)).unwrap();
    assert!(bench.unit.has_corrections());
    bench.touch(switch(Provider::Waas)).unwrap();
    assert!(!bench.unit.has_corrections());
    bench.touch(Touch::Back).unwrap();
    assert_eq!(status(&bench).solution, Solution::Plain);
    bench.inputs.satellites.are_too_few = true;
    bench.wait(8.0);
    assert_eq!(status(&bench).solution.as_str(), "Acquiring");
}

// NGP-001, NGP-022
#[test]
fn position_and_quality_are_dashes_without_a_solution() {
    let quality = Quality {
        uncertainty_nm: 0.01,
        dilution: Some(1.2),
        vertical_ft: 33.0,
        horizontal_ft: 20.0,
    };
    let mut bench = on(SystemKey::GpsStatus);
    bench.inputs.satellites.quality = Some(quality);
    bench.wait(STEP_S);
    let view = status(&bench);
    let written = view.position.unwrap().map(|angle| angle.to_string());
    assert_eq!(written, ["N40\u{b0}00.00'", "W075\u{b0}00.00'"]);
    assert_eq!(view.quality, Some(quality));
    bench.inputs.faults.satellites.is_silent = true;
    bench.wait(STEP_S);
    let view = status(&bench);
    assert_eq!((view.position, view.quality), (None, None));
    assert_eq!(view.satellites, [None; SATELLITES]);
}

// NSY-041
#[test]
fn a_position_is_written_in_the_form_that_is_chosen_and_never_with_sixty() {
    let forms = [
        "S39\u{b0}59.99'",
        "S40\u{b0}00.00'",
        "S39.9999\u{b0}",
        "S40.0000\u{b0}",
        "S39\u{b0}59'59\"",
        "S40\u{b0}00'00\"",
    ];
    let mut written = Vec::new();
    for format in [
        PositionFormat::Minutes,
        PositionFormat::Degrees,
        PositionFormat::Seconds,
    ] {
        for degrees in [-39.999_86, -39.999_99] {
            let mut memory = memory();
            memory.settings.units.position = format;
            let mut bench = Bench::of(memory, setup());
            bench.inputs.satellites.report = Some(PositionReport {
                latitude: Latitude::new(degrees).unwrap(),
                ..report()
            });
            bench.wait(STEP_S);
            bench.touch(Touch::Home(HomeKey::System)).unwrap();
            bench.touch(Touch::System(SystemKey::GpsStatus)).unwrap();
            written.push(status(&bench).position.unwrap()[0].to_string());
        }
    }
    assert_eq!(written, forms);
}

// NGP-003 to NGP-008
#[test]
fn each_state_of_a_satellite_has_its_bar() {
    let bars = [
        (Tracking::Searching, None),
        (Tracking::Collecting, Some(BarInk::Grey)),
        (Tracking::Excluded, Some(BarInk::Yellow)),
        (Tracking::Faulty, Some(BarInk::HatchedCyan)),
        (Tracking::Ready, Some(BarInk::Cyan)),
        (Tracking::Used, Some(BarInk::Green)),
    ];
    for (tracking, bar) in bars {
        assert_eq!(tracking.bar(), bar);
    }
}

// NGP-002, NGP-009
#[test]
fn the_sky_view_has_north_at_the_top_and_the_horizon_as_its_outer_circle() {
    let satellite = |azimuth, elevation| Satellite {
        number: 7,
        azimuth: Direction::new(azimuth).unwrap(),
        elevation,
        strength: 0.5,
        tracking: Tracking::Used,
        is_corrected: true,
    };
    for (azimuth, elevation, [right, up]) in [
        (0.0, 0.0, [0.0, 1.0]),
        (90.0, 0.0, [1.0, 0.0]),
        (180.0, 45.0, [0.0, -0.5]),
        (270.0, 45.0, [-0.5, 0.0]),
        (30.0, 0.0, [0.5, 0.866]),
        (123.0, 90.0, [0.0, 0.0]),
    ] {
        let place = satellite(azimuth, elevation).place().unwrap();
        let off = (place[0] - right).abs().max((place[1] - up).abs());
        assert!(off < 0.002, "{azimuth} {elevation} {place:?}");
    }
    assert_eq!(satellite(10.0, -1.0).place(), None);
    let mut bench = on(SystemKey::GpsStatus);
    bench.inputs.satellites.seen[3] = Some(satellite(10.0, 20.0));
    bench.wait(STEP_S);
    assert!(status(&bench).satellites[3].unwrap().is_corrected);
}

// NUN-025, NSY-033, NSY-034, NGP-022
#[test]
fn the_field_at_the_right_shows_what_was_chosen_for_it_or_dashes() {
    let mut bench = on(SystemKey::UserFields);
    let field = |bench: &Bench| bench.view().field.unwrap();
    assert_eq!(
        (field(&bench).field.as_str(), field(&bench).value),
        ("ETE", None)
    );
    assert_eq!(FieldData::ALL.len(), 30);
    bench.inputs.satellites.report = Some(PositionReport {
        ground_speed: GroundSpeed::new(120.0).ok(),
        utc: Seconds::new(3_661.0).ok(),
        ..report()
    });
    bench.wait(STEP_S);
    let place = |data| FieldData::ALL.iter().position(|one| *one == data).unwrap();
    bench.touch(Touch::Field).unwrap();
    bench
        .touch(Touch::Choice(place(FieldData::GroundSpeed)))
        .unwrap();
    let speed = GroundSpeed::new(120.0).ok().map(FieldValue::Speed);
    assert_eq!(field(&bench).value, speed);
    bench.touch(Touch::Field).unwrap();
    bench.touch(Touch::Choice(place(FieldData::Time))).unwrap();
    let Some(FieldValue::Time(time)) = field(&bench).value else {
        panic!("{:?}", field(&bench));
    };
    assert_eq!(time.to_string(), "01:01:01 UTC");
    bench.inputs.faults.satellites.is_silent = true;
    bench.wait(STEP_S);
    assert_eq!(field(&bench).value, None);
    bench.touch(Touch::Field).unwrap();
    bench.touch(Touch::Choice(place(FieldData::Off))).unwrap();
    assert_eq!(bench.view().field, None);
    assert_eq!(lines(&bench), [Line::Restore]);
    let restore = Touch::Switch(Switch::UsualField);
    bench.touch(restore).unwrap();
    assert_eq!(field(&bench).field, Field::default());
    bench.touch(Touch::Back).unwrap();
    assert_eq!(bench.touch(restore), Err(Refused::KeyInhibited));
}

// NSY-035, NSY-036
#[test]
fn the_field_can_hold_a_function_or_the_way_to_a_page() {
    let mut bench = on(SystemKey::UserFields);
    let mut put = |tab, name: &str| {
        let setting = Setting::Field(FieldPlace::Side, tab);
        let place = setting.words().iter().position(|words| *words == name);
        bench.touch(Touch::Field).unwrap();
        bench.touch(Touch::Tab(tab)).unwrap();
        bench.touch(Touch::Choice(place.unwrap())).unwrap();
        bench
    };
    let held = put(FieldTab::Function, "OBS/Suspend").view().field.unwrap();
    assert_eq!(held.field, Field::Function(FieldFunction::Suspend));
    let mut lit = put(FieldTab::Page, "Backlight");
    lit.press(Key::Home).unwrap();
    lit.touch(Touch::Field).unwrap();
    assert!(matches!(lit.page(), PageView::Settings(_)));
    lit.touch(Touch::Back).unwrap();
    assert!(lit.is_home());
    let mut own = put(FieldTab::Page, "User FREQ");
    own.press(Key::Home).unwrap();
    own.touch(Touch::Field).unwrap();
    assert!(matches!(own.page(), PageView::Owns(_)));
    let mut plan = put(FieldTab::Page, "Flight Plan");
    plan.press(Key::Home).unwrap();
    plan.touch(Touch::Field).unwrap();
    let list = |page| matches!(page, PageView::Planning(PlanPageView::List(_)));
    assert!(list(plan.page()));
    let mut terrain = put(FieldTab::Page, "Terrain");
    terrain.press(Key::Home).unwrap();
    terrain.touch(Touch::Field).unwrap();
    assert!(matches!(
        terrain.page(),
        PageView::Hazards(HazardsView::Terrain(_))
    ));
}

// NSY-036
#[test]
fn a_field_leads_to_the_same_page_as_the_keys_do() {
    let utility = |key| {
        let key = Touch::Utility(UtilityTouch::Key(key));
        vec![Touch::Home(HomeKey::Utilities), key]
    };
    let procedure = |kind| {
        let key = Touch::Procedures(ProcedureTouch::Kind(kind));
        vec![Touch::Home(HomeKey::Procedures), key]
    };
    let airports = NearestKey::Waypoints(NearestList::Kind(WaypointKind::Airport));
    let airports = Touch::Nearest(NearestTouch::Menu(airports));
    let home = |key| vec![Touch::Home(key)];
    let pages = [
        (FieldPage::FlightPlan, home(HomeKey::FlightPlan)),
        (FieldPage::Map, home(HomeKey::Map)),
        (FieldPage::Nearest, home(HomeKey::Nearest)),
        (
            FieldPage::NearestAirport,
            vec![Touch::Home(HomeKey::Nearest), airports],
        ),
        (FieldPage::Procedures, home(HomeKey::Procedures)),
        (FieldPage::Approach, procedure(ProcedureKind::Approach)),
        (FieldPage::Arrival, procedure(ProcedureKind::Arrival)),
        (FieldPage::Departure, procedure(ProcedureKind::Departure)),
        (FieldPage::WaypointInfo, home(HomeKey::WaypointInfo)),
        (FieldPage::Utilities, home(HomeKey::Utilities)),
        (FieldPage::VerticalPlan, utility(UtilityKey::VerticalPlan)),
        (FieldPage::FuelPlan, utility(UtilityKey::FuelPlan)),
        (FieldPage::TripPlan, utility(UtilityKey::TripPlan)),
        (
            FieldPage::ScheduledMessages,
            utility(UtilityKey::ScheduledMessages),
        ),
    ];
    for (page, keys) in pages {
        let mut memory = memory();
        memory.settings.field = Field::Page(page);
        let mut by_keys = Bench::of(memory, setup());
        let mut by_field = by_keys;
        for key in keys {
            by_keys.touch(key).unwrap();
        }
        assert_eq!(by_field.touch(Touch::Field), Ok(()), "{page:?}");
        assert_eq!(by_field.page(), by_keys.page(), "{page:?}");
        by_field.touch(Touch::Back).unwrap();
        assert!(by_field.is_home(), "{page:?}");
    }
}
