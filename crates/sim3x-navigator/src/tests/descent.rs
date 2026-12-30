//! The vertical calculator (190-01004-03 Rev. P, sec. 14.1).

mod phases;

use sim3x_lines::{GroundSpeed, Height};

use super::plan::guidance::leg;
use super::plan::{REFUSED, place, plan, text};
use super::*;

/// The airport at which the descent of the tests ends lies so high, feet.
const ELEVATION_FT: f64 = 880.0;

fn work(bench: &mut Bench, touch: DescentTouch) -> Result<(), Refused> {
    bench.touch(Touch::Utility(UtilityTouch::Descent(touch)))
}

/// The last waypoint of the plan, 30 miles ahead.
fn target() -> DescentTarget {
    DescentTarget {
        waypoint: place("KTOP", "").waypoint,
        elevation: Height::new(ELEVATION_FT).ok(),
        is_last: true,
        ahead_nm: Some(30.0),
        is_final: false,
    }
}

/// An aircraft at 5,000 feet that flies two miles in a minute along a plan of five airports, of
/// which it has the first behind it, with the page of the calculator open.
fn planning(target: DescentTarget) -> Bench {
    let mut bench = Bench::new();
    let idents = ["KAAA", "KBBB", "KCCC", "KDDD", "KTOP"];
    bench.inputs.plan = Some(plan(&idents, Some(1)));
    bench.inputs.leg = Some(leg());
    bench.inputs.sensors.altitude_ft = Some(5_000.0);
    fly(&mut bench, 120.0);
    aim(&mut bench, target);
    open(&mut bench);
    bench
}

fn fly(bench: &mut Bench, knots: f64) {
    let report = bench.inputs.satellites.report.as_mut().unwrap();
    report.ground_speed = GroundSpeed::new(knots).ok();
    bench.wait(STEP_S);
}

fn aim(bench: &mut Bench, target: DescentTarget) {
    bench.inputs.plan.as_mut().unwrap().descent = Some(target);
    bench.wait(STEP_S);
}

/// The aircraft is so high, and the waypoint so far ahead.
fn move_to(bench: &mut Bench, altitude_ft: f64, ahead_nm: f64) {
    bench.inputs.sensors.altitude_ft = Some(altitude_ft);
    let mut target = bench.inputs.plan.unwrap().descent.unwrap();
    target.ahead_nm = Some(ahead_nm);
    aim(bench, target);
}

fn open(bench: &mut Bench) {
    bench.press(Key::Home).unwrap();
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    let key = UtilityTouch::Key(UtilityKey::VerticalPlan);
    bench.touch(Touch::Utility(key)).unwrap();
}

fn page(bench: &Bench) -> DescentShown {
    match bench.page() {
        PageView::Utilities(UtilitiesView::Descent(DescentView::Shown(page))) => page,
        page => panic!("{page:?}"),
    }
}

/// The vertical speed that the aircraft needs, feet in a minute.
fn required(bench: &Bench) -> Option<i64> {
    page(bench).required_fpm.map(|fpm| fpm.round() as i64)
}

fn ahead(seconds: f64) -> DescentStatus {
    DescentStatus::Ahead(Seconds::new(seconds).unwrap())
}

/// The time until the descent begins, whole seconds.
fn to_top(bench: &Bench) -> Option<i64> {
    match page(bench).status {
        DescentStatus::Ahead(time) => Some(time.get().round() as i64),
        _ => None,
    }
}

fn enter(bench: &mut Bench, number: DescentNumber, figures: &str) -> Result<(), Refused> {
    work(bench, DescentTouch::Number(number)).unwrap();
    for sign in figures.chars() {
        bench.touch(match sign {
            '-' => Touch::OtherSide,
            '.' => Touch::Point,
            digit => Touch::Digit(digit.to_digit(10).unwrap() as u8),
        })?;
    }
    bench.touch(Touch::Enter)
}

