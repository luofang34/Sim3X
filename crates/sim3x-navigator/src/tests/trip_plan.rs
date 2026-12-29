//! The planning of a trip (190-01004-03 Rev. P, sec. 14.4).

use sim3x_lines::{GroundSpeed, Height, Miles};

use super::plan::catalog::hold;
use super::plan::{REFUSED, place, plan, text};
use super::*;

/// Noon of the day of the tests, seconds.
const NOON_S: f64 = 20_812.5 * 86_400.0;
const HOUR_S: f64 = 3_600.0;

fn work(bench: &mut Bench, touch: UtilityTouch) -> Result<(), Refused> {
    bench.touch(Touch::Utility(touch))
}

fn trip(bench: &mut Bench, touch: TripPlanTouch) -> Result<(), Refused> {
    work(bench, UtilityTouch::TripPlan(touch))
}

fn when(bench: &mut Bench, touch: WhenTouch) -> Result<(), Refused> {
    work(bench, UtilityTouch::When(touch))
}

fn stretch(bench: &mut Bench, touch: StretchTouch) -> Result<(), Refused> {
    work(bench, UtilityTouch::Stretch(touch))
}

fn tell_time(bench: &mut Bench, utc_s: Option<f64>, ground_kt: Option<f64>) {
    bench.inputs.satellites.report = Some(PositionReport {
        utc: utc_s.and_then(|utc_s| Seconds::new(utc_s).ok()),
        ground_speed: ground_kt.and_then(|kt| GroundSpeed::new(kt).ok()),
        ..report()
    });
    bench.wait(STEP_S);
}

/// A unit on the page `key` at noon, with a plan of four airports.
fn on(mut bench: Bench, key: UtilityKey) -> Bench {
    bench.inputs.plan = Some(plan(&["KSLE", "KBKE", "KTWF", "KPUC"], Some(1)));
    tell_time(&mut bench, Some(NOON_S), None);
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    work(&mut bench, UtilityTouch::Key(key)).unwrap();
    bench
}

fn planning() -> Bench {
    on(Bench::new(), UtilityKey::TripPlan)
}

fn page(bench: &Bench) -> TripPlanShown {
    match bench.page() {
        PageView::Utilities(UtilitiesView::TripPlan(TripPlanView::Shown(page))) => page,
        page => panic!("{page:?}"),
    }
}

fn results(bench: &Bench) -> TripPlanResults {
    match bench.page() {
        PageView::Utilities(UtilitiesView::TripPlan(TripPlanView::Results(page))) => page,
        page => panic!("{page:?}"),
    }
}

/// The time and the day on the page.
fn departure(bench: &Bench) -> [String; 2] {
    let page = page(bench);
    [
        page.time.unwrap().to_string(),
        page.date.unwrap().to_string(),
    ]
}

fn enter_time(bench: &mut Bench, figures: &[u8]) {
    when(bench, WhenTouch::Time).unwrap();
    bench.digits(figures);
    bench.touch(Touch::Enter).unwrap();
}

fn enter_speed(bench: &mut Bench, figures: &[u8]) {
    trip(bench, TripPlanTouch::GroundSpeed).unwrap();
    bench.digits(figures);
    bench.touch(Touch::Enter).unwrap();
}

/// The sun of `day`, which rises there at 14:08 and sets after midnight, at 01:53 (fig. 14-21).
fn sun_of(day: Day) -> SunTimes {
    let begins_s = f64::from(day.since_1970()) * 86_400.0;
    let at = |hours: f64, minutes: f64| {
        Seconds::new(begins_s + hours * HOUR_S + minutes * 60.0).unwrap()
    };
    SunTimes {
        day,
        rises: at(14.0, 8.0),
        sets: at(25.0, 53.0),
    }
}

/// Answers what the unit asks of the stretch: it is so long, and so far to its end.
fn answer(bench: &mut Bench, [own_nm, total_nm]: [Option<f64>; 2]) {
    let day = bench.unit.trip_day();
    let facts = bench.unit.stretch().map(|stretch| StretchFacts {
        stretch,
        part: None,
        names: [text("KBKE"), text("KPUC")],
        waypoints: ["KBKE", "KPUC"].map(|ident| Some(place(ident, "").waypoint)),
        distance: own_nm.and_then(|nm| Miles::new(nm).ok()),
        total: total_nm.and_then(|nm| Miles::new(nm).ok()),
        track: Direction::new(107.0).ok(),
        safe: Height::new(16_700.0).ok(),
        sun: day.map(sun_of),
        beside: [None; 2],
    });
    bench.inputs.plan.as_mut().unwrap().stretch = facts;
    bench.wait(STEP_S);
}

