//! The page for density altitude, true airspeed and winds (190-01004-03 Rev. P, sec. 14.6).

use sim_glass::Theme;
use sim3x_lines::{Direction, GroundSpeed, PressureAltitude};
use sim3x_navigator::{AirInput, AirTouch, HomeKey, Sensors, Touch, UtilityKey, UtilityTouch};

use super::bench::Bench;
use super::entered::shows;
use super::planning::press;
use super::walk::touches;
use super::{Shots, ink, touched};

fn work(bench: &mut Bench, touch: UtilityTouch) {
    press(bench, Touch::Utility(touch));
}

/// The page with what the figures have.
pub(super) fn told() -> Bench {
    let mut bench = Bench::new();
    let north_deg = 73.0 + bench.inputs.variation.deg.unwrap();
    bench.inputs.pressure_altitude = PressureAltitude::new(5_000.0).ok();
    bench.inputs.sensors = Sensors {
        total_c: Some(9.0),
        indicated_kt: Some(125.0),
        ..Sensors::NONE
    };
    bench.inputs.heading = Direction::new(73.0).ok();
    let report = bench.inputs.satellites.report.as_mut().unwrap();
    report.track = Direction::new(north_deg).ok();
    report.ground_speed = GroundSpeed::new(130.0).ok();
    press(&mut bench, Touch::Home(HomeKey::Utilities));
    work(&mut bench, UtilityTouch::Key(UtilityKey::AirData));
    bench
}

fn type_in(bench: &mut Bench, input: AirInput, typed: &[Touch]) {
    work(bench, UtilityTouch::Air(AirTouch::Input(input)));
    for touch in typed {
        press(bench, *touch);
    }
}

/// The page without the sensors, with the altitude and the setting of fig. 14-39.
fn entered() -> Bench {
    let mut bench = told();
    work(&mut bench, UtilityTouch::Air(AirTouch::Sensors));
    let altitude = [5, 2, 5, 0].map(Touch::Digit);
    type_in(&mut bench, AirInput::IndicatedAltitude, &altitude);
    press(&mut bench, Touch::Enter);
    let [three, nought, one, nine] = [3, 0, 1, 9].map(Touch::Digit);
    let setting = [three, nought, Touch::Point, one, nine, Touch::Enter];
    type_in(&mut bench, AirInput::Setting, &setting);
    bench
}

pub(super) fn worked_out(mut bench: Bench) -> Bench {
    work(&mut bench, UtilityTouch::Compute);
    bench
}

/// One on the keypad for the altitude, below the sea.
fn below() -> Bench {
    let mut bench = entered();
    let typed = [Touch::OtherSide, Touch::Digit(7), Touch::Digit(5)];
    type_in(&mut bench, AirInput::IndicatedAltitude, &typed);
    bench
}

pub(super) fn setting() -> Bench {
    let mut bench = entered();
    let [two, nine] = [2, 9].map(Touch::Digit);
    type_in(
        &mut bench,
        AirInput::Setting,
        &[two, nine, Touch::Point, nine],
    );
    bench
}

/// The same keypad before the first figure.
pub(super) fn untouched_setting() -> Bench {
    let mut bench = entered();
    type_in(&mut bench, AirInput::Setting, &[]);
    bench
}

pub(super) fn shots() -> Shots {
    let mut behind = told();
    behind.inputs.sensors.indicated_kt = Some(105.0);
    behind.wait(1.0);
    let mut silent = told();
    silent.inputs.sensors = Sensors::NONE;
    silent.inputs.heading = None;
    silent.wait(1.0);
    [
        ("told", told()),
        ("entered", entered()),
        ("results", worked_out(told())),
        ("tail_wind", worked_out(behind)),
        ("untold", silent.clone()),
        ("untold_results", worked_out(silent)),
        ("altitude", below()),
        ("setting", setting()),
    ]
    .map(|(name, bench)| (format!("air_{name}"), bench))
    .into()
}

// Fig. 14-37
#[test]
fn what_the_unit_is_told_stands_on_the_page_and_on_no_key() {
    let bench = told();
    let page = ink(&bench);
    for value in ["5000 FT", "125 KT", "9\u{b0}C", "130 KT"] {
        assert_eq!(page.word(value).colour, Theme::WHITE, "{value}");
    }
    let angles = page.words.iter().filter(|word| word.text == "073\u{b0}");
    let colours: Vec<_> = angles.map(|word| word.colour).collect();
    assert_eq!(colours, [Theme::WHITE; 2], "the track and the heading");
    assert!(!page.says("BARO"));
    let screen = bench.unit.screen().unwrap();
    let at = page.word("125 KT").over.centre();
    assert_eq!(touched(&screen, [at.x, at.y]), None);
    for (word, does) in [
        ("Use Sensor", UtilityTouch::Air(AirTouch::Sensors)),
        ("Compute", UtilityTouch::Compute),
    ] {
        let at = page.word(word).over.centre();
        assert_eq!(touched(&screen, [at.x, at.y]), Some(Touch::Utility(does)));
    }
}