fn of_menu(bench: &mut Bench, touch: DescentTouch) {
    work(bench, DescentTouch::Menu).unwrap();
    work(bench, touch).unwrap();
}

/// How far ahead the waypoint is where an aircraft at 5,000 feet has to begin after so many seconds.
fn before_top(seconds: f64) -> f64 {
    4.0 + 2.0 * (3_120.0 / 400.0 + seconds / 60.0)
}

// Fig. 14-5: the last waypoint of the plan, 1,000 feet above it, four miles before, at 400 feet in
// a minute.
#[test]
fn it_tells_when_the_descent_begins_and_how_fast_it_has_to_be() {
    let mut bench = planning(target());
    let shown = page(&bench);
    assert_eq!(shown.numbers, [1_000.0, 400.0, 4.0]);
    assert_eq!(shown.reference, AltitudeReference::Waypoint);
    assert_eq!(shown.side, OffsetSide::Before);
    assert_eq!(shown.target, Some(target().waypoint));
    // 26 miles take 13 minutes, and 3,120 feet 7.8 of them.
    assert_eq!(to_top(&bench), Some(312));
    assert_eq!(required(&bench), Some(-240));
    move_to(&mut bench, 5_000.0, 4.0 + 2.0 * 3_120.0 / 404.0);
    let shown = page(&bench);
    assert_eq!(shown.status, DescentStatus::Begun);
    assert_eq!(shown.status.words(), "Descend to target");
    assert_eq!(required(&bench), Some(-404));
    // From below it leads up, and no descent begins.
    move_to(&mut bench, 1_380.0, 9.0);
    assert_eq!(page(&bench).status, DescentStatus::Unknown);
    assert_eq!(required(&bench), Some(200));
    // Seconds before the end no speed would do.
    move_to(&mut bench, 2_880.0, 4.001);
    assert_eq!(required(&bench), Some(-20_000));
}

// Sec. 14.1.1, 14.1.3 and 14.1.4, fig. 14-6 to 14-8
#[test]
fn the_crew_types_the_three_numbers() {
    let mut bench = planning(target());
    for (number, figures, too_many) in [
        (DescentNumber::Altitude, "01700", "123456"),
        (DescentNumber::Rate, "0300", "12345"),
        (DescentNumber::Offset, "02", "123"),
    ] {
        assert_eq!(
            enter(&mut bench, number, too_many),
            Err(Refused::ValueOutOfRange)
        );
        bench.has_knobs_for_a_number();
        bench.touch(Touch::Back).unwrap();
        enter(&mut bench, number, figures).unwrap();
    }
    assert_eq!(page(&bench).numbers, [1_700.0, 300.0, 2.0]);
    // 28 miles, and 2,420 feet at 300 in a minute.
    assert_eq!(to_top(&bench), Some(840 - 484));
    enter(&mut bench, DescentNumber::Altitude, "-").unwrap();
    assert_eq!(page(&bench).numbers[0], -1_700.0);
    assert_eq!(to_top(&bench), None, "it has begun");
    enter(&mut bench, DescentNumber::Altitude, "-200").unwrap();
    assert_eq!(page(&bench).numbers[0], 200.0);
    // There is no sign where nothing can be below zero, and no point.
    for number in [DescentNumber::Rate, DescentNumber::Offset] {
        work(&mut bench, DescentTouch::Number(number)).unwrap();
        for touch in [Touch::OtherSide, Touch::Point] {
            assert_eq!(bench.touch(touch), REFUSED, "{number:?}, {touch:?}");
        }
        bench.touch(Touch::Back).unwrap();
    }
    assert_eq!(
        enter(&mut bench, DescentNumber::Rate, "0"),
        Err(Refused::ValueOutOfRange)
    );
    bench.touch(Touch::Erase).unwrap();
    assert_eq!(bench.touch(Touch::Enter), REFUSED);
}

