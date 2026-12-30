//! The slider beside a list that is longer than its window (190-01004-03 Rev. P, sec. 1.7.4 and
//! 2.4).

use sim_glass::{Rect, Theme, TouchPhase};
use sim3x_navigator::{
    Action, HomeKey, Line, PageView, PlanPageView, Right, Screen, SystemKey, Touch,
};

use super::bench::Bench;
use super::ink;
use super::planning::{press, then};
use super::preview::of_plan;
use super::walk::pages;
use crate::NavigatorFingers;
use crate::navigator::touched;

/// The slider on the page, if there is one.
fn slider(bench: &Bench) -> Option<Rect> {
    let is_one = |over: &Rect| (over.w - 3.0).abs() < 0.01 && over.h > 9.0;
    let fills = ink(bench).fills.into_iter();
    let white = fills
        .filter(|it| it.colour == Theme::WHITE)
        .map(|it| it.over);
    let mut found = white.filter(is_one);
    let slider = found.next();
    assert_eq!(found.next(), None);
    slider
}

fn units() -> Bench {
    let system = [
        Touch::Home(HomeKey::System),
        Touch::System(SystemKey::Units),
    ];
    then(Bench::new(), &system)
}

/// The first of the units in view.
fn first(bench: &Bench) -> &'static str {
    match bench.page() {
        PageView::Settings(page) => match page.lines[0] {
            Some(Line::Choice(_, name, _) | Line::Amount(_, name, ..)) => name,
            line => panic!("{line:?}"),
        },
        page => panic!("{page:?}"),
    }
}

// Fig. 6-5 has a list that is in view as a whole, without one.
#[test]
fn each_list_has_a_slider_where_not_all_of_it_is_in_view() {
    let mut seen = [0_u32; 2];
    for (name, bench) in pages() {
        let Some(Screen::Page(view)) = bench.unit.screen() else {
            continue;
        };
        let is_long = match (view.right, view.page) {
            (Right::Scroll(keys), _) => keys.up() || keys.down(),
            (_, PageView::Planning(PlanPageView::Preview(page))) => {
                page.scroll.up() || page.scroll.down()
            }
            _ => false,
        };
        let slider = slider(&bench);
        assert_eq!(slider.is_some(), is_long, "{name}");
        seen[usize::from(is_long)] += 1;
        if let Some(slider) = slider {
            let at = slider.centre();
            let screen = bench.unit.screen().unwrap();
            assert_eq!(
                touched(&screen, [at.x, at.y]),
                None,
                "{name}: it lies on a key"
            );
            assert!((200.0..480.0).contains(&slider.x), "{name}: {slider:?}");
            assert!(slider.right() < 480.0, "{name}: {slider:?}");
        }
    }
    assert!(seen.iter().all(|count| *count > 5), "{seen:?}");
}

// Fig. 15-1 and 15-41.
#[test]
fn it_is_to_the_window_what_the_rows_in_view_are_to_the_list() {
    let mut bench = units();
    let high = 210.0;
    let top = slider(&bench).unwrap();
    assert!((top.h / high - 3.0 / 8.0).abs() < 0.01, "{top:?}");
    let mut last = top;
    for _ in 0..5 {
        press(&mut bench, Touch::Down);
        let slider = slider(&bench).unwrap();
        assert!((slider.y - last.y - high / 8.0).abs() < 0.1 && slider.h == last.h);
        last = slider;
    }
    assert!((last.bottom() - top.y - high).abs() < 0.1, "{last:?}");

    let tiles = then(Bench::new(), &[Touch::Home(HomeKey::System)]);
    let slider = slider(&tiles).unwrap();
    assert!((slider.h / 214.0 - 2.0 / 3.0).abs() < 0.01, "{slider:?}");
}

/// Assumed after fig. 3-31 and 11-34, which say that it is dragged: it stays under the finger.
#[test]
fn a_finger_takes_the_slider_along_and_the_list_the_other_way() {
    let mut fingers = NavigatorFingers::default();
    let mut move_to = |bench: &mut Bench, phase, [x, y]: [f32; 2]| {
        let screen = bench.unit.screen().unwrap();
        if let Some(touch) = fingers.touch(&screen, 1, phase, [x, y]) {
            press(bench, touch);
        }
    };
    let mut bench = units();
    let from = slider(&bench).unwrap().centre();
    move_to(&mut bench, TouchPhase::Down, [from.x, from.y]);
    for down in [30.0, 60.0, 90.0, 132.0] {
        move_to(&mut bench, TouchPhase::Move, [from.x, from.y + down]);
        let now = slider(&bench).unwrap().centre();
        assert!((now.y - from.y - down).abs() < 210.0 / 8.0, "{now:?}");
    }
    move_to(&mut bench, TouchPhase::Up, [from.x, from.y + 132.0]);
    assert_eq!(
        first(&bench),
        "Position Format",
        "the last three are in view"
    );
}

/// The keys beside the picture of a plan are for its scale, so nothing but a finger moves its list.
#[test]
fn a_finger_moves_the_list_beside_a_picture() {
    let mut bench = of_plan();
    assert_eq!(slider(&bench), None, "all of it is in view");
    let mut told = bench.inputs.preview.unwrap();
    let rows: Vec<_> = told.rows.iter().flatten().copied().collect();
    let mut twice = rows.iter().chain(&rows).copied();
    told.count = rows.len() * 2;
    told.rows = std::array::from_fn(|_| twice.next());
    bench.inputs.preview = Some(told);
    bench.unit.step(&bench.inputs, 0.0);

    let slider = slider(&bench).unwrap();
    let screen = bench.unit.screen().unwrap();
    let mut fingers = NavigatorFingers::default();
    let from = [slider.x - 40.0, slider.y + 120.0];
    let to = [from[0], from[1] - 60.0];
    assert_eq!(fingers.touch(&screen, 1, TouchPhase::Down, from), None);
    let moved = fingers.touch(&screen, 1, TouchPhase::Move, to).unwrap();
    bench.unit.act(Action::Touch(moved)).unwrap();
    let PageView::Planning(PlanPageView::Preview(page)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert!(page.scroll.first > 0, "{moved:?}");
}
