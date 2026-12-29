//! The page of the vertical calculator (190-01004-03 Rev. P, sec. 14.1).

use sim_glass::Theme;
use sim3x_lines::GroundSpeed;
use sim3x_navigator::{
    AltitudeUnit, DescentNumber, DescentTouch, DistanceUnit, HomeKey, Message, Navigator, Setup,
    Touch, UtilityKey, UtilityTouch,
};

use super::bench::Bench;
use super::planning::press;
use super::{Shot, Shots, ink, touched};

fn work(bench: &mut Bench, touch: DescentTouch) {
    press(bench, Touch::Utility(UtilityTouch::Descent(touch)));
}

/// An aircraft at `altitude_ft` that flies two miles in a minute, `ahead_nm` before the airport
/// at the end of its plan.
fn at(altitude_ft: f64, ahead_nm: f64) -> Bench {
    let mut bench = Bench::new();
    bench.inputs.air.altitude_ft = Some(altitude_ft);
    let report = bench.inputs.satellites.report.as_mut().unwrap();
    report.ground_speed = GroundSpeed::new(120.0).ok();
    let plan = bench.inputs.plan.as_mut().unwrap();
    plan.descent.as_mut().unwrap().ahead_nm = Some(ahead_nm);
    press(&mut bench, Touch::Home(HomeKey::Utilities));
    let key = UtilityTouch::Key(UtilityKey::VerticalPlan);
    press(&mut bench, Touch::Utility(key));
    bench
}

/// As in fig. 14-5: the descent has begun.
fn begun() -> Bench {
    at(1_247.0 + 404.0 * 8.0, 20.0)
}

fn on(mut bench: Bench, touch: DescentTouch) -> Bench {
    work(&mut bench, touch);
    bench
}

fn typing(number: DescentNumber, typed: &[Touch]) -> Bench {
    let mut bench = on(begun(), DescentTouch::Number(number));
    for touch in typed {
        press(&mut bench, *touch);
    }
    bench
}

/// Before a waypoint that is no airport and not the last one.
fn before_a_fix() -> Bench {
    let mut bench = at(5_000.0, 30.0);
    let plan = bench.inputs.plan.as_mut().unwrap();
    let fix = plan.rows[4].unwrap().waypoint.unwrap();
    let target = plan.descent.as_mut().unwrap();
    (target.waypoint, target.elevation, target.is_last) = (fix, None, false);
    bench.wait(0.25);
    bench
}

fn nobody_flies() -> Bench {
    let mut bench = begun();
    bench.inputs.plan = None;
    bench.wait(0.25);
    bench
}

/// The same in the units of other countries.
fn metric() -> Bench {
    let mut bench = begun();
    let mut memory = bench.unit.memory();
    memory.settings.units.altitude = AltitudeUnit::Metres;
    memory.settings.units.distance = DistanceUnit::Kilometres;
    bench.unit = Navigator::remembered(memory, Setup::default());
    bench.wait(0.25);
    press(&mut bench, Touch::Home(HomeKey::Utilities));
    let key = UtilityTouch::Key(UtilityKey::VerticalPlan);
    press(&mut bench, Touch::Utility(key));
    bench
}

/// A crew that is told of the end of its descent.
fn told() -> Bench {
    let mut bench = on(at(1_400.0, 6.0), DescentTouch::Menu);
    work(&mut bench, DescentTouch::Messages);
    press(&mut bench, Touch::Messages);
    bench
}

pub(super) fn shots() -> Shots {
    // One after the other, for all of them at once are more than the stack of a test holds.
    let shots: [Shot; 11] = [
        ("begun", begun),
        ("ahead", || at(5_000.0, 60.0)),
        ("before_a_fix", before_a_fix),
        ("nobody_flies", nobody_flies),
        ("metric", metric),
        ("menu", || on(begun(), DescentTouch::Menu)),
        ("targets", || on(begun(), DescentTouch::Target)),
        ("altitude", || {
            typing(DescentNumber::Altitude, &[1, 5, 0, 0].map(Touch::Digit))
        }),
        ("rate", || {
            typing(DescentNumber::Rate, &[5, 0, 0].map(Touch::Digit))
        }),
        ("offset", || typing(DescentNumber::Offset, &[])),
        ("told", told),
    ];
    shots
        .iter()
        .map(|(name, bench)| (format!("descent_{name}"), bench()))
        .collect()
}

