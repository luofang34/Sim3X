//! The figures beside the points of the plan (190-01004-03 Rev. P, sec. 4.3.6).

use sim_glass::{Theme, TouchPhase};
use sim3x_lines::{Height, Seconds};
use sim3x_navigator::{
    AltitudeUnit, ColumnTouch, LegAltitude, LegMore, LegsAsked, PlanColumn, PlanKey, PlanLine,
    PlanPageView, PlanTouch, PlanValue, Screen, Touch,
};

use super::super::ink::{Ink, Shape};
use super::bench::Bench;
use super::planning::{planning, press, press_word};
use super::{NavigatorFingers, OnMap, PageView, Shots, faces, ink, touched};

fn feet(feet: f64) -> Height {
    Height::new(feet).unwrap()
}

/// What the stack tells of the legs: each has another kind of altitude.
pub(super) fn told(asked: LegsAsked) -> [Option<LegMore>; LegsAsked::COUNT] {
    asked.places.map(|place| {
        let place = place?;
        let nth = place as f64;
        let seconds = |seconds: f64| Seconds::new(seconds).ok();
        Some(LegMore {
            place,
            enroute: seconds(200.0 * nth),
            until: seconds(900.0 * nth),
            altitude: match place % 5 {
                0 => None,
                1 => Some(LegAltitude::AtOrAbove(feet(5_000.0))),
                2 => Some(LegAltitude::At(feet(6_000.0))),
                3 => Some(LegAltitude::AtOrBelow(feet(7_000.0))),
                _ => Some(LegAltitude::Between(feet(8_000.0), feet(9_000.0))),
            },
            safe: Some(feet(4_300.0 + 100.0 * nth)),
        })
    })
}

/// The list of the plan with these columns, as the crew chooses them.
pub(super) fn showing(columns: [PlanColumn; 2]) -> Bench {
    let mut bench = planning();
    press(&mut bench, Touch::Plan(PlanTouch::Menu));
    press(&mut bench, Touch::Plan(PlanTouch::Key(PlanKey::DataFields)));
    for (place, column) in columns.into_iter().enumerate() {
        let key = PlanTouch::Column(ColumnTouch::Field(place));
        press(&mut bench, Touch::Plan(key));
        let nth = PlanColumn::ALL.iter().position(|one| *one == column);
        press(&mut bench, Touch::Choice(nth.unwrap()));
    }
    press(&mut bench, Touch::Back);
    press(&mut bench, Touch::Back);
    bench
}

pub(super) fn shots() -> Shots {
    let shot = |name: &str, columns| (format!("plan_figures_{name}"), showing(columns));
    let mut between = showing([PlanColumn::Altitude, PlanColumn::Distance]);
    press(&mut between, Touch::Down);
    press(&mut between, Touch::Down);
    let mut chosen = planning();
    for touch in [
        PlanTouch::Menu,
        PlanTouch::Key(PlanKey::DataFields),
        PlanTouch::Column(ColumnTouch::Field(0)),
    ] {
        press(&mut chosen, Touch::Plan(touch));
    }
    vec![
        shot("altitudes", [PlanColumn::Altitude, PlanColumn::Distance]),
        shot("times", [PlanColumn::Enroute, PlanColumn::Arrival]),
        shot("safe", [PlanColumn::SafeAltitude, PlanColumn::Total]),
        shot("angle", [PlanColumn::DesiredTrack, PlanColumn::PathAngle]),
        ("plan_figures_altitude_between".to_owned(), between),
        ("plan_figures_list".to_owned(), chosen),
    ]
}

// Fig. 4-54 and 4-55.
#[test]
fn the_page_for_the_columns_has_the_keys_of_the_figure() {
    let mut bench = planning();
    press(&mut bench, Touch::Plan(PlanTouch::Menu));
    let key = PlanTouch::Key(PlanKey::DataFields);
    press_word(&mut bench, "Edit Data", key);
    let page = ink(&bench);
    assert!(page.says("Configure Flight Plan Data Fields"));
    assert_eq!(page.word("DTK / DIS").colour, Theme::DISABLED);
    assert_eq!(page.word("DTK").colour, Theme::CYAN);
    let field = |nth| PlanTouch::Column(ColumnTouch::Field(nth));
    press_word(&mut bench, "Data Field 2", field(1));
    let list = ink(&bench);
    assert!(list.says("Select Field Type"));
    let in_view = list.words.iter().filter(|word| word.text.contains(" - "));
    let in_view: Vec<_> = in_view.map(|word| word.text.as_str()).collect();
    let wanted = [
        "CUM - Cumulative Distance",
        "DIS - Distance",
        "DTK - Desired Track",
    ];
    assert_eq!(in_view, wanted);
    let first = list.word(wanted[0]).over.centre();
    let screen = bench.unit.screen().unwrap();
    assert_eq!(touched(&screen, [first.x, first.y]), Some(Touch::Choice(1)));
    press(&mut bench, Touch::Choice(1));
    assert!(ink(&bench).says("DTK / CUM"));
    let restore = PlanTouch::Column(ColumnTouch::Restore);
    press_word(&mut bench, "Restore", restore);
    assert!(ink(&bench).says("DTK / DIS"));
}

