//! Electronic checklist screenshots (190-01004-03 Rev. P, figs. 14-52 to 14-54).

use sim3x_navigator::{
    CHECKLIST_ROWS, ChecklistAnswer, ChecklistAsk, ChecklistAt, ChecklistChoice, ChecklistLine,
    ChecklistLineKind, ChecklistTouch, HomeKey, PageAnswer, Text, Touch, UtilityKey, UtilityTouch,
};

use super::Shots;
use super::bench::Bench;
use super::planning::then;

const fn touch(touch: ChecklistTouch) -> Touch {
    Touch::Utility(UtilityTouch::Checklist(touch))
}

fn sample(ask: ChecklistAsk, finished: bool) -> ChecklistAnswer {
    ChecklistAnswer {
        ask,
        has_file: true,
        group_name: Text::new("Normal").unwrap(),
        list_title: Text::new("Before Start").unwrap(),
        group_count: 2,
        list_count: 3,
        total_items: 3,
        checkable_count: 2,
        checked_count: if finished { 2 } else { 1 },
        any_checked_all: true,
        next: Some(ChecklistAt { group: 0, list: 1 }),
        lines: [
            Some(ChecklistLine {
                index: 0,
                kind: ChecklistLineKind::Check { checked: true },
                text: Text::new("Boost Pumps").unwrap(),
                response: Text::new("On").unwrap(),
            }),
            Some(ChecklistLine {
                index: 1,
                kind: ChecklistLineKind::Plain,
                text: Text::new("-- Clear to Start --").unwrap(),
                response: Text::EMPTY,
            }),
            Some(ChecklistLine {
                index: 2,
                kind: ChecklistLineKind::Check { checked: finished },
                text: Text::new("Beacon Light").unwrap(),
                response: Text::new("On").unwrap(),
            }),
        ],
        choices: [
            Some(ChecklistChoice {
                index: 0,
                name: Text::new("Before Start").unwrap(),
                selected: false,
            }),
            Some(ChecklistChoice {
                index: 1,
                name: Text::new("After Start").unwrap(),
                selected: true,
            }),
            Some(ChecklistChoice {
                index: 2,
                name: Text::new("Departure").unwrap(),
                selected: false,
            }),
        ],
    }
}

fn feed(mut bench: Bench, finished: bool) -> Bench {
    let ask = bench.unit.asks_checklists().unwrap();
    bench.inputs.page = Some(PageAnswer::Checklists(sample(ask, finished)));
    bench.unit.step(&bench.inputs, 0.1);
    assert_eq!(CHECKLIST_ROWS, 3);
    bench
}

fn opened() -> Bench {
    let key = Touch::Utility(UtilityTouch::Key(UtilityKey::Checklists));
    feed(
        then(Bench::new(), &[Touch::Home(HomeKey::Utilities), key]),
        true,
    )
}

pub(super) const fn name(page: &sim3x_navigator::ChecklistsView) -> &'static str {
    match page {
        sim3x_navigator::ChecklistsView::List(_) => "checklists",
        sim3x_navigator::ChecklistsView::Menu(_) => "checklists_menu",
        sim3x_navigator::ChecklistsView::Groups(_) => "checklists_groups",
        sim3x_navigator::ChecklistsView::Lists(_) => "checklists_lists",
    }
}

pub(super) fn shots() -> Shots {
    let viewer = opened();
    let menu = feed(then(opened(), &[touch(ChecklistTouch::Menu)]), false);
    let select = feed(
        then(
            feed(then(opened(), &[touch(ChecklistTouch::Menu)]), false),
            &[touch(ChecklistTouch::Lists)],
        ),
        false,
    );
    vec![
        ("checklist_viewer".to_owned(), viewer),
        ("checklist_menu".to_owned(), menu),
        ("checklist_select".to_owned(), select),
    ]
}
