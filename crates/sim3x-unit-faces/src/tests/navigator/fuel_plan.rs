//! The pages for the planning of the fuel (190-01004-03 Rev. P, sec. 14.5).

use sim_glass::{Rect, Rgba8, Theme};
use sim3x_navigator::{
    FuelNumber, FuelTouch, FuelUnit, HomeKey, Navigator, Setup, StretchSide, StretchTouch, Touch,
    UtilityKey, UtilityTouch,
};

use super::super::ink::lies_in;
use super::bench::Bench;
use super::planning::{does, press, then};
use super::{Shots, ink};

const COMPUTE: Touch = Touch::Utility(UtilityTouch::Compute);

const fn fuel(touch: FuelTouch) -> Touch {
    Touch::Utility(UtilityTouch::Fuel(touch))
}

const fn stretch(touch: StretchTouch) -> Touch {
    Touch::Utility(UtilityTouch::Stretch(touch))
}

fn enter(bench: &mut Bench, number: FuelNumber, digits: &[u8]) {
    press(bench, fuel(FuelTouch::Number(number)));
    for digit in digits {
        press(bench, Touch::Digit(*digit));
    }
    press(bench, Touch::Enter);
}

/// The numbers of fig. 14-28: 2,365 pounds, 500 in an hour and 120 knots.
pub(super) fn entered() -> Bench {
    let mut bench = Bench::new();
    let mut memory = bench.unit.memory();
    memory.settings.units.fuel = FuelUnit::Pounds;
    *bench.unit = Navigator::remembered(memory, Setup::default());
    bench.wait(0.25);
    press(&mut bench, Touch::Home(HomeKey::Utilities));
    let key = UtilityTouch::Key(UtilityKey::FuelPlan);
    press(&mut bench, Touch::Utility(key));
    enter(&mut bench, FuelNumber::Flow, &[5, 0, 0]);
    enter(&mut bench, FuelNumber::GroundSpeed, &[1, 2, 0]);
    enter(&mut bench, FuelNumber::OnBoard, &[2, 3, 6, 5]);
    bench
}

fn from_here() -> Bench {
    then(entered(), &[stretch(StretchTouch::Here)])
}

fn along_the_plan() -> Bench {
    then(entered(), &[stretch(StretchTouch::Mode)])
}

/// The sensors tell all of it.
fn told() -> Bench {
    let mut bench = along_the_plan();
    bench.inputs.sensors.fuel_gal = Some(100.0);
    bench.inputs.sensors.flow_gph = Some(10.0);
    then(bench, &[fuel(FuelTouch::Sensors)])
}

/// One leg that is flown after the next, for which there is too little.
fn too_little() -> Bench {
    let mut bench = along_the_plan();
    enter(&mut bench, FuelNumber::OnBoard, &[2, 0, 0]);
    let next = stretch(StretchTouch::Behind);
    then(bench, &[COMPUTE, next, next, next, next])
}

/// Nothing is known of the flight.
fn nowhere() -> Bench {
    let mut bench = along_the_plan();
    bench.inputs.plan = None;
    bench.has_catalog = false;
    bench.wait(0.25);
    bench
}

/// The list of the plans, moved down so many times.
fn plans(down: usize) -> Bench {
    let mut bench = then(along_the_plan(), &[stretch(StretchTouch::Plan)]);
    for _ in 0..down {
        press(&mut bench, Touch::Down);
    }
    bench
}

/// Along the second plan of the catalogue.
fn along_a_stored_one() -> Bench {
    then(plans(1), &[stretch(StretchTouch::Line(1))])
}

pub(super) fn shots() -> Shots {
    let shots = [
        ("points", entered()),
        ("points_results", then(entered(), &[COMPUTE])),
        ("from_here", from_here()),
        ("from_here_results", then(from_here(), &[COMPUTE])),
        ("plan", along_the_plan()),
        ("plan_results", then(along_the_plan(), &[COMPUTE])),
        ("told", told()),
        ("too_little", too_little()),
        ("nowhere", nowhere()),
        (
            "legs",
            then(along_the_plan(), &[stretch(StretchTouch::Leg)]),
        ),
        ("plans", plans(0)),
        ("plans_end", plans(3)),
        ("stored", along_a_stored_one()),
        ("stored_legs", {
            then(along_a_stored_one(), &[stretch(StretchTouch::Leg)])
        }),
        ("stored_results", then(along_a_stored_one(), &[COMPUTE])),
        ("typing", {
            let number = fuel(FuelTouch::Number(FuelNumber::Flow));
            then(entered(), &[number, Touch::Digit(8), Touch::Point])
        }),
    ];
    shots
        .into_iter()
        .map(|(name, bench)| (format!("fuel_plan_{name}"), bench))
        .collect()
}