#[test]
fn the_numbers_are_in_the_units_of_the_crew() {
    let mut memory = memory();
    memory.settings.units.altitude = AltitudeUnit::Metres;
    memory.settings.units.distance = DistanceUnit::Kilometres;
    let mut bench = planning(target());
    bench.unit.memory = memory;
    enter(&mut bench, DescentNumber::Altitude, "305").unwrap();
    enter(&mut bench, DescentNumber::Rate, "2.5").unwrap();
    enter(&mut bench, DescentNumber::Offset, "8").unwrap();
    let kept = bench.unit.memory().descent;
    assert!((kept.altitude_ft - 305.0 / 0.3048).abs() < 1e-9);
    assert!((kept.rate_fpm - 2.5 * 60.0 / 0.3048).abs() < 1e-9);
    assert!((kept.offset_nm - 8.0 / 1.852).abs() < 1e-9);
    let numbers = page(&bench).numbers.map(|number| (number * 10.0).round());
    assert_eq!(numbers, [3_050.0, 25.0, 80.0]);
    // Nothing that is only looked at changes.
    enter(&mut bench, DescentNumber::Rate, "").unwrap();
    assert!((bench.unit.memory().descent.rate_fpm - kept.rate_fpm).abs() < 1e-9);
}

// Sec. 14.1.2
#[test]
fn only_an_altitude_at_an_airport_is_counted_from_there() {
    let mut bench = planning(target());
    work(&mut bench, DescentTouch::Reference).unwrap();
    assert_eq!(page(&bench).reference, AltitudeReference::Sea);
    // 4,000 feet take ten minutes.
    assert_eq!(to_top(&bench), Some(180));
    work(&mut bench, DescentTouch::Reference).unwrap();
    assert_eq!(to_top(&bench), Some(312));
    let mut fix = target();
    fix.waypoint.kind = WaypointKind::Intersection;
    fix.elevation = None;
    aim(&mut bench, fix);
    let shown = page(&bench);
    assert_eq!(
        (shown.reference, shown.has_references),
        (AltitudeReference::Sea, false)
    );
    assert_eq!(to_top(&bench), Some(180));
    assert_eq!(work(&mut bench, DescentTouch::Reference), REFUSED);
    // An airport whose height nobody knows gives none.
    let elevation = None;
    aim(
        &mut bench,
        DescentTarget {
            elevation,
            ..target()
        },
    );
    assert_eq!((to_top(&bench), required(&bench)), (None, None));
}

// Sec. 14.1.5
#[test]
fn a_descent_ends_behind_a_waypoint_unless_that_is_the_last() {
    let is_last = false;
    let mut bench = planning(DescentTarget {
        is_last,
        ..target()
    });
    work(&mut bench, DescentTouch::Side).unwrap();
    let shown = page(&bench);
    assert_eq!((shown.side, shown.has_sides), (OffsetSide::After, true));
    // 34 miles instead of 26.
    assert_eq!(to_top(&bench), Some(312 + 240));
    move_to(&mut bench, 2_080.0, -2.0);
    assert_eq!(required(&bench), Some(-200), "it goes on behind it");
    move_to(&mut bench, 2_080.0, -4.0);
    assert_eq!(required(&bench), None, "and ends there");
    move_to(&mut bench, 5_000.0, 30.0);
    aim(&mut bench, target());
    let shown = page(&bench);
    assert_eq!((shown.side, shown.has_sides), (OffsetSide::Before, false));
    assert_eq!(to_top(&bench), Some(312));
    assert_eq!(work(&mut bench, DescentTouch::Side), REFUSED);
    move_to(&mut bench, 5_000.0, 4.0);
    assert_eq!(required(&bench), None, "it ends four miles before it");
}