fn compute(bench: &Bench) -> TripPlanResults {
    let mut bench = *bench;
    work(&mut bench, UtilityTouch::Compute).unwrap();
    results(&bench)
}

fn written(time: Option<ToTheMinute>) -> String {
    time.map_or_else(String::new, |time| time.to_string())
}

// Fig. 14-21: 241 miles at 135 knots, from 21:33 on.
#[test]
fn it_tells_how_long_a_trip_lasts_and_when_it_ends() {
    let mut bench = planning();
    bench.inputs.variation.deg = Some(10.0);
    enter_time(&mut bench, &[2, 1, 3, 3]);
    enter_speed(&mut bench, &[1, 3, 5]);
    answer(&mut bench, [Some(240.64); 2]);
    assert_eq!(bench.view().right, Right::ComputeData);
    work(&mut bench, UtilityTouch::Compute).unwrap();
    let shown = results(&bench);
    assert_eq!(shown.enroute_s.map(f64::round), Some(6_417.0), "1:46:57");
    assert_eq!(written(shown.arrives), "23:19 UTC");
    assert_eq!(shown.distance.map(Miles::get), Some(240.64));
    assert_eq!(shown.track.map(|track| track.direction.get()), Some(97.0));
    assert_eq!(shown.safe.map(Height::get), Some(16_700.0));
    assert_eq!(shown.sun.map(written), ["14:08 UTC", "01:53 UTC"]);
    assert_eq!(shown.stretch.unwrap().names, [text("KBKE"), text("KPUC")]);
    assert_eq!(bench.view().right, Right::EditData);
    work(&mut bench, UtilityTouch::Compute).unwrap();
    assert_eq!(departure(&bench), ["21:33 UTC", "25-DEC-26"]);
}

/// Along the plan that is flown the arrival counts from now, over the legs before the chosen one.
#[test]
fn along_the_plan_the_aircraft_has_departed_already() {
    let mut bench = planning();
    enter_time(&mut bench, &[2, 1, 3, 3]);
    enter_speed(&mut bench, &[1, 0, 0]);
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    answer(&mut bench, [Some(150.0), Some(250.0)]);
    let shown = compute(&bench);
    assert_eq!(shown.enroute_s, Some(1.5 * HOUR_S));
    assert_eq!(written(shown.arrives), "14:30 UTC");
    // A leg that was flown.
    answer(&mut bench, [None; 2]);
    let shown = compute(&bench);
    assert_eq!((shown.enroute_s, shown.arrives), (None, None));
    assert_eq!(shown.distance, None);
}

/// One that nobody flies begins at the departure, and with the legs before the chosen one.
#[test]
fn along_a_plan_of_the_catalogue_the_arrival_counts_from_the_departure() {
    let mut bench = planning();
    enter_time(&mut bench, &[2, 1, 3, 3]);
    enter_speed(&mut bench, &[1, 0, 0]);
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    hold(&mut bench, &["KB"], None);
    stretch(&mut bench, StretchTouch::Plan).unwrap();
    stretch(&mut bench, StretchTouch::Line(1)).unwrap();
    answer(&mut bench, [Some(150.0), Some(250.0)]);
    let shown = compute(&bench);
    assert_eq!(shown.enroute_s, Some(1.5 * HOUR_S));
    assert_eq!(written(shown.arrives), "00:03 UTC");
}

#[test]
fn what_cannot_be_worked_out_has_dashes() {
    let mut bench = planning();
    assert_eq!(page(&bench).ground_speed, None, "nobody has entered any");
    let has = |shown: TripPlanResults| {
        [
            shown.distance.is_some(),
            shown.enroute_s.is_some(),
            shown.arrives.is_some(),
            shown.sun[0].is_some(),
        ]
    };
    assert_eq!(has(compute(&bench)), [false; 4], "nothing is told");
    answer(&mut bench, [Some(100.0); 2]);
    assert_eq!(has(compute(&bench)), [true, false, false, true]);
    enter_speed(&mut bench, &[0]);
    assert_eq!(page(&bench).ground_speed, Some(0.0));
    assert_eq!(has(compute(&bench)), [true, false, false, true]);
    enter_speed(&mut bench, &[9, 0]);
    assert_eq!(has(compute(&bench)), [true; 4]);
    tell_time(&mut bench, None, None);
    assert_eq!(has(compute(&bench)), [true, true, false, false]);
    assert_eq!((page(&bench).time, page(&bench).date), (None, None));
    assert_eq!(when(&mut bench, WhenTouch::Time), REFUSED);
}

