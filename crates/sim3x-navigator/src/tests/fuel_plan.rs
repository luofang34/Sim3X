//! The planning of the fuel (190-01004-03 Rev. P, sec. 14.5).

mod plans;
mod stretches;

use sim3x_lines::{GroundSpeed, Miles};

use super::plan::{REFUSED, place, plan, text};
use super::*;

/// US gallons in a pound of the fuel.
const POUND_GAL: f64 = 0.453_592_37 / 0.72 / 3.785_411_784;

fn work(bench: &mut Bench, touch: UtilityTouch) -> Result<(), Refused> {
    bench.touch(Touch::Utility(touch))
}

fn fuel(bench: &mut Bench, touch: FuelTouch) -> Result<(), Refused> {
    work(bench, UtilityTouch::Fuel(touch))
}

fn stretch(bench: &mut Bench, touch: StretchTouch) -> Result<(), Refused> {
    work(bench, UtilityTouch::Stretch(touch))
}

fn open(bench: &mut Bench) {
    bench.press(Key::Home).unwrap();
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    work(bench, UtilityTouch::Key(UtilityKey::FuelPlan)).unwrap();
}

/// A unit with a plan of four airports, on the page.
fn planning() -> Bench {
    let mut bench = Bench::new();
    bench.inputs.plan = Some(plan(&["KSLE", "KBKE", "KTWF", "KPUC"], Some(1)));
    bench.wait(STEP_S);
    open(&mut bench);
    bench
}

/// The same with pounds, as in the figures.
fn in_pounds() -> Bench {
    let mut memory = memory();
    memory.settings.units.fuel = FuelUnit::Pounds;
    let mut bench = Bench::of(memory, setup());
    open(&mut bench);
    bench
}

fn page(bench: &Bench) -> FuelShown {
    match bench.page() {
        PageView::Utilities(UtilitiesView::Fuel(FuelView::Shown(page))) => page,
        page => panic!("{page:?}"),
    }
}

fn chosen(bench: &Bench) -> StretchView {
    page(bench).stretch.unwrap()
}

fn results(bench: &Bench) -> FuelResultsView {
    match bench.page() {
        PageView::Utilities(UtilitiesView::Fuel(FuelView::Results(page))) => page,
        page => panic!("{page:?}"),
    }
}

fn enter(bench: &mut Bench, number: FuelNumber, figures: &str) -> Result<(), Refused> {
    fuel(bench, FuelTouch::Number(number)).unwrap();
    for sign in figures.chars() {
        bench.touch(match sign {
            '.' => Touch::Point,
            digit => Touch::Digit(digit.to_digit(10).unwrap() as u8),
        })?;
    }
    bench.touch(Touch::Enter)
}

/// Answers what the unit asks of the stretch: it is so long, and so far to its end.
fn answer(bench: &mut Bench, [own_nm, total_nm]: [Option<f64>; 2]) {
    let facts = bench.unit.stretch().map(|stretch| StretchFacts {
        stretch,
        part: match stretch {
            Stretch::Between(_) => None,
            Stretch::Plan(_, part) => Some(part),
        },
        names: [text("KBKE"), text("KPUC")],
        waypoints: ["KBKE", "KPUC"].map(|ident| Some(place(ident, "").waypoint)),
        distance: own_nm.and_then(|nm| Miles::new(nm).ok()),
        total: total_nm.and_then(|nm| Miles::new(nm).ok()),
        track: None,
        safe: None,
        sun: None,
        beside: [None; 2],
    });
    let plan = bench.inputs.plan.get_or_insert_with(|| plan(&[], None));
    plan.stretch = facts;
    bench.wait(STEP_S);
}

fn near(value: Option<f64>, expected: f64, within: f64) -> bool {
    value.is_some_and(|value| (value - expected).abs() < within)
}

// Fig. 14-28: 2,365 pounds, 500 in an hour, 120 knots and 444 miles.
#[test]
fn it_tells_what_a_flight_needs_and_what_is_left_of_it() {
    let mut bench = in_pounds();
    enter(&mut bench, FuelNumber::OnBoard, "2365").unwrap();
    enter(&mut bench, FuelNumber::Flow, "500").unwrap();
    enter(&mut bench, FuelNumber::GroundSpeed, "120").unwrap();
    answer(&mut bench, [Some(443.9), Some(443.9)]);
    assert_eq!(bench.view().right, Right::ComputeData);
    work(&mut bench, UtilityTouch::Compute).unwrap();
    let shown = results(&bench);
    assert!(near(shown.required, 1_849.6, 0.05), "{shown:?}");
    assert!(near(shown.left, 515.4, 0.2), "{shown:?}");
    assert!(near(shown.reserve_s, 3_711.0, 2.0), "{shown:?}");
    assert!(near(shown.range_nm, 567.5, 0.2), "{shown:?}");
    assert!(near(shown.efficiency_nm, 0.24, 1e-9), "{shown:?}");
    assert!(near(shown.endurance_s, 17_028.0, 2.0), "{shown:?}");
    assert_eq!(shown.stretch.unwrap().names, [text("KBKE"), text("KPUC")]);
    assert_eq!(bench.view().right, Right::EditData);
    work(&mut bench, UtilityTouch::Compute).unwrap();
    assert_eq!(chosen(&bench).mode, StretchMode::Points);
}

