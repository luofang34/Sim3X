//! Density altitude, true airspeed and winds (190-01004-03 Rev. P, sec. 14.6).

use sim3x_lines::GroundSpeed;

use super::*;

fn work(bench: &mut Bench, touch: UtilityTouch) -> Result<(), Refused> {
    bench.touch(Touch::Utility(touch))
}

fn air(bench: &mut Bench, touch: AirTouch) -> Result<(), Refused> {
    work(bench, UtilityTouch::Air(touch))
}

/// What the figures have: 5,250 feet at 30.19 inches, which are 5,000 at 29.92, 125 knots, 9 degrees, and 130 knots over the ground to where
/// the nose points.
fn told(bench: &mut Bench) {
    bench.inputs.pressure_altitude = PressureAltitude::new(5_000.0).ok();
    bench.inputs.sensors = Sensors {
        static_c: Some(7.0),
        total_c: Some(9.0),
        indicated_kt: Some(125.0),
        altitude_ft: Some(5_250.0),
        setting_inhg: Some(30.19),
        ..Sensors::NONE
    };
    bench.inputs.heading = Direction::new(73.0).ok();
    // The variation is 11 degrees to the west.
    bench.inputs.variation_deg = Some(-11.0);
    let report = bench.inputs.satellites.report.as_mut().unwrap();
    report.track = Direction::new(62.0).ok();
    report.ground_speed = GroundSpeed::new(130.0).ok();
    bench.wait(STEP_S);
}

fn open(bench: &mut Bench) {
    bench.press(Key::Home).unwrap();
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    work(bench, UtilityTouch::Key(UtilityKey::AirData)).unwrap();
}

/// A unit that is told all that and stands on the page.
fn opened() -> Bench {
    let mut bench = Bench::new();
    told(&mut bench);
    open(&mut bench);
    bench
}

fn page(bench: &Bench) -> AirView {
    match bench.page() {
        PageView::Utilities(UtilitiesView::Air(page)) => page,
        other => panic!("{other:?}"),
    }
}

/// The name of each value, and it in hundredths.
fn values(bench: &Bench) -> Vec<(&'static str, Option<i64>)> {
    let values = page(bench).values.into_iter().flatten();
    values
        .map(|(input, value)| {
            let value = value.map(|value| (value * 100.0).round() as i64);
            (input.as_str(), value)
        })
        .collect()
}

fn results(bench: &mut Bench) -> AirResultsView {
    work(bench, UtilityTouch::Compute).unwrap();
    match bench.page() {
        PageView::Utilities(UtilitiesView::AirResults(page)) => page,
        other => panic!("{other:?}"),
    }
}

/// The airspeed, from where the wind blows, how strong it is and how much of it is against the
/// nose, as whole numbers.
fn whole(page: &AirResultsView) -> [Option<i64>; 4] {
    let round = |value: f64| value.round() as i64;
    let wind = page
        .wind
        .map(|(from, knots)| [from.direction.get(), knots].map(round));
    [
        page.true_kt.map(round),
        wind.map(|[from, _]| from),
        wind.map(|[_, knots]| knots),
        page.head_kt.map(round),
    ]
}

/// Fig. 14-40. The temperature of the figures is known to half a degree only, which is 60 feet.
fn is_as_dense_as_in_the_figure(page: &AirResultsView, within_ft: f64) {
    let density_ft = page.density_ft.unwrap();
    assert!((density_ft - 5_179.0).abs() < within_ft, "{density_ft}");
}

/// Enters a value, whose figures may have a point between them.
fn enter(bench: &mut Bench, input: AirInput, figures: &str) -> Result<(), Refused> {
    air(bench, AirTouch::Input(input)).unwrap();
    for sign in figures.chars() {
        let touch = match sign {
            '-' => Touch::OtherSide,
            '.' => Touch::Point,
            digit => Touch::Digit(digit.to_digit(10).unwrap() as u8),
        };
        bench.touch(touch)?;
    }
    bench.touch(Touch::Enter)
}