// Sec. 14.1.6, fig. 14-9
#[test]
fn the_crew_chooses_one_of_the_waypoints_that_are_left() {
    let mut bench = planning(target());
    let targets = |bench: &Bench| match bench.page() {
        PageView::Utilities(UtilitiesView::Descent(DescentView::Targets(lines))) => {
            let lines = lines.into_iter().flatten();
            lines
                .map(|line| line.ident.as_str().to_owned())
                .collect::<Vec<_>>()
        }
        page => panic!("{page:?}"),
    };
    assert_eq!(bench.unit.descent_point(), None);
    work(&mut bench, DescentTouch::Target).unwrap();
    assert_eq!(bench.unit.airway_rows(), AirwayRows::Unmarked);
    assert_eq!(targets(&bench), ["KBBB", "KCCC", "KDDD"]);
    let keys = ScrollKeys {
        first: 0,
        in_view: 3,
        rows: 4,
    };
    assert_eq!(bench.view().right, Right::Scroll(keys));
    // There is one more behind those in view.
    assert_eq!(work(&mut bench, DescentTouch::Line(3)), REFUSED);
    bench.touch(Touch::Down).unwrap();
    assert_eq!(targets(&bench), ["KCCC", "KDDD", "KTOP"]);
    assert_eq!(bench.touch(Touch::Down), REFUSED);
    // A leg that ends at no waypoint is none.
    let rows = &mut bench.inputs.plan.as_mut().unwrap().rows;
    rows[3].as_mut().unwrap().waypoint = None;
    bench.wait(STEP_S);
    assert_eq!(work(&mut bench, DescentTouch::Line(1)), REFUSED);
    work(&mut bench, DescentTouch::Line(0)).unwrap();
    let chosen = PlanPoint {
        place: 2,
        ident: text("KCCC"),
    };
    assert_eq!(bench.unit.descent_point(), Some(chosen));
    assert!(page(&bench).has_targets);
    // Whoever flies direct to a point outside the plan has only that.
    bench.inputs.plan.as_mut().unwrap().direct = Some(target().waypoint);
    bench.wait(STEP_S);
    assert!(!page(&bench).has_targets);
    assert_eq!(work(&mut bench, DescentTouch::Target), REFUSED);
}

#[test]
fn a_long_list_is_told_from_where_the_crew_looks() {
    let mut bench = planning(target());
    let plan = bench.inputs.plan.as_mut().unwrap();
    plan.lines = 60;
    let active = plan.active.as_mut().unwrap();
    (active.place, active.line) = (20, 20);
    bench.wait(STEP_S);
    work(&mut bench, DescentTouch::Target).unwrap();
    let from = bench.unit.plan_from();
    assert!((20 - 13..=20).contains(&from), "{from}");
    bench.touch(Touch::Drag(30)).unwrap();
    assert_eq!(bench.unit.plan_from(), from + 30);
    bench.touch(Touch::Drag(30)).unwrap();
    assert_eq!(
        bench.unit.plan_from(),
        from + 37,
        "the last three are shown"
    );
}

// Sec. 14.1
#[test]
fn it_does_nothing_where_its_guide_says_so() {
    let works = |change: &dyn Fn(&mut Bench)| {
        let mut bench = planning(target());
        assert_eq!(required(&bench), Some(-240));
        change(&mut bench);
        bench.wait(STEP_S);
        let shown = page(&bench);
        assert_eq!(
            shown.required_fpm.is_some(),
            shown.status != DescentStatus::Unknown
        );
        shown.required_fpm.is_some()
    };
    let stop =
        |sequence| move |bench: &mut Bench| bench.inputs.leg = Some(Leg { sequence, ..leg() });
    let source = |source| move |bench: &mut Bench| bench.inputs.course_source = source;
    let course = Direction::new(263.0).unwrap();
    assert!(works(&|bench| fly(bench, 35.0)));
    assert!(works(&source(Some(CourseSource::Gps))));
    assert!(!works(&|bench| fly(bench, 34.9)), "too slow");
    assert!(!works(&stop(Sequence::Waits)));
    assert!(!works(&stop(Sequence::Held(course))));
    assert!(!works(&source(Some(CourseSource::Receiver))));
    assert!(!works(&|bench| bench.inputs.plan = None));
    assert!(!works(&|bench| bench.inputs.leg = None));
    assert!(!works(&|bench| {
        let is_final = true;
        aim(
            bench,
            DescentTarget {
                is_final,
                ..target()
            },
        );
    }));
    assert!(!works(&|bench| bench.inputs.sensors.altitude_ft = None));
    // The satellites tell a height too.
    assert!(works(&|bench| {
        bench.inputs.sensors.altitude_ft = None;
        let report = bench.inputs.satellites.report.as_mut().unwrap();
        report.height = Height::new(5_000.0).ok();
    }));
}

