//! Electronic checklists state for the navigator (190-01004-03 Rev. P, sec. 14.9).
//!
//! Checklist definitions come from the display's loaded datacard file (`suite.checks.lists()`),
//! while completion ticks stay independent per unit and are cleared whenever the navigator loses
//! power.

use alloc::vec;
use alloc::vec::Vec;

use sim3x_avionics::checklists::{CheckItem, Checklists, Tone};
use sim3x_navigator::{
    CHECKLIST_ROWS, ChecklistAnswer, ChecklistAsk, ChecklistAt, ChecklistChoice, ChecklistLine,
    ChecklistLineKind, ChecklistRequest, Text,
};

/// Per-unit completion ticks for the navigator's checklist viewer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct ChecklistState {
    /// Expected number of items per list per group, to detect a replaced card file.
    shape: Vec<Vec<usize>>,
    /// Completion flags mirroring `shape`.
    ticked: Vec<Vec<Vec<bool>>>,
}

impl ChecklistState {
    /// Clears all ticks (e.g. on power cycle).
    pub(crate) fn clear(&mut self) {
        self.ticked
            .iter_mut()
            .flatten()
            .for_each(|list| list.fill(false));
    }

    /// Ensures the tick storage matches `lists`; resets ticks if the card file changed.
    fn sync(&mut self, lists: &Checklists) {
        let shape: Vec<Vec<usize>> = lists
            .groups
            .iter()
            .map(|group| group.lists.iter().map(|list| list.items.len()).collect())
            .collect();
        if self.shape == shape {
            return;
        }
        self.ticked = shape
            .iter()
            .map(|group| group.iter().map(|&len| vec![false; len]).collect())
            .collect();
        self.shape = shape;
    }

    /// Applies a navigator mutation request against the active card file.
    pub(crate) fn apply(&mut self, lists: &Checklists, request: ChecklistRequest) {
        self.sync(lists);
        match request {
            ChecklistRequest::Toggle { at, item } => {
                let is_check = lists
                    .groups
                    .get(at.group)
                    .and_then(|group| group.lists.get(at.list))
                    .and_then(|list| list.items.get(item))
                    .is_some_and(|line| matches!(line, CheckItem::Check { .. }));
                if is_check
                    && let Some(flag) = self
                        .ticked
                        .get_mut(at.group)
                        .and_then(|group| group.get_mut(at.list))
                        .and_then(|list| list.get_mut(item))
                {
                    *flag = !*flag;
                }
            }
            ChecklistRequest::Clear { at } => {
                if let Some(list) = self
                    .ticked
                    .get_mut(at.group)
                    .and_then(|group| group.get_mut(at.list))
                {
                    list.fill(false);
                }
            }
            ChecklistRequest::ClearAll => self.clear(),
        }
    }

    fn is_ticked(&self, lists: &Checklists, at: ChecklistAt, item: usize) -> bool {
        if !self.matches(lists) {
            return false;
        }
        self.ticked
            .get(at.group)
            .and_then(|group| group.get(at.list))
            .and_then(|list| list.get(item))
            .copied()
            .unwrap_or(false)
    }

    fn any_ticked_all(&self, lists: &Checklists) -> bool {
        if !self.matches(lists) {
            return false;
        }
        self.ticked.iter().flatten().flatten().any(|&tick| tick)
    }

    fn matches(&self, lists: &Checklists) -> bool {
        self.shape.len() == lists.groups.len()
            && self.shape.iter().zip(&lists.groups).all(|(lens, group)| {
                lens.len() == group.lists.len()
                    && lens
                        .iter()
                        .zip(&group.lists)
                        .all(|(&len, list)| len == list.items.len())
            })
    }
}