/// Sec. 1.7.4. Three lines are in view, and one more is there that comes up from below.
#[test]
fn the_list_of_the_columns_goes_with_the_finger_row_by_row() {
    let mut bench = planning();
    for touch in [
        PlanTouch::Menu,
        PlanTouch::Key(PlanKey::DataFields),
        PlanTouch::Column(ColumnTouch::Field(0)),
    ] {
        press(&mut bench, Touch::Plan(touch));
    }
    let list = ink(&bench);
    let [first, last] =
        ["DIS - Distance", "ESA - Enroute Safe Altitude"].map(|line| list.word(line).over.centre());
    let row = (last.y - first.y) / 2.0;
    let screen = bench.unit.screen().unwrap();
    let mut fingers = NavigatorFingers::default();
    let mut move_to = |phase, y| fingers.touch(&screen, 1, phase, [last.x, y]);
    assert_eq!(move_to(TouchPhase::Down, last.y), None);
    assert_eq!(move_to(TouchPhase::Move, last.y - 0.9 * row), None);
    let up = move_to(TouchPhase::Move, last.y - 1.1 * row);
    assert_eq!(up, Some(Touch::Drag(1)));
}

/// How many bars lie over the middle of the word, and how many under it.
fn bars(shapes: &[Shape], over: sim_glass::Rect) -> [usize; 2] {
    let middle = over.centre().y;
    let near = shapes.iter().filter(|shape| {
        let at = shape.over.centre();
        let is_flat = shape.over.h < 3.0 && shape.over.w > 60.0;
        is_flat && over.x < shape.over.right() && (at.y - middle).abs() < 20.0
    });
    let (above, below): (Vec<_>, Vec<_>) = near.partition(|shape| shape.over.centre().y < middle);
    [above.len(), below.len()]
}

// Fig. 4-47 and 4-48, table 4-1.
#[test]
fn the_bars_of_an_altitude_tell_on_which_side_of_it_to_stay() {
    let mut bench = showing([PlanColumn::Altitude, PlanColumn::Distance]);
    let page = ink(&bench);
    assert!(page.says("ALT / DIS"));
    // The aircraft flies to the second of them.
    for (written, wanted) in [
        ("5000 FT", [0, 1]),
        ("6000 FT", [1, 1]),
        ("7000 FT", [1, 0]),
    ] {
        let word = page.word(written);
        assert_eq!(word.colour, Theme::WHITE, "{written}");
        assert_eq!(bars(&page.strokes, word.over), wanted, "{written}");
    }
    assert_eq!(page.word("13.0 NM").colour, Theme::MAGENTA);
    press(&mut bench, Touch::Down);
    press(&mut bench, Touch::Down);
    let page = ink(&bench);
    let [high, low] = ["9000 FT", "8000 FT"].map(|written| page.word(written).over);
    assert!(high.bottom() <= low.y, "{high:?} {low:?}");
    assert_eq!(bars(&page.strokes, high)[0], 1);
    assert_eq!(bars(&page.strokes, low)[1], 1);
    assert!(page.says("____ FT"), "the next one has none");
}

#[test]
fn the_other_figures_are_written_as_everywhere() {
    let page = ink(&showing([PlanColumn::Enroute, PlanColumn::Arrival]));
    assert!(page.says("ETE / ETA"));
    // Noon and a quarter of an hour for each leg.
    for (written, colour) in [
        ("06:40", Theme::MAGENTA),
        ("12:30:00 UTC", Theme::MAGENTA),
        ("10:00", Theme::WHITE),
        ("12:45:00 UTC", Theme::WHITE),
    ] {
        assert_eq!(page.word(written).colour, colour, "{written}");
    }
    let bench = showing([PlanColumn::SafeAltitude, PlanColumn::PathAngle]);
    let page = ink(&bench);
    assert!(page.says("ESA / FPA"));
    assert_eq!(page.word("4500 FT").colour, Theme::MAGENTA);
    assert!(page.says("___\u{b0}"));
}

/// Where a leg has no figure, the dashes of a height have the unit that the crew has chosen.
#[test]
fn heights_are_in_the_unit_of_the_crew_and_dashes_stand_for_what_is_not_known() {
    let bench = showing([PlanColumn::Altitude, PlanColumn::SafeAltitude]);
    let Screen::Page(mut view) = bench.unit.screen().unwrap() else {
        panic!("it shows a page");
    };
    view.units.altitude = AltitudeUnit::Metres;
    let PageView::Planning(PlanPageView::List(list)) = &mut view.page else {
        panic!("{:?}", view.page);
    };
    let [Some(PlanLine::Point(first)), _, Some(PlanLine::Point(last))] = &mut list.lines else {
        panic!("{list:?}");
    };
    first.values = [PlanValue::Altitude(None), PlanValue::Height(None)];
    last.values = [PlanValue::Duration(None), PlanValue::Time(None)];
    let page = Ink::of(
        &faces()
            .navigator(&Screen::Page(view), &OnMap::default())
            .unwrap(),
    )
    .with_units();
    let dashes = page.words.iter().filter(|word| word.text == "____ M");
    assert_eq!(dashes.count(), 2);
    for written in ["1829 M", "1372 M", "__:__", "____"] {
        assert!(page.says(written), "{written}");
    }
}