#[test]
fn it_departs_now_until_another_time_is_chosen() {
    let mut bench = planning();
    assert_eq!(departure(&bench), ["12:00 UTC", "25-DEC-26"]);
    tell_time(&mut bench, Some(NOON_S + 180.0), None);
    assert_eq!(departure(&bench), ["12:03 UTC", "25-DEC-26"]);
    when(&mut bench, WhenTouch::Time).unwrap();
    let PageView::Utilities(UtilitiesView::Time(time)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(time.of.titles()[1], "Departure Time");
    assert_eq!(time.of.names()[1], "Depart Time");
    bench.digits(&[1, 3, 0, 0]);
    bench.touch(Touch::Enter).unwrap();
    when(&mut bench, WhenTouch::Date).unwrap();
    let PageView::Utilities(UtilitiesView::Date(date)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(date.of.titles()[0], "Departure Date");
    assert_eq!(date.of.names()[0], "Depart Date");
    when(&mut bench, WhenTouch::Part(DatePart::Day)).unwrap();
    when(&mut bench, WhenTouch::Line(2)).unwrap();
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(departure(&bench), ["13:00 UTC", "26-DEC-26"]);
    // It stays while other pages are shown, and is not the arrival of the prediction.
    bench.touch(Touch::Back).unwrap();
    work(&mut bench, UtilityTouch::Key(UtilityKey::Prediction)).unwrap();
    let PageView::Utilities(UtilitiesView::Prediction(other)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(written(other.time), "12:03 UTC");
    bench.touch(Touch::Back).unwrap();
    work(&mut bench, UtilityTouch::Key(UtilityKey::TripPlan)).unwrap();
    assert_eq!(departure(&bench), ["13:00 UTC", "26-DEC-26"]);
}

/// 190-02327-03 Rev. H, "Trip Planning Modes": then the ground speed is no key.
#[test]
fn the_measured_ground_speed_takes_the_place_of_the_entered_one() {
    let mut bench = planning();
    enter_speed(&mut bench, &[9, 0]);
    trip(&mut bench, TripPlanTouch::Sensors).unwrap();
    let shown = page(&bench);
    assert_eq!((shown.uses_sensors, shown.ground_speed), (true, None));
    assert_eq!(trip(&mut bench, TripPlanTouch::GroundSpeed), REFUSED);
    tell_time(&mut bench, Some(NOON_S), Some(110.0));
    assert_eq!(page(&bench).ground_speed, Some(110.0));
    answer(&mut bench, [Some(55.0); 2]);
    let shown = compute(&bench);
    assert_eq!(shown.enroute_s, Some(0.5 * HOUR_S));
    when(&mut bench, WhenTouch::Time).unwrap();
    bench.touch(Touch::Back).unwrap();
    trip(&mut bench, TripPlanTouch::Sensors).unwrap();
    let shown = page(&bench);
    assert_eq!(
        (shown.uses_sensors, shown.ground_speed),
        (false, Some(90.0))
    );
}

// Fig. 14-20
#[test]
fn the_ground_speed_has_a_keypad_in_the_unit_of_the_crew() {
    let mut memory = memory();
    memory.settings.units.distance = DistanceUnit::Kilometres;
    let mut bench = on(Bench::of(memory, setup()), UtilityKey::TripPlan);
    trip(&mut bench, TripPlanTouch::GroundSpeed).unwrap();
    assert_eq!(bench.view().right, Right::Enter);
    assert_eq!(bench.view().left.back, Some(BackKey::Back));
    assert_eq!(bench.touch(Touch::Enter), REFUSED, "nothing is typed");
    bench.has_knobs_for_a_number();
    bench.digits(&[1, 8, 5]);
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    assert_eq!(bench.touch(Touch::Digit(0)), Err(Refused::ValueOutOfRange));
    assert_eq!(bench.touch(Touch::Point), REFUSED);
    bench.touch(Touch::Enter).unwrap();
    let shown = page(&bench).ground_speed.unwrap();
    assert!((shown - 185.0).abs() < 1e-9, "{shown}");
    answer(&mut bench, [Some(100.0); 2]);
    let lasts_s = compute(&bench).enroute_s.unwrap();
    assert!((lasts_s - 185.2 / 185.0 * HOUR_S).abs() < 1e-6, "{lasts_s}");
}

/// The sun is that of the day of the crew, and one of another day is not shown.
#[test]
fn the_sun_is_that_of_the_day_of_the_departure() {
    let mut memory = memory();
    memory.settings.time_format = TimeFormat::Local24;
    memory.settings.offset_min = 13 * 60;
    let mut bench = on(Bench::of(memory, setup()), UtilityKey::TripPlan);
    let tomorrow = Day::new(TODAY.since_1970() + 1);
    assert_eq!(bench.unit.trip_day(), Some(tomorrow), "it is 01:00 there");
    answer(&mut bench, [Some(100.0); 2]);
    let sun = compute(&bench).sun.map(written);
    assert_eq!(sun, ["03:08 LCL", "14:53 LCL"]);
    let known = bench.inputs.plan.as_mut().unwrap().stretch.as_mut();
    known.unwrap().sun = Some(sun_of(TODAY));
    bench.wait(STEP_S);
    assert_eq!(compute(&bench).sun, [None; 2]);
}

/// What is worked out for a trip alone is wanted only while one is planned.
#[test]
fn it_asks_for_the_ground_and_the_sun_on_its_own_page() {
    let mut bench = planning();
    let asks = |bench: &Bench| (bench.unit.plans_trip(), bench.unit.trip_day());
    assert_eq!(asks(&bench), (true, Some(TODAY)));
    work(&mut bench, UtilityTouch::Compute).unwrap();
    assert_eq!(asks(&bench), (true, Some(TODAY)));
    bench.touch(Touch::Back).unwrap();
    bench.touch(Touch::Back).unwrap();
    assert_eq!(asks(&bench), (false, None));
    let fuel = on(Bench::new(), UtilityKey::FuelPlan);
    assert!(fuel.unit.stretch().is_some());
    assert_eq!(asks(&fuel), (false, None));
}

/// Sec. 14.4.1 and 14.4.2. Each page has the stretch that was chosen on it.
#[test]
fn the_stretch_of_a_trip_is_not_that_of_the_fuel() {
    let mut bench = planning();
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    let mode = |bench: &Bench| page(bench).stretch.unwrap().mode;
    assert_eq!(mode(&bench), StretchMode::Plan);
    let first = PlanPart::Leg(PlanPoint {
        place: 1,
        ident: text("KBKE"),
    });
    answer(&mut bench, [Some(10.0); 2]);
    let known = bench.inputs.plan.as_mut().unwrap().stretch.as_mut();
    known.unwrap().beside = [None, Some(first)];
    bench.wait(STEP_S);
    assert_eq!(stretch(&mut bench, StretchTouch::Behind), REFUSED);
    work(&mut bench, UtilityTouch::Compute).unwrap();
    stretch(&mut bench, StretchTouch::Behind).unwrap();
    assert_eq!(bench.unit.stretch(), Some(Stretch::Plan(None, first)));
    bench.touch(Touch::Back).unwrap();
    stretch(&mut bench, StretchTouch::Leg).unwrap();
    stretch(&mut bench, StretchTouch::Line(0)).unwrap();
    assert_eq!(
        bench.unit.stretch(),
        Some(Stretch::Plan(None, PlanPart::Whole))
    );
    bench.touch(Touch::Back).unwrap();
    work(&mut bench, UtilityTouch::Key(UtilityKey::FuelPlan)).unwrap();
    let between = Stretch::Between([StretchEnd::Leg; 2]);
    assert_eq!(bench.unit.stretch(), Some(between));
    assert_eq!(trip(&mut bench, TripPlanTouch::Sensors), REFUSED);
}

#[test]
fn how_it_plans_does_not_outlast_the_power() {
    let mut bench = planning();
    enter_speed(&mut bench, &[9, 0]);
    enter_time(&mut bench, &[2, 1, 3, 3]);
    trip(&mut bench, TripPlanTouch::Sensors).unwrap();
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    bench.lose_supply();
    assert!(!bench.unit.plans_trip());
    bench.touch(Touch::Anywhere).unwrap();
    bench.touch(Touch::Continue).unwrap();
    bench.touch(Touch::Continue).unwrap();
    let bench = on(bench, UtilityKey::TripPlan);
    let shown = page(&bench);
    assert_eq!((shown.uses_sensors, shown.ground_speed), (false, None));
    assert_eq!(shown.stretch.unwrap().mode, StretchMode::Points);
    assert_eq!(departure(&bench), ["12:00 UTC", "25-DEC-26"]);
}