// Fig. 14-27
#[test]
fn the_ends_of_the_way_stand_over_the_numbers_of_the_flight() {
    let bench = entered();
    let number = |number| Some(fuel(FuelTouch::Number(number)));
    let end = |side| Some(stretch(StretchTouch::End(side)));
    does(
        &bench,
        &[
            ("P.POS", Some(stretch(StretchTouch::Here))),
            ("KBKE", end(StretchSide::From)),
            ("KPUC", end(StretchSide::To)),
            ("Point to Point", Some(stretch(StretchTouch::Mode))),
            ("FOR PLANNING", None),
            ("2365.0 LB", number(FuelNumber::OnBoard)),
            ("500.0 LB/HR", number(FuelNumber::Flow)),
            ("120 KT", number(FuelNumber::GroundSpeed)),
            ("Utilities - Fuel Planning", None),
        ],
    );
    let page = ink(&bench);
    let at = |word: &str| page.word(word).over.centre();
    assert!(at("P.POS").x < at("KBKE").x && at("KBKE").x < at("KPUC").x);
    assert!(at("KBKE").y < at("Point to Point").y);
    assert!(at("Point to Point").y < at("500.0 LB/HR").y);
    assert!(at("2365.0 LB").x < at("500.0 LB/HR").x && at("500.0 LB/HR").x < at("120 KT").x);
}

// Sec. 14.5.1, step 3.
#[test]
fn the_place_of_the_aircraft_takes_that_of_the_first_key() {
    let bench = from_here();
    does(
        &bench,
        &[
            ("P.POS", Some(stretch(StretchTouch::Here))),
            ("From", None),
            ("N44\u{b0}54.42'", None),
            ("W122\u{b0}59.70'", None),
        ],
    );
    let page = ink(&then(bench, &[COMPUTE]));
    let [here, to] = ["N44\u{b0}54.42'", "KPUC"].map(|word| page.word(word).over.centre());
    assert!(here.x < to.x);
}

// Fig. 14-28
#[test]
fn what_is_worked_out_stands_in_two_rows() {
    let mut bench = then(entered(), &[COMPUTE]);
    // Three quarters of a second after the fuel was entered: 4.73 hours less those, and less the
    // 3 hours 41 minutes and 57 seconds of 443.9 miles.
    bench.wait(0.25);
    let page = ink(&bench);
    let rows = [
        [
            ("Fuel Req to KPUC", "1849.6 LB"),
            ("Fuel at KPUC", "515.3 LB"),
            ("Reserve at KPUC", "01:01:50"),
        ],
        [
            ("Range", "568 NM"),
            ("Efficiency", "0.2 NM/LB"),
            ("Endurance", "04:43:47"),
        ],
    ];
    let mut last_y = page.word("KBKE").over.centre().y;
    for row in rows {
        let mut last_x = 0.0;
        for (name, value) in row {
            let [name, value] = [name, value].map(|word| page.word(word).over.centre());
            assert!(last_y < name.y && name.y < value.y);
            assert!((name.x - value.x).abs() < 1.0 && last_x < name.x);
            last_x = name.x;
        }
        last_y = page.word(row[0].1).over.centre().y;
    }
}