// Fig. 14-39
#[test]
fn what_the_crew_enters_stands_on_seven_keys_in_their_places() {
    let bench = entered();
    let page = ink(&bench);
    let screen = bench.unit.screen().unwrap();
    for (value, input) in [
        ("5250 FT", AirInput::IndicatedAltitude),
        ("30.19 IN", AirInput::Setting),
        ("125 KT", AirInput::Airspeed),
        ("9\u{b0}C", AirInput::Temperature),
        ("130 KT", AirInput::GroundSpeed),
    ] {
        let word = page.word(value);
        assert_eq!(word.colour, Theme::CYAN, "{value}");
        let at = word.over.centre();
        let does = Some(Touch::Utility(UtilityTouch::Air(AirTouch::Input(input))));
        assert_eq!(touched(&screen, [at.x, at.y]), does, "{value}");
        let name = page.word(input.as_str()).over;
        assert!(name.y < word.over.y, "{value}");
    }
    let at = |name: &str| page.word(name).over.centre();
    assert!(at("TRK").x < at("HDG").x && at("HDG").x < at("Ground Speed").x);
    assert!(at("BARO").y < at("TAT").y && at("TAT").y < at("Ground Speed").y);
}

// Fig. 14-40
#[test]
fn what_is_worked_out_has_its_names_and_units() {
    let page = ink(&worked_out(told()));
    for (name, value) in [
        ("Density ALT", "5178 FT"),
        ("TAS", "135 KT"),
        ("Wind Direction", "073\u{b0}"),
        ("Wind Speed", "5 KT"),
        ("Head Wind Component", "5 KT"),
    ] {
        let name = page.word(name).over;
        let is_below = page.words.iter().any(|word| {
            let apart = word.over.centre().x - name.centre().x;
            word.text == value && word.over.y > name.y && apart.abs() < 2.0
        });
        assert!(is_below, "{value}");
    }
    let mut bench = told();
    bench.inputs.sensors.indicated_kt = Some(105.0);
    bench.wait(1.0);
    let page = ink(&worked_out(bench));
    assert!(page.says("Tail Wind Component"));
    let speeds = page.words.iter().filter(|word| word.text == "17 KT");
    assert_eq!(
        speeds.count(),
        2,
        "all of it is from behind, without a sign"
    );
}

#[test]
fn a_value_below_zero_has_its_sign_unless_only_zeros_are_written() {
    let shown = |total_c| {
        let mut bench = told();
        bench.inputs.sensors.total_c = Some(total_c);
        bench.wait(1.0);
        ink(&bench)
    };
    assert!(shown(-7.0).says("-7\u{b0}C"));
    let nought = shown(-0.3);
    assert!(nought.says("0\u{b0}C") && !nought.says("-0\u{b0}C"));
}

#[test]
fn dashes_stand_for_what_is_not_known() {
    let mut bench = told();
    bench.inputs.sensors = Sensors::NONE;
    bench.inputs.heading = None;
    bench.wait(1.0);
    let page = ink(&bench);
    for dashes in ["____ KT", "____\u{b0}C", "___\u{b0}"] {
        assert!(page.says(dashes), "{dashes}");
    }
    let page = ink(&worked_out(bench));
    for dashes in ["____ FT", "____ KT", "___\u{b0}"] {
        assert!(page.says(dashes), "{dashes}");
    }
}

// Fig. 14-41 to 14-43
#[test]
fn a_keypad_has_the_sign_or_the_point_that_its_value_needs() {
    let has =
        |bench: &Bench, wanted: Touch| touches(bench).iter().any(|(touch, _)| *touch == wanted);
    let sides = |bench: &Bench| [Touch::OtherSide, Touch::Point].map(|touch| has(bench, touch));
    let altitude = below();
    shows(&altitude, "-00075 FT", "tdddtlttt");
    assert_eq!(sides(&altitude), [true, false]);
    let setting = setting();
    shows(&setting, "29.90 IN", "tttldttt");
    assert_eq!(sides(&setting), [false, true]);
    let mut speed = entered();
    type_in(&mut speed, AirInput::Airspeed, &[Touch::Digit(9)]);
    shows(&speed, "009 KT", "ddlttt");
    assert_eq!(sides(&speed), [false; 2]);
}