/// Builds the host answer for an open navigator checklist page.
pub(crate) fn answer(
    lists: Option<&Checklists>,
    state: &ChecklistState,
    ask: ChecklistAsk,
) -> ChecklistAnswer {
    let Some(lists) = lists else {
        return ChecklistAnswer::empty(ask);
    };
    let at = match ask {
        ChecklistAsk::List { at, .. }
        | ChecklistAsk::Menu { at }
        | ChecklistAsk::Groups { at, .. }
        | ChecklistAsk::Lists { at, .. } => at,
    };
    let group = lists.groups.get(at.group);
    let list = group.and_then(|g| g.lists.get(at.list));
    let (checkable_count, checked_count) = list.map_or((0, 0), |list| {
        list.items
            .iter()
            .enumerate()
            .fold((0usize, 0usize), |(total, done), (idx, item)| {
                if matches!(item, CheckItem::Check { .. }) {
                    let ticked = state.is_ticked(lists, at, idx);
                    (
                        total.wrapping_add(1),
                        if ticked { done.wrapping_add(1) } else { done },
                    )
                } else {
                    (total, done)
                }
            })
    });
    let mut result = ChecklistAnswer {
        ask,
        has_file: true,
        group_name: group.map_or(Text::EMPTY, |g| cut(&g.name)),
        list_title: list.map_or(Text::EMPTY, |l| cut(&l.title)),
        group_count: lists.groups.len(),
        list_count: group.map_or(0, |g| g.lists.len()),
        total_items: list.map_or(0, |l| l.items.len()),
        checkable_count,
        checked_count,
        any_checked_all: state.any_ticked_all(lists),
        next: next_checklist(lists, at),
        lines: [None; CHECKLIST_ROWS],
        choices: [None; CHECKLIST_ROWS],
    };
    fill_window(&mut result, lists, state, ask);
    result
}

fn fill_window(
    result: &mut ChecklistAnswer,
    lists: &Checklists,
    state: &ChecklistState,
    ask: ChecklistAsk,
) {
    match ask {
        ChecklistAsk::List { at, from } => {
            if let Some(list) = lists
                .groups
                .get(at.group)
                .and_then(|group| group.lists.get(at.list))
            {
                let items = list.items.iter().enumerate().skip(from);
                for (slot, (index, item)) in result.lines.iter_mut().zip(items) {
                    let checked = state.is_ticked(lists, at, index);
                    *slot = Some(convert_line(index, item, checked));
                }
            }
        }
        ChecklistAsk::Groups { at, from } => {
            let groups = lists.groups.iter().enumerate().skip(from);
            for (slot, (index, group)) in result.choices.iter_mut().zip(groups) {
                *slot = Some(ChecklistChoice {
                    index,
                    name: cut(&group.name),
                    selected: index == at.group,
                });
            }
        }
        ChecklistAsk::Lists { at, from } => {
            if let Some(group) = lists.groups.get(at.group) {
                let rows = group.lists.iter().enumerate().skip(from);
                for (slot, (index, list)) in result.choices.iter_mut().zip(rows) {
                    *slot = Some(ChecklistChoice {
                        index,
                        name: cut(&list.title),
                        selected: index == at.list,
                    });
                }
            }
        }
        ChecklistAsk::Menu { .. } => {}
    }
}

fn convert_line(index: usize, item: &CheckItem, checked: bool) -> ChecklistLine {
    match item {
        CheckItem::Check {
            challenge,
            response,
            ..
        } => ChecklistLine {
            index,
            kind: ChecklistLineKind::Check { checked },
            text: cut(challenge),
            response: response.as_deref().map_or(Text::EMPTY, cut),
        },
        CheckItem::Words { tone, words, .. } => ChecklistLine {
            index,
            kind: match tone {
                Tone::Heading => ChecklistLineKind::Heading,
                Tone::Warning => ChecklistLineKind::Warning,
                Tone::Caution => ChecklistLineKind::Caution,
                Tone::Note => ChecklistLineKind::Note,
                Tone::Plain => ChecklistLineKind::Plain,
            },
            text: cut(words),
            response: Text::EMPTY,
        },
        CheckItem::Blank => ChecklistLine {
            index,
            kind: ChecklistLineKind::Blank,
            text: Text::EMPTY,
            response: Text::EMPTY,
        },
    }
}

fn next_checklist(lists: &Checklists, at: ChecklistAt) -> Option<ChecklistAt> {
    let group = lists.groups.get(at.group)?;
    let next_list = at.list.wrapping_add(1);
    if next_list < group.lists.len() {
        return Some(ChecklistAt {
            group: at.group,
            list: next_list,
        });
    }
    lists
        .groups
        .iter()
        .enumerate()
        .skip(at.group.wrapping_add(1))
        .find(|(_, group)| !group.lists.is_empty())
        .map(|(group, _)| ChecklistAt { group, list: 0 })
}

fn cut<const N: usize>(text: &str) -> Text<N> {
    let mut cleaned = alloc::string::String::new();
    for ch in text.chars() {
        if cleaned.len() >= N {
            break;
        }
        let byte = if ch == ' ' || ch.is_ascii_graphic() {
            ch
        } else {
            ' '
        };
        cleaned.push(byte);
    }
    Text::new(&cleaned).unwrap_or(Text::EMPTY)
}