// Fig. 14-37 and 14-40
#[test]
fn it_works_out_the_air_and_the_wind_from_what_it_is_told() {
    let mut bench = opened();
    assert!(page(&bench).uses_sensors);
    assert_eq!(
        values(&bench),
        [
            ("Pressure ALT", Some(500_000)),
            ("CAS", Some(12_500)),
            ("TAT", Some(900)),
            ("TRK", Some(7_300)),
            ("HDG", Some(7_300)),
            ("Ground Speed", Some(13_000)),
        ]
    );
    assert_eq!(bench.view().right, Right::ComputeData);
    let shown = results(&mut bench);
    is_as_dense_as_in_the_figure(&shown, 1.0);
    assert_eq!(whole(&shown), [135, 73, 5, 5].map(Some));
    assert_eq!(shown.along(), "Head Wind Component");
    assert_eq!(bench.view().right, Right::EditData);
    // The aircraft flies on.
    bench.inputs.sensors.indicated_kt = Some(110.0);
    bench.wait(STEP_S);
    work(&mut bench, UtilityTouch::Compute).unwrap();
    let shown = results(&mut bench);
    assert_eq!(shown.along(), "Tail Wind Component");
    assert_eq!(shown.head_kt.map(|knots| knots.round() as i64), Some(-11));
    // None that is written as no wind comes from behind.
    let still = AirResultsView {
        head_kt: Some(-0.3),
        ..shown
    };
    assert_eq!(still.along(), "Head Wind Component");
    bench.touch(Touch::Back).unwrap();
    assert!(page(&bench).uses_sensors);
}

// Fig. 14-39
#[test]
fn the_crew_enters_other_values_once_the_sensors_are_off() {
    let mut bench = opened();
    let altitude = AirTouch::Input(AirInput::IndicatedAltitude);
    assert_eq!(air(&mut bench, altitude), Err(Refused::KeyInhibited));
    air(&mut bench, AirTouch::Sensors).unwrap();
    assert!(!page(&bench).uses_sensors);
    let begun = [
        ("Indicated ALT", Some(525_000)),
        ("BARO", Some(3_019)),
        ("CAS", Some(12_500)),
        ("TAT", Some(900)),
        ("TRK", Some(7_300)),
        ("HDG", Some(7_300)),
        ("Ground Speed", Some(13_000)),
    ];
    assert_eq!(values(&bench), begun);
    let told = AirTouch::Input(AirInput::PressureAltitude);
    assert_eq!(air(&mut bench, told), Err(Refused::KeyInhibited));
    // What it is told does not matter now.
    bench.inputs.sensors = Sensors::NONE;
    bench.inputs.pressure_altitude = None;
    bench.wait(STEP_S);
    assert_eq!(values(&bench), begun);
    for (input, figures) in [
        (AirInput::IndicatedAltitude, "5000"),
        (AirInput::Setting, "29.92"),
        (AirInput::Heading, "360"),
        (AirInput::Track, "0"),
    ] {
        enter(&mut bench, input, figures).unwrap();
    }
    assert_eq!(
        values(&bench)[..2],
        [("Indicated ALT", Some(500_000)), ("BARO", Some(2_992))]
    );
    let shown = results(&mut bench);
    assert_eq!(shown.true_kt.map(|knots| knots.round() as i64), Some(135));
    is_as_dense_as_in_the_figure(&shown, 2.0);
    let [_, from, knots, along] = whole(&shown);
    assert!(from == Some(0) || from == Some(360), "{from:?}");
    assert_eq!([knots, along], [Some(5); 2]);
    bench.touch(Touch::Back).unwrap();
    air(&mut bench, AirTouch::Sensors).unwrap();
    assert_eq!(values(&bench)[0], ("Pressure ALT", None));
}

