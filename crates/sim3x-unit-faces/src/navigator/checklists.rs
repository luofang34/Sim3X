//! Electronic checklist pages (190-01004-03 Rev. P, sec. 14.9, figs. 14-52 to 14-54).

use sim_glass::{Canvas, PageCaps, Rect, Theme, pt};
use sim3x_navigator::{
    ChecklistChoiceView, ChecklistLine, ChecklistLineKind, ChecklistMenuView, ChecklistTouch,
    ChecklistView, ChecklistsView, Touch, UtilitiesView, UtilityTouch,
};

use super::entries::{GAP, ROWS, row};
use super::keys::{Key, Look};
use super::measured::measured;
use super::settings::title;
use crate::faces::bold;

/// Scrollable 3-row area of the checklist viewer (fig. 14-54).
pub(super) const LIST: Rect = Rect::new(80.0, 28.0, 388.0, 166.0);
/// Bottom completion status and 'Go to Next Checklist' bar (fig. 14-54).
const STATUS: Rect = Rect::new(80.0, 200.0, 388.0, 48.0);
const NEXT_BTN: Rect = Rect::new(280.0, 200.0, 188.0, 48.0);
/// Menu layout (fig. 14-52).
const GROUP_BTN: Rect = Rect::new(80.0, 44.0, 388.0, 62.0);
const LIST_BTN: Rect = Rect::new(80.0, 114.0, 388.0, 62.0);
const CLEAR_CURRENT: Rect = Rect::new(80.0, 190.0, 188.0, 56.0);
const CLEAR_ALL: Rect = Rect::new(280.0, 190.0, 188.0, 56.0);
/// Square checkbox size and horizontal padding.
const CHECK_SIZE: f32 = 24.0;
const PAD: f32 = 10.0;

const fn touch(touch: ChecklistTouch) -> Touch {
    Touch::Utility(UtilityTouch::Checklist(touch))
}

pub(super) fn keys(page: &ChecklistsView) -> Vec<Key> {
    match page {
        ChecklistsView::List(page) => list_keys(page),
        ChecklistsView::Menu(page) => menu_keys(page),
        ChecklistsView::Groups(page) => choice_keys(page, ChecklistTouch::ChooseGroup),
        ChecklistsView::Lists(page) => choice_keys(page, ChecklistTouch::ChooseList),
    }
}

fn list_keys(page: &ChecklistView) -> Vec<Key> {
    if !page.has_file {
        return Vec::new();
    }
    let mut keys = Vec::new();
    for (nth, line) in page.lines.into_iter().enumerate() {
        let Some(line) = line else {
            continue;
        };
        if matches!(line.kind, ChecklistLineKind::Check { .. }) {
            let place = row(LIST, page.lines.len(), nth);
            keys.push(Key::new(
                place,
                Look::Bare,
                touch(ChecklistTouch::Toggle(line.index)),
            ));
        }
    }
    keys.push(
        Key::words(
            NEXT_BTN,
            "Go to Next\nChecklist",
            touch(ChecklistTouch::Next),
        )
        .working(page.has_next),
    );
    keys
}

fn menu_keys(page: &ChecklistMenuView) -> Vec<Key> {
    let group_value = if page.has_file {
        page.group_name.as_str().to_owned()
    } else {
        "____".to_owned()
    };
    let list_value = if page.has_file {
        page.list_title.as_str().to_owned()
    } else {
        "____".to_owned()
    };
    vec![
        Key::new(
            GROUP_BTN,
            Look::Value("Group".to_owned(), group_value),
            touch(ChecklistTouch::Groups),
        )
        .working(page.can_choose_group),
        Key::new(
            LIST_BTN,
            Look::Value("Checklist".to_owned(), list_value),
            touch(ChecklistTouch::Lists),
        )
        .working(page.can_choose_list),
        Key::words(
            CLEAR_CURRENT,
            "Clear Current\nChecklist",
            touch(ChecklistTouch::ClearCurrent),
        )
        .working(page.can_clear_current),
        Key::words(
            CLEAR_ALL,
            "Clear All\nChecklists",
            touch(ChecklistTouch::ClearAll),
        )
        .working(page.can_clear_all),
    ]
}