// Fig. 14-33, 14-36 and 14-25.
#[test]
fn along_the_plan_the_keys_beside_the_leg_lead_on() {
    let bench = along_the_plan();
    does(
        &bench,
        &[
            ("Active FPL", Some(stretch(StretchTouch::Plan))),
            ("KSLE", Some(stretch(StretchTouch::Leg))),
            ("(Cum)", Some(stretch(StretchTouch::Leg))),
        ],
    );
    let mut bench = then(bench, &[COMPUTE]);
    let next = stretch(StretchTouch::Behind);
    does(
        &bench,
        &[("Prev", None), ("Next", Some(next)), ("(Cum)", None)],
    );
    assert_eq!(ink(&bench).word("Prev").colour, Theme::DISABLED);
    press(&mut bench, next);
    let before = stretch(StretchTouch::Before);
    does(&bench, &[("Prev", Some(before)), ("Next", Some(next))]);
    let page = ink(&bench);
    assert!(!page.says("(Cum)") && page.says("KSLE") && page.says("UBG"));
}

/// Below zero there is so much too little.
#[test]
fn what_is_missing_has_a_sign() {
    let page = ink(&too_little());
    let missing = page.words.iter().filter(|word| word.text.starts_with('-'));
    assert_eq!(missing.count(), 2, "of the fuel and of the time");
}

// Fig. 14-33
#[test]
fn what_the_sensors_tell_is_no_key() {
    let bench = told();
    let on = Some(fuel(FuelTouch::Sensors));
    does(
        &bench,
        &[
            ("Fuel on Board", None),
            ("Fuel Flow", None),
            ("Ground Speed", None),
        ],
    );
    does(&bench, &[("Use Sensor", on)]);
    assert_eq!(ink(&bench).word("118 KT").colour, Theme::WHITE);
}

// Fig. 14-34 and 14-35
#[test]
fn the_chosen_line_of_a_list_does_not_look_like_the_others() {
    let line = |line| Some(stretch(StretchTouch::Line(line)));
    does(
        &plans(0),
        &[
            ("Select Flight Plan", None),
            ("KSLE / KDLS (Active)", line(0)),
            ("KNQX / KBFM", line(1)),
            ("KNQX / KBFM 2", line(2)),
        ],
    );
    does(&plans(3), &[("CAMP42 / KTTD-9999 99", line(2))]);
    let legs = then(along_the_plan(), &[stretch(StretchTouch::Leg)]);
    does(&legs, &[("(Cum)", Some(stretch(StretchTouch::Line(0))))]);
    let other = then(legs.clone(), &[stretch(StretchTouch::Line(1))]);
    let other = then(other, &[stretch(StretchTouch::Leg)]);
    let first = Rect::new(80.0, 28.0, 388.0, 72.0);
    let colours = |bench: &Bench| -> Vec<Rgba8> {
        let fills = ink(bench).fills;
        let of_first = fills.iter().filter(|fill| lies_in(fill.over, first));
        of_first.map(|fill| fill.colour).collect()
    };
    assert_ne!(colours(&legs), colours(&other));
}

// Fig. 14-22, with a plan of the catalogue in the place of the active one.
#[test]
fn a_plan_of_the_catalogue_has_its_name_on_the_key() {
    let bench = along_a_stored_one();
    does(
        &bench,
        &[
            ("KNQX / KBFM 2", Some(stretch(StretchTouch::Plan))),
            ("KNQX", Some(stretch(StretchTouch::Leg))),
            ("KBFM", Some(stretch(StretchTouch::Leg))),
        ],
    );
    assert!(!ink(&bench).says("Active FPL"));
    let legs = ink(&then(bench, &[stretch(StretchTouch::Leg)]));
    assert!(legs.says("Select Leg") && legs.says("CRG"));
    let mut unplanned = nowhere();
    unplanned.has_catalog = true;
    unplanned.wait(0.25);
    let page = ink(&unplanned);
    let unknown = page.words.iter().filter(|word| word.text == "______");
    let colours: Vec<Rgba8> = unknown.map(|word| word.colour).collect();
    assert_eq!(colours.len(), 2);
    assert_ne!(colours[0], Theme::DISABLED, "there is one to choose");
    assert_eq!(colours[1], Theme::DISABLED);
}

#[test]
fn without_a_plan_two_keys_are_dead() {
    let bench = nowhere();
    does(&bench, &[("Leg", None)]);
    let page = ink(&bench);
    let unknown = page.words.iter().filter(|word| word.text == "______");
    let colours: Vec<Rgba8> = unknown.map(|word| word.colour).collect();
    assert_eq!(colours, [Theme::DISABLED; 2]);
}