// Sec. 14.1.8
#[test]
fn the_defaults_come_back_and_the_waypoint_stays() {
    let mut bench = planning(DescentTarget {
        is_last: false,
        ..target()
    });
    work(&mut bench, DescentTouch::Target).unwrap();
    work(&mut bench, DescentTouch::Line(1)).unwrap();
    let chosen = bench.unit.descent_point();
    assert!(chosen.is_some());
    enter(&mut bench, DescentNumber::Rate, "900").unwrap();
    work(&mut bench, DescentTouch::Side).unwrap();
    of_menu(&mut bench, DescentTouch::Messages);
    work(&mut bench, DescentTouch::Restore).unwrap();
    assert_eq!(page(&bench).numbers, [1_000.0, 400.0, 4.0]);
    assert_eq!(bench.unit.memory().descent, DescentSettings::default());
    assert_eq!(bench.unit.descent_point(), chosen);
}

#[test]
fn what_is_set_outlasts_the_power_and_the_waypoint_does_not() {
    let mut bench = planning(target());
    work(&mut bench, DescentTouch::Target).unwrap();
    work(&mut bench, DescentTouch::Line(1)).unwrap();
    enter(&mut bench, DescentNumber::Rate, "900").unwrap();
    bench.lose_supply();
    assert_eq!(bench.unit.descent_point(), None);
    assert_eq!(bench.unit.memory().descent.rate_fpm, 900.0);
}

// Table 1-1 and 1-2
#[test]
fn a_field_has_the_time_and_the_speed_and_leads_to_the_page() {
    let mut bench = planning(target());
    let value = |bench: &Bench, data| bench.unit.value_of(Field::Data(data));
    let Some(FieldValue::Duration(time)) = value(&bench, FieldData::Descent) else {
        panic!("{:?}", value(&bench, FieldData::Descent));
    };
    assert!((time.get() - 312.0).abs() < 1e-6);
    let Some(FieldValue::VerticalSpeed(fpm)) = value(&bench, FieldData::VerticalSpeed) else {
        panic!("{:?}", value(&bench, FieldData::VerticalSpeed));
    };
    assert!((fpm + 240.0).abs() < 1e-6);
    move_to(&mut bench, 5_000.0, before_top(-1.0));
    assert_eq!(value(&bench, FieldData::Descent), None);
    // An aircraft that is lower has nothing to begin.
    move_to(&mut bench, 1_000.0, 30.0);
    assert_eq!(value(&bench, FieldData::Descent), None);
    // Where the page has dashes the fields have them.
    let mut bench = planning(target());
    let is_final = true;
    aim(
        &mut bench,
        DescentTarget {
            is_final,
            ..target()
        },
    );
    for data in [FieldData::Descent, FieldData::VerticalSpeed] {
        assert_eq!(value(&bench, data), None, "{data:?}");
    }
    let mut memory = memory();
    memory.settings.field = Field::Page(FieldPage::VerticalPlan);
    let mut bench = Bench::of(memory, setup());
    bench.touch(Touch::Field).unwrap();
    let shown = page(&bench);
    assert_eq!((shown.target, shown.status), (None, DescentStatus::Unknown));
    assert_eq!(bench.view().left.key, Some(LeftKey::Menu));
}
