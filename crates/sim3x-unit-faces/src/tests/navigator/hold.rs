//! The page for a hold (190-01004-03 Rev. P, sec. 4.2.3.1 and 5.8).

use sim_glass::Theme;
use sim3x_navigator::{
    Action, DirectTouch, HoldNumber, HoldTouch, Key, MapRange, PlanTouch, PointName, Preview,
    PreviewAsked, PreviewCorner, PreviewMap, PreviewMark, PreviewRow, RowKind, Touch, WaypointKey,
    WaypointKind,
};

use super::super::ink::Ink;
use super::bench::Bench;
use super::entered::shows;
use super::planning::{planning, press, press_word};
use super::{Shots, ink};

const NUMBER: fn(HoldNumber) -> PlanTouch = |number| PlanTouch::Hold(HoldTouch::Number(number));

fn enter(bench: &mut Bench, number: HoldNumber, digits: &[u8]) {
    press_word(bench, number.as_str(), NUMBER(number));
    for digit in digits {
        press(bench, Touch::Digit(*digit));
    }
}

fn at_waypoint() -> Bench {
    let mut bench = planning();
    press(&mut bench, Touch::Plan(PlanTouch::Point(1)));
    let key = PlanTouch::Waypoint(WaypointKey::Hold);
    press_word(&mut bench, "Hold at", key);
    bench
}

fn direct(touch: DirectTouch) -> PlanTouch {
    PlanTouch::Direct(touch)
}

/// The page for a direct course with a waypoint on it.
fn at_direct() -> Bench {
    let mut bench = planning();
    bench.act(Action::Down(Key::DirectTo));
    bench.act(Action::Up(Key::DirectTo));
    bench.wait(0.25);
    press(&mut bench, Touch::Plan(direct(DirectTouch::Waypoint)));
    for sign in "KFRG".chars() {
        press(&mut bench, Touch::Sign(sign));
    }
    press(&mut bench, Touch::Enter);
    bench
}

fn loaded_at_direct() -> Bench {
    let mut bench = at_direct();
    press_word(&mut bench, "Hold", direct(DirectTouch::Hold));
    enter(&mut bench, HoldNumber::Course, &[4, 1]);
    press(&mut bench, Touch::Enter);
    press_word(&mut bench, "Load Hold", PlanTouch::Hold(HoldTouch::Load));
    bench
}

/// What the bench has to show of a hold at `ident`: one from the west with turns to the right.
pub(super) fn preview(asked: PreviewAsked, ident: PointName) -> Preview {
    let row = |kind| PreviewRow {
        ident,
        kind,
        fix: None,
        course: None,
        is_arc: false,
        is_active: false,
    };
    let point = row(RowKind::Waypoint(WaypointKind::Airport));
    // The turn at the point is about the middle of its right end, and the other at its left.
    let bend = |from: u8, middle: f32| {
        (0..=12_u8).map(move |nth| {
            let turned = f32::from(from) * 180.0 + f32::from(nth) * 15.0;
            let (east, north) = turned.to_radians().sin_cos();
            [middle + east * 0.7, north * 0.7]
        })
    };
    let places = [[-2.0, 0.7]].into_iter();
    let places = places.chain(bend(0, 1.3)).chain(bend(1, -2.0));
    let mut corners = places.enumerate().map(|(nth, at)| PreviewCorner {
        at,
        begins: nth == 0,
        is_active: false,
        is_aside: false,
    });
    let mut rows = [point, row(RowKind::Hold)].into_iter().skip(asked.from);
    let mark = PreviewMark {
        at: [1.3, 0.7],
        point,
        is_aside: false,
    };
    let mut marks = [mark].into_iter();
    Preview {
        of: asked.of,
        count: 2,
        from: asked.from,
        rows: std::array::from_fn(|_| rows.next()),
        procedures: [None; 3],
        map: PreviewMap {
            range: MapRange::of_at_least(1.5),
            marks: std::array::from_fn(|_| marks.next()),
            corners: std::array::from_fn(|_| corners.next()),
            aircraft: None,
        },
    }
}

/// The pages with what the crew has set.
pub(super) fn shots() -> Shots {
    let mut set = at_waypoint();
    enter(&mut set, HoldNumber::Course, &[3, 4, 1]);
    press(&mut set, Touch::Enter);
    enter(&mut set, HoldNumber::Cleared, &[2, 3, 4, 3]);
    press(&mut set, Touch::Enter);
    vec![
        ("plan_hold_set".to_owned(), set),
        ("plan_hold_present_pos".to_owned(), at_present_pos()),
        ("plan_direct_hold".to_owned(), loaded_at_direct()),
        ("plan_hold_preview".to_owned(), pictured()),
    ]
}