fn choice_keys(page: &ChecklistChoiceView, pick: fn(usize) -> ChecklistTouch) -> Vec<Key> {
    page.choices
        .into_iter()
        .enumerate()
        .filter_map(|(nth, choice)| {
            let choice = choice?;
            let place = row(ROWS, page.choices.len(), nth);
            let look = Look::Words(choice.name.as_str().to_owned(), choice.selected);
            Some(Key::new(place, look, touch(pick(choice.index))))
        })
        .collect()
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &ChecklistsView) {
    match page {
        ChecklistsView::List(page) => draw_list(canvas, page),
        ChecklistsView::Menu(_) => title(canvas, "Checklist Menu"),
        ChecklistsView::Groups(_) => title(canvas, "Select Group"),
        ChecklistsView::Lists(_) => title(canvas, "Select Checklist"),
    }
}

fn draw_list(canvas: &mut Canvas<'_>, page: &ChecklistView) {
    let heading = if page.has_file && !page.title.is_empty() {
        format!(
            "{} - Checklists: {}",
            UtilitiesView::TITLE,
            page.title.as_str()
        )
    } else {
        format!("{} - Checklists", UtilitiesView::TITLE)
    };
    title(canvas, &heading);
    if !page.has_file {
        let style = bold(PageCaps::ROW, Theme::WHITE);
        canvas.text(LIST.centre(), style, "No Checklists");
        return;
    }
    for (nth, line) in page.lines.into_iter().enumerate() {
        let Some(line) = line else {
            continue;
        };
        let place = row(LIST, page.lines.len(), nth);
        draw_line(canvas, place, &line);
    }
    canvas.fill(
        Rect::new(STATUS.x, STATUS.y - GAP, STATUS.w, 1.0),
        Theme::FRAME,
    );
    if page.is_finished {
        let style = bold(PageCaps::SMALL, Theme::GREEN);
        let finished = Rect::new(STATUS.x, STATUS.y, 192.0, STATUS.h);
        measured(
            canvas,
            finished.centre(),
            style,
            finished.w - PAD,
            "CHECKLIST IS FINISHED",
        );
    }
}

fn draw_line(canvas: &mut Canvas<'_>, place: Rect, line: &ChecklistLine) {
    match line.kind {
        ChecklistLineKind::Check { checked } => draw_check_row(canvas, place, line, checked),
        ChecklistLineKind::Blank => {}
        kind => {
            let colour = match kind {
                ChecklistLineKind::Heading => Theme::CYAN,
                ChecklistLineKind::Warning => Theme::RED,
                ChecklistLineKind::Caution => Theme::YELLOW,
                ChecklistLineKind::Note => Theme::LABEL,
                _ => Theme::WHITE,
            };
            let style = bold(PageCaps::SMALL, colour);
            measured(
                canvas,
                place.centre(),
                style,
                place.w - 2.0 * PAD,
                line.text.as_str(),
            );
        }
    }
}

fn draw_check_row(canvas: &mut Canvas<'_>, place: Rect, line: &ChecklistLine, checked: bool) {
    let box_y = place.y + (place.h - CHECK_SIZE) * 0.5;
    let check_box = Rect::new(place.x + PAD, box_y, CHECK_SIZE, CHECK_SIZE);
    let ink = if checked { Theme::GREEN } else { Theme::WHITE };
    canvas.frame(check_box, 1.5, ink);
    if checked {
        let left = pt(check_box.x + 5.0, check_box.y + 12.0);
        let bottom = pt(check_box.x + 10.0, check_box.y + 18.0);
        let top = pt(check_box.x + 19.0, check_box.y + 6.0);
        canvas.line(left, bottom, 2.5, Theme::GREEN);
        canvas.line(bottom, top, 2.5, Theme::GREEN);
    }
    let text_x = check_box.x + check_box.w + PAD;
    let mid_y = place.centre().y;
    let room = place.x + place.w - PAD - text_x;
    if line.response.is_empty() {
        let style = bold(PageCaps::SMALL, ink).left();
        measured(canvas, pt(text_x, mid_y), style, room, line.text.as_str());
        return;
    }
    let response_room = (room * 0.36).min(120.0);
    let challenge_room = (room - response_room - 8.0).max(40.0);
    let left_style = bold(PageCaps::SMALL, ink).left();
    measured(
        canvas,
        pt(text_x, mid_y),
        left_style,
        challenge_room,
        line.text.as_str(),
    );
    let right_style = bold(PageCaps::SMALL, ink).right();
    measured(
        canvas,
        pt(place.x + place.w - PAD, mid_y),
        right_style,
        response_room,
        line.response.as_str(),
    );
}