// Fig. 14-5
#[test]
fn the_plan_of_the_descent_stands_on_six_keys_over_what_it_asks_for() {
    let bench = begun();
    let page = ink(&bench);
    let screen = bench.unit.screen().unwrap();
    let number = |number| Some(DescentTouch::Number(number));
    for (value, does) in [
        ("1000 FT", number(DescentNumber::Altitude)),
        ("Above WPT", Some(DescentTouch::Reference)),
        ("400 FPM", number(DescentNumber::Rate)),
        ("4 NM", number(DescentNumber::Offset)),
        ("KDLS", Some(DescentTouch::Target)),
        // The last waypoint has nothing behind it.
        ("Before", None),
    ] {
        let at = page.word(value).over.centre();
        let does = does.map(|touch| Touch::Utility(UtilityTouch::Descent(touch)));
        assert_eq!(touched(&screen, [at.x, at.y]), does, "{value}");
    }
    let at = |word: &str| page.word(word).over.centre();
    assert!(at("Target ALT").x < at("Altitude Type").x);
    assert!(at("Altitude Type").x < at("VS Profile").x);
    assert!(at("Offset").x < at("Before").x && at("Before").x < at("Target Waypoint").x);
    assert!(at("VS Profile").y < at("Target Waypoint").y);
    assert!(at("KDLS").y < at("Status").y && at("Status").y < at("Descend to target").y);
    assert!(at("Status").x < at("VS Required").x && at("VS Required").y < at("-404 FPM").y);
}

// Sec. 14.1.2 and 14.1.5
#[test]
fn a_key_that_leaves_no_choice_is_dead_and_the_other_side_has_one() {
    let bench = before_a_fix();
    let page = ink(&bench);
    let screen = bench.unit.screen().unwrap();
    let touch_on = |word: &str| {
        let at = page.word(word).over.centre();
        touched(&screen, [at.x, at.y])
    };
    assert_eq!(touch_on("MSL"), None);
    let side = Touch::Utility(UtilityTouch::Descent(DescentTouch::Side));
    assert_eq!(touch_on("Before"), Some(side));
    // Without a choice the word is no value any more.
    assert_eq!(page.word("Before").colour, Theme::CYAN);
    assert_eq!(ink(&begun()).word("Before").colour, Theme::WHITE);
    // 26 miles take 13 minutes, and 4,000 feet ten of them.
    assert!(page.says("Time to TOD 03:00"));
}

#[test]
fn dashes_stand_where_nothing_is_known() {
    let bench = nobody_flies();
    let page = ink(&bench);
    for word in ["Status", "VS Required", "1000 FT", "Target Waypoint"] {
        assert!(page.says(word), "{word}");
    }
    assert!(!page.says("Descend to target") && !page.says("KDLS"));
    let dashes = page.words.iter().filter(|word| word.text.contains("___"));
    assert_eq!(dashes.count(), 3, "the waypoint, the status and the speed");
    // There is no other waypoint to choose either.
    let at = page.word("Target Waypoint").over.centre();
    let screen = bench.unit.screen().unwrap();
    assert_eq!(touched(&screen, [at.x, at.y]), None);
}

// Fig. 14-6 to 14-9
#[test]
fn each_number_has_its_keypad_and_the_waypoints_a_list() {
    let sign = |bench: &Bench| ink(bench).says("+/-");
    let altitude = [Touch::OtherSide, Touch::Digit(7)];
    let altitude = typing(DescentNumber::Altitude, &altitude);
    assert!(sign(&altitude) && ink(&altitude).says("-7 FT"));
    assert_eq!(ink(&altitude).word("Enter").colour, Theme::WHITE);
    let rate = typing(DescentNumber::Rate, &[Touch::Digit(9)]);
    assert!(!sign(&rate) && ink(&rate).says("9 FPM"));
    let offset = typing(DescentNumber::Offset, &[Touch::Digit(2)]);
    assert!(!sign(&offset) && ink(&offset).says("2 NM"));
    let list = on(begun(), DescentTouch::Target);
    let list = ink(&list);
    assert!(list.says("Select VNAV Target") && list.says("KTTD"));
}

// Fig. 14-10
#[test]
fn the_message_at_the_end_of_the_descent_has_the_title_of_the_calculator() {
    let title = Message::TargetAltitude.title("NAV").to_string();
    assert!(ink(&told()).says(&title));
}