fn at_present_pos() -> Bench {
    let mut bench = planning();
    bench.inputs.heading = Some(sim3x_lines::Direction::new(270.0).unwrap());
    bench.wait(0.25);
    press(&mut bench, Touch::Plan(PlanTouch::Menu));
    press_word(
        &mut bench,
        "Hold at",
        PlanTouch::Key(sim3x_navigator::PlanKey::HoldHere),
    );
    bench
}

// Fig. 4-30.
#[test]
fn a_hold_is_set_with_the_keys_and_told_in_words() {
    let mut bench = at_waypoint();
    let page = ink(&bench);
    for word in ["Inbound", "Right Turn", "Time", "01:00", "__:__ UTC"] {
        assert_eq!(page.word(word).colour, Theme::CYAN, "{word}");
    }
    assert!(page.says("Hold At Waypoint"));

    enter(&mut bench, HoldNumber::Course, &[3, 4, 1]);
    shows(&bench, "341\u{b0}", "ttlt");
    press(&mut bench, Touch::Enter);
    enter(&mut bench, HoldNumber::Cleared, &[2, 3, 4, 3]);
    shows(&bench, "23:43 UTC", "ttttltttt");
    press(&mut bench, Touch::Enter);
    let page = ink(&bench);
    assert_eq!(page.word("23:43 UTC").colour, Theme::CYAN);
    assert_eq!(page.word("Hold S of KTTD").colour, Theme::WHITE);

    press_word(&mut bench, "Leg Type", PlanTouch::Hold(HoldTouch::Legs));
    let page = ink(&bench);
    for word in ["Load Hold", "Preview"] {
        assert_eq!(page.word(word).colour, Theme::DISABLED, "{word}");
    }
    enter(&mut bench, HoldNumber::Distance, &[6]);
    press(&mut bench, Touch::Point);
    press(&mut bench, Touch::Digit(5));
    shows(&bench, "06.5 NM", "dttlttt");
    press(&mut bench, Touch::Enter);
    press_word(&mut bench, "Load Hold", PlanTouch::Hold(HoldTouch::Load));
}

/// The picture of one at a waypoint of the plan.
fn pictured() -> Bench {
    let mut bench = at_waypoint();
    enter(&mut bench, HoldNumber::Course, &[3, 4, 1]);
    press(&mut bench, Touch::Enter);
    let touch = PlanTouch::Hold(HoldTouch::Preview);
    press_word(&mut bench, "Preview", touch);
    bench
}

/// Its picture has its waypoint, its line and the key that loads it.
#[test]
fn a_hold_has_a_picture() {
    let mut bench = pictured();
    let page = ink(&bench);
    let count = |text: &str| page.words.iter().filter(|word| word.text == text).count();
    for word in ["Hold At Waypoint", "Sequence", "Hold", "1.5 NM"] {
        assert_eq!(count(word), 1, "{word}");
    }
    assert_eq!(count("KTTD"), 2, "in the list and on the map");
    press_word(&mut bench, "Load Hold", PlanTouch::Hold(HoldTouch::Load));
}

// Fig. 5-11 to 5-13.
#[test]
fn a_direct_course_with_a_hold_says_so_on_its_key() {
    let holds = |page: &Ink| page.words.iter().filter(|word| word.text == "Hold").count();
    assert_eq!(holds(&ink(&at_direct())), 1, "the key that opens its page");
    let mut bench = loaded_at_direct();
    let page = ink(&bench);
    assert_eq!(holds(&page), 2);
    assert_eq!(page.word("221\u{b0}").colour, Theme::CYAN);
    press_word(&mut bench, "Activate", direct(DirectTouch::Activate));
}

#[test]
fn present_position_hold_dialog_disables_preview() {
    let bench = at_present_pos();
    let page = ink(&bench);
    assert!(page.says("Hold At Present Pos"));
    assert_eq!(page.word("Hold E of P.POS").colour, Theme::WHITE);
    assert_eq!(page.word("Preview").colour, Theme::DISABLED);
    assert_eq!(page.word("Load Hold").colour, Theme::WHITE);
}
