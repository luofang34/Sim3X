//! Electronic checklists on the navigator backed by the display's loaded card file.

use sim3x_avionics::navdata::EmptyNavDb;
use sim3x_navigator::{
    Action, ChecklistAt, ChecklistLineKind, ChecklistTouch, ChecklistsView, HomeKey, PageView,
    Screen, Setup, Touch, UtilityKey, UtilityTouch, View,
};

use super::*;
use crate::Stations;

fn open() -> Bench {
    let mut bench = Bench::fitted(&Fitting {
        navigator: Some(Setup::default()),
        ..n642sp()
    });
    bench.suite.insert_new_card();
    for touch in [
        Touch::Home(HomeKey::Utilities),
        Touch::Utility(UtilityTouch::Key(UtilityKey::Checklists)),
    ] {
        bench
            .stack
            .navigator_mut()
            .unwrap()
            .act(Action::Touch(touch))
            .unwrap();
        bench.step();
    }
    bench
}

fn view(bench: &Bench) -> ChecklistsView {
    match bench.stack.navigator().unwrap().screen() {
        Some(Screen::Page(View {
            page: PageView::Utilities(sim3x_navigator::UtilitiesView::Checklists(page)),
            ..
        })) => page,
        other => panic!("{other:?}"),
    }
}

fn touch(bench: &mut Bench, touch: ChecklistTouch) {
    bench
        .stack
        .navigator_mut()
        .unwrap()
        .act(Action::Touch(Touch::Utility(UtilityTouch::Checklist(
            touch,
        ))))
        .unwrap();
    bench
        .stack
        .work_plan(&mut bench.suite, &Stations::default(), &EmptyNavDb);
    let (page, _) = Stations::default().page(&bench.stack, &bench.suite, None, &EmptyNavDb);
    bench.told.navigator.page = page;
    bench.step();
}

#[test]
fn ticks_are_independent_of_display_and_clear_on_power_loss() {
    let mut bench = open();
    let (page, _) = Stations::default().page(&bench.stack, &bench.suite, None, &EmptyNavDb);
    bench.told.navigator.page = page;
    bench.step();

    let ChecklistsView::List(list) = view(&bench) else {
        panic!("expected checklist list");
    };
    assert!(list.has_file);
    let first_check = list
        .lines
        .into_iter()
        .flatten()
        .find(|line| matches!(line.kind, ChecklistLineKind::Check { checked: false }))
        .expect("checkable item")
        .index;

    touch(&mut bench, ChecklistTouch::Toggle(first_check));
    let ChecklistsView::List(after) = view(&bench) else {
        panic!("expected checklist list");
    };
    let is_ticked = after
        .lines
        .into_iter()
        .flatten()
        .find(|line| line.index == first_check)
        .is_some_and(|line| matches!(line.kind, ChecklistLineKind::Check { checked: true }));
    assert!(is_ticked);
    assert!(
        !bench
            .suite
            .checks
            .is_ticked(bench.suite.checks.at(), first_check),
        "display checks stay independent"
    );

    // Power loss clears ticks on the navigator.
    bench.told.feeds.navigator = DEAD;
    bench.wait(1.0);
    bench.told.feeds.navigator = LIVE;
    bench.wait(1.0);
    assert_eq!(
        bench.stack.navigator().unwrap().asks_checklists(),
        None,
        "back on start pages"
    );
    let answer = crate::navigator::checklists::answer(
        bench.suite.checks.lists(),
        &bench.stack.navigator.as_ref().unwrap().checklists,
        sim3x_navigator::ChecklistAsk::Menu {
            at: ChecklistAt::default(),
        },
    );
    assert!(!answer.any_checked_all);
}