/// What the leg needs is its own, and what is left counts to its end over those before it
/// (190-02046-01 Rev. A, sec. 5.9, "Fuel Statistics").
#[test]
fn the_fuel_at_the_end_of_a_leg_counts_those_before_it() {
    let mut bench = in_pounds();
    enter(&mut bench, FuelNumber::OnBoard, "1000").unwrap();
    enter(&mut bench, FuelNumber::Flow, "100").unwrap();
    enter(&mut bench, FuelNumber::GroundSpeed, "100").unwrap();
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    answer(&mut bench, [Some(200.0), Some(300.0)]);
    work(&mut bench, UtilityTouch::Compute).unwrap();
    let shown = results(&bench);
    assert!(near(shown.required, 200.0, 1e-9), "{shown:?}");
    assert!(near(shown.left, 700.0, 0.1), "{shown:?}");
    assert!(near(shown.reserve_s, 7.0 * 3_600.0, 2.0), "{shown:?}");
    // Farther than the fuel lasts.
    answer(&mut bench, [Some(200.0), Some(1_100.0)]);
    let shown = results(&bench);
    assert!(near(shown.left, -100.0, 0.1), "{shown:?}");
    assert!(near(shown.reserve_s, -3_600.0, 2.0), "{shown:?}");
    // A leg that was flown.
    answer(&mut bench, [None; 2]);
    let shown = results(&bench);
    assert_eq!([shown.required, shown.left, shown.reserve_s], [None; 3]);
    assert!(near(shown.range_nm, 1_000.0, 0.1), "{shown:?}");
}

#[test]
fn what_cannot_be_worked_out_has_dashes() {
    let compute = |bench: &Bench| {
        let mut bench = *bench;
        work(&mut bench, UtilityTouch::Compute).unwrap();
        let shown = results(&bench);
        [
            shown.required,
            shown.left,
            shown.reserve_s,
            shown.range_nm,
            shown.efficiency_nm,
            shown.endurance_s,
        ]
        .map(|value| value.is_some())
    };
    let mut bench = in_pounds();
    answer(&mut bench, [Some(100.0); 2]);
    assert_eq!(page(&bench).numbers, [None; 3], "nobody has entered any");
    assert_eq!(compute(&bench), [false; 6]);
    enter(&mut bench, FuelNumber::OnBoard, "1000").unwrap();
    enter(&mut bench, FuelNumber::Flow, "100").unwrap();
    assert_eq!(compute(&bench), [false, false, false, false, false, true]);
    enter(&mut bench, FuelNumber::GroundSpeed, "100").unwrap();
    assert_eq!(compute(&bench), [true; 6]);
    enter(&mut bench, FuelNumber::GroundSpeed, "0").unwrap();
    assert_eq!(compute(&bench), [false, false, false, true, true, true]);
    enter(&mut bench, FuelNumber::GroundSpeed, "100").unwrap();
    enter(&mut bench, FuelNumber::Flow, "0").unwrap();
    assert_eq!(compute(&bench), [true, true, false, false, false, false]);
}

/// 190-02327-03 Rev. H, "Fuel Planning": the amount goes down by the flow, whatever page is shown.
#[test]
fn the_fuel_that_was_entered_goes_down_by_the_flow() {
    let mut bench = planning();
    enter(&mut bench, FuelNumber::OnBoard, "2").unwrap();
    bench.wait(10.0);
    assert_eq!(page(&bench).numbers[0], Some(2.0), "at no known flow");
    enter(&mut bench, FuelNumber::Flow, "36").unwrap();
    let before = page(&bench).numbers[0].unwrap();
    bench.touch(Touch::Back).unwrap();
    bench.wait(100.0);
    work(&mut bench, UtilityTouch::Key(UtilityKey::FuelPlan)).unwrap();
    let after = page(&bench).numbers[0].unwrap();
    assert!((before - after - 1.0).abs() < 1e-9, "{before} {after}");
    // It is the one of the start pages, and it goes on with the supply.
    let kept = bench.unit.memory().fuel.litres(FuelField::OnBoard).unwrap();
    assert!((kept / 3.785_411_784 - after).abs() < 1e-9);
    bench.lose_supply();
    let later = bench.unit.memory().fuel.litres(FuelField::OnBoard).unwrap();
    assert!((kept - later) / 3.785_411_784 < 0.02, "{kept} {later}");
    bench.wait(200.0);
    let last = bench.unit.memory().fuel.litres(FuelField::OnBoard);
    assert_eq!(last, Some(0.0), "never less than none");
}

