//! Electronic checklists on the navigator (190-01004-03 Rev. P, sec. 14.9).

use crate::home::{
    CHECKLIST_ROWS, ChecklistAnswer, ChecklistAsk, ChecklistAt, ChecklistChoice, ChecklistLine,
    ChecklistLineKind, ChecklistRequest, ChecklistTouch,
};
use crate::inputs::PageAnswer;
use crate::view::{ChecklistsView, PageView, UtilitiesView};
use crate::{HomeKey, Text, Touch, UtilityKey, UtilityTouch};

use super::*;

fn open() -> Bench {
    let mut bench = Bench::new();
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    bench
        .touch(Touch::Utility(UtilityTouch::Key(UtilityKey::Checklists)))
        .unwrap();
    bench
}

fn answer(ask: ChecklistAsk, checked: bool, any_checked_all: bool) -> ChecklistAnswer {
    ChecklistAnswer {
        ask,
        has_file: true,
        group_name: Text::new("Normal").unwrap(),
        list_title: Text::new("Before Start").unwrap(),
        group_count: 2,
        list_count: 3,
        total_items: 4,
        checkable_count: 1,
        checked_count: usize::from(checked),
        any_checked_all,
        next: Some(ChecklistAt { group: 0, list: 1 }),
        lines: [
            Some(ChecklistLine {
                index: 0,
                kind: ChecklistLineKind::Check { checked },
                text: Text::new("Boost Pumps").unwrap(),
                response: Text::new("On").unwrap(),
            }),
            Some(ChecklistLine {
                index: 1,
                kind: ChecklistLineKind::Plain,
                text: Text::new("-- Clear to Start --").unwrap(),
                response: Text::EMPTY,
            }),
            None,
        ],
        choices: [
            Some(ChecklistChoice {
                index: 0,
                name: Text::new("Normal").unwrap(),
                selected: true,
            }),
            Some(ChecklistChoice {
                index: 1,
                name: Text::new("Emergency").unwrap(),
                selected: false,
            }),
            None,
        ],
    }
}

fn feed(bench: &mut Bench, checked: bool, any_checked_all: bool) {
    let ask = bench.unit.asks_checklists().unwrap();
    bench.inputs.page = Some(PageAnswer::Checklists(answer(
        ask,
        checked,
        any_checked_all,
    )));
    bench.wait(STEP_S);
}

fn checklist(touch: ChecklistTouch) -> Touch {
    Touch::Utility(UtilityTouch::Checklist(touch))
}

#[test]
fn viewer_toggles_items_advances_and_clears_on_power_cycle() {
    let mut bench = open();
    feed(&mut bench, false, false);
    assert_eq!(
        bench.unit.asks_checklists(),
        Some(ChecklistAsk::List {
            at: ChecklistAt { group: 0, list: 0 },
            from: 0,
        })
    );
    bench.touch(checklist(ChecklistTouch::Toggle(0))).unwrap();
    assert_eq!(
        bench.unit.take_checklist_request(),
        Some(ChecklistRequest::Toggle {
            at: ChecklistAt { group: 0, list: 0 },
            item: 0,
        })
    );
    feed(&mut bench, true, true);
    let PageView::Utilities(UtilitiesView::Checklists(ChecklistsView::List(view))) =
        bench.view().page
    else {
        panic!("expected checklist viewer");
    };
    assert!(view.is_finished && view.has_next);
    assert_eq!(view.lines.len(), CHECKLIST_ROWS);

    bench.touch(checklist(ChecklistTouch::Next)).unwrap();
    assert_eq!(
        bench.unit.asks_checklists(),
        Some(ChecklistAsk::List {
            at: ChecklistAt { group: 0, list: 1 },
            from: 0,
        })
    );

    bench.inputs.is_fed = false;
    bench.wait(STEP_S);
    bench.inputs.is_fed = true;
    bench.wait(STEP_S);
    assert_eq!(bench.unit.take_checklist_request(), None);
}

#[test]
fn menu_selects_group_list_and_gates_clear_buttons() {
    let mut bench = open();
    feed(&mut bench, false, true);
    bench.touch(checklist(ChecklistTouch::Menu)).unwrap();
    feed(&mut bench, false, true);
    let PageView::Utilities(UtilitiesView::Checklists(ChecklistsView::Menu(menu))) =
        bench.view().page
    else {
        panic!("expected checklist menu");
    };
    assert!(!menu.can_clear_current && menu.can_clear_all);
    assert_eq!(
        bench
            .unit
            .act(Action::Touch(checklist(ChecklistTouch::ClearCurrent))),
        Err(Refused::KeyInhibited)
    );
    bench.touch(checklist(ChecklistTouch::ClearAll)).unwrap();
    assert_eq!(
        bench.unit.take_checklist_request(),
        Some(ChecklistRequest::ClearAll)
    );

    bench.touch(checklist(ChecklistTouch::Groups)).unwrap();
    feed(&mut bench, false, false);
    bench
        .touch(checklist(ChecklistTouch::ChooseGroup(1)))
        .unwrap();
    assert_eq!(
        bench.unit.asks_checklists(),
        Some(ChecklistAsk::Menu {
            at: ChecklistAt { group: 1, list: 0 },
        })
    );

    bench.touch(checklist(ChecklistTouch::Lists)).unwrap();
    feed(&mut bench, false, false);
    bench
        .touch(checklist(ChecklistTouch::ChooseList(2)))
        .unwrap();
    assert_eq!(
        bench.unit.asks_checklists(),
        Some(ChecklistAsk::List {
            at: ChecklistAt { group: 1, list: 2 },
            from: 0,
        })
    );
}