// Fig. 14-41 to 14-47
#[test]
fn each_keypad_takes_what_its_value_can_be() {
    let mut bench = opened();
    air(&mut bench, AirTouch::Sensors).unwrap();
    enter(&mut bench, AirInput::IndicatedAltitude, "-120").unwrap();
    enter(&mut bench, AirInput::Temperature, "-15").unwrap();
    assert_eq!(values(&bench)[0].1, Some(-12_000));
    assert_eq!(values(&bench)[3].1, Some(-1_500));
    // The keypad begins with the sign that the value has.
    let input = AirInput::Temperature;
    air(&mut bench, AirTouch::Input(input)).unwrap();
    let PageView::Utilities(UtilitiesView::AirEntry(shown, entry, is_minus)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!((shown, entry.value(), is_minus), (input, Some(15.0), true));
    assert_eq!(bench.view().right, Right::Enter);
    assert_eq!(bench.view().left.back, Some(BackKey::Back));
    bench.touch(Touch::OtherSide).unwrap();
    bench.touch(Touch::Digit(1)).unwrap();
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    bench.touch(Touch::Digit(5)).unwrap();
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(values(&bench)[3].1, Some(1_500));
    let input = AirInput::IndicatedAltitude;
    air(&mut bench, AirTouch::Input(input)).unwrap();
    bench.digits(&[1, 2, 3, 4, 5]);
    let sixth = bench.touch(Touch::Digit(6));
    assert_eq!(sixth, Err(Refused::ValueOutOfRange));
    bench.touch(Touch::Back).unwrap();
    // The altitude is below zero already, and its key would lead it above.
    for (input, figures, refused) in [
        (
            AirInput::IndicatedAltitude,
            "3000",
            Refused::ValueOutOfRange,
        ),
        (
            AirInput::IndicatedAltitude,
            "123456",
            Refused::ValueOutOfRange,
        ),
        (AirInput::Setting, "2.99", Refused::ValueOutOfRange),
        (AirInput::Setting, "29.921", Refused::ValueOutOfRange),
        (AirInput::Setting, "299", Refused::ValueOutOfRange),
        (AirInput::Setting, "-", Refused::KeyInhibited),
        (AirInput::Airspeed, "1000", Refused::ValueOutOfRange),
        (AirInput::Airspeed, "-", Refused::KeyInhibited),
        (AirInput::Airspeed, "1.", Refused::KeyInhibited),
        (AirInput::Track, "361", Refused::ValueOutOfRange),
        (AirInput::Heading, "361", Refused::ValueOutOfRange),
    ] {
        let before = values(&bench);
        assert_eq!(enter(&mut bench, input, figures), Err(refused), "{figures}");
        bench.touch(Touch::Back).unwrap();
        assert_eq!(values(&bench), before);
    }
}

// Sec. 16.5
#[test]
fn it_takes_and_shows_them_in_the_units_of_the_crew() {
    let mut bench = opened();
    let units = &mut bench.unit.memory.settings.units;
    units.altitude = AltitudeUnit::Metres;
    units.distance = DistanceUnit::Kilometres;
    units.pressure = PressureUnit::Hectopascals;
    units.temperature = TemperatureUnit::Fahrenheit;
    units.angle = NavAngle::True;
    let shown = |bench: &Bench| -> Vec<Option<i64>> {
        let values = values(bench).into_iter();
        values
            .map(|(_, value)| value.map(|value| (value as f64 / 100.0).round() as i64))
            .collect()
    };
    air(&mut bench, AirTouch::Sensors).unwrap();
    let begun = [1_600, 1_022, 232, 48, 62, 62, 241].map(Some);
    assert_eq!(shown(&bench), begun);
    enter(&mut bench, AirInput::IndicatedAltitude, "1600").unwrap();
    enter(&mut bench, AirInput::Setting, "1022").unwrap();
    enter(&mut bench, AirInput::Airspeed, "232").unwrap();
    enter(&mut bench, AirInput::Temperature, "48").unwrap();
    enter(&mut bench, AirInput::GroundSpeed, "241").unwrap();
    assert_eq!(shown(&bench), begun);
    let page = results(&mut bench);
    is_as_dense_as_in_the_figure(&page, 60.0);
    assert!((page.true_kt.unwrap() - 135.0).abs() < 1.0, "{page:?}");
    let (from, _) = page.wind.unwrap();
    assert_eq!(from.from, NavAngle::True);
}

#[test]
fn what_nobody_tells_is_missing_only_in_what_follows_from_it() {
    let mut bench = opened();
    bench.inputs.heading = None;
    bench.wait(STEP_S);
    let shown = results(&mut bench);
    is_as_dense_as_in_the_figure(&shown, 1.0);
    assert_eq!(whole(&shown), [Some(135), None, None, None]);
    bench.inputs.sensors.total_c = None;
    bench.wait(STEP_S);
    work(&mut bench, UtilityTouch::Compute).unwrap();
    let shown = results(&mut bench);
    assert_eq!((shown.density_ft, whole(&shown)), (None, [None; 4]));
}

// Assumed: the page says nothing about it.
#[test]
fn what_was_entered_is_forgotten_without_power() {
    let mut bench = opened();
    air(&mut bench, AirTouch::Sensors).unwrap();
    enter(&mut bench, AirInput::Airspeed, "90").unwrap();
    bench.press(Key::Home).unwrap();
    open(&mut bench);
    assert_eq!(values(&bench)[2], ("CAS", Some(9_000)));
    let mut started = Bench::of(bench.unit.memory(), setup());
    told(&mut started);
    open(&mut started);
    assert!(page(&started).uses_sensors);
    assert_eq!(values(&started)[1], ("CAS", Some(12_500)));
}