/// 190-02327-03 Rev. H, "Fuel Planning": then no number is a key.
#[test]
fn the_sensors_take_the_place_of_what_was_entered() {
    let mut bench = in_pounds();
    enter(&mut bench, FuelNumber::OnBoard, "1000").unwrap();
    enter(&mut bench, FuelNumber::GroundSpeed, "90").unwrap();
    fuel(&mut bench, FuelTouch::Sensors).unwrap();
    assert!(page(&bench).uses_sensors);
    assert_eq!(page(&bench).numbers, [None; 3], "nothing is told");
    for number in FuelNumber::ALL {
        assert_eq!(fuel(&mut bench, FuelTouch::Number(number)), REFUSED);
    }
    bench.inputs.sensors.fuel_gal = Some(600.0 * POUND_GAL);
    bench.inputs.sensors.flow_gph = Some(360.0 * POUND_GAL);
    let report = bench.inputs.satellites.report.as_mut().unwrap();
    report.ground_speed = GroundSpeed::new(110.0).ok();
    bench.wait(10.0);
    let [on_board, flow, speed] = page(&bench).numbers;
    assert!(
        near(on_board, 600.0, 1e-9),
        "it is measured and not worked out"
    );
    assert!(near(flow, 360.0, 1e-9) && speed == Some(110.0));
    // What was entered stands there again, less what the engine has used since.
    fuel(&mut bench, FuelTouch::Sensors).unwrap();
    let [on_board, flow, speed] = page(&bench).numbers;
    assert!(near(on_board, 999.0, 1e-6), "{on_board:?}");
    assert_eq!([flow, speed.map(f64::round)], [None, Some(90.0)]);
}

// Fig. 14-30 to 14-32
#[test]
fn each_number_has_a_keypad_with_its_own_figures() {
    for (number, figures, is_taken, too_many) in [
        (FuelNumber::OnBoard, "26001", Some(26_001.0), "260011"),
        (FuelNumber::Flow, "500.5", Some(500.5), "500.55"),
        (FuelNumber::GroundSpeed, "140", Some(140.0), "1400"),
    ] {
        let mut bench = in_pounds();
        enter(&mut bench, number, figures).unwrap();
        let place = FuelNumber::ALL.iter().position(|other| *other == number);
        let shown = page(&bench).numbers[place.unwrap()];
        assert_eq!(shown.map(|value| (value * 10.0).round() / 10.0), is_taken);
        let refused = enter(&mut bench, number, too_many);
        assert_eq!(refused, Err(Refused::ValueOutOfRange));
        assert_eq!(bench.view().right, Right::Enter);
        bench.has_knobs_for_a_number();
        assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
        bench.touch(Touch::Back).unwrap();
        let has_point = number == FuelNumber::Flow;
        fuel(&mut bench, FuelTouch::Number(number)).unwrap();
        assert_eq!(bench.touch(Touch::Point).is_ok(), has_point, "{number:?}");
    }
}

/// The unit of the crew is that of the page, of the keypad and of what is worked out.
#[test]
fn the_numbers_are_in_the_units_of_the_crew() {
    let mut memory = memory();
    memory.settings.units.fuel = FuelUnit::Litres;
    memory.settings.units.distance = DistanceUnit::Kilometres;
    let mut bench = Bench::of(memory, setup());
    open(&mut bench);
    enter(&mut bench, FuelNumber::OnBoard, "200").unwrap();
    enter(&mut bench, FuelNumber::Flow, "50").unwrap();
    enter(&mut bench, FuelNumber::GroundSpeed, "185").unwrap();
    let [on_board, flow, ground_speed] = page(&bench).numbers;
    assert!(near(on_board, 200.0, 1e-9) && near(flow, 50.0, 1e-9));
    assert!(near(ground_speed, 185.0, 1e-9), "{ground_speed:?}");
    answer(&mut bench, [Some(100.0); 2]);
    work(&mut bench, UtilityTouch::Compute).unwrap();
    let shown = results(&bench);
    // 185.2 kilometres at 185 in an hour.
    assert!(
        near(shown.required, 50.0 * 185.2 / 185.0, 1e-9),
        "{shown:?}"
    );
    assert!(near(shown.endurance_s, 4.0 * 3_600.0, 1.0), "{shown:?}");
    assert!(near(shown.efficiency_nm, 185.0 / 1.852 / 50.0, 1e-9));
}

#[test]
fn how_it_plans_does_not_outlast_the_power() {
    let mut bench = planning();
    enter(&mut bench, FuelNumber::GroundSpeed, "120").unwrap();
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    fuel(&mut bench, FuelTouch::Sensors).unwrap();
    assert!(bench.unit.stretch().is_some());
    bench.lose_supply();
    assert_eq!(bench.unit.stretch(), None);
    bench.touch(Touch::Anywhere).unwrap();
    bench.touch(Touch::Continue).unwrap();
    bench.touch(Touch::Continue).unwrap();
    open(&mut bench);
    let shown = page(&bench);
    assert_eq!((shown.uses_sensors, shown.numbers), (false, [None; 3]));
    assert_eq!(chosen(&bench).mode, StretchMode::Points);
}
