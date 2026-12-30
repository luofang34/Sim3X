//! What stands on the electronic checklist pages (190-01004-03 Rev. P, sec. 14.9).

use crate::home::{
    CHECKLIST_NAME_PLACES, CHECKLIST_ROWS, ChecklistChoice, ChecklistLine, ChecklistPage,
};
use crate::navigator::Navigator;
use crate::text::Text;

/// One of the checklist pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecklistsView {
    /// The checklist viewer (fig. 14-54).
    List(ChecklistView),
    /// The checklist menu (fig. 14-52).
    Menu(ChecklistMenuView),
    /// Choosing a checklist group.
    Groups(ChecklistChoiceView),
    /// Choosing a checklist in the active group (fig. 14-53).
    Lists(ChecklistChoiceView),
}

/// The active checklist viewer (fig. 14-54).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChecklistView {
    /// Whether a checklist file is loaded.
    pub has_file: bool,
    /// Active checklist title.
    pub title: Text<CHECKLIST_NAME_PLACES>,
    /// Visible rows.
    pub lines: [Option<ChecklistLine>; CHECKLIST_ROWS],
    /// Whether every checkable item in this checklist is completed.
    pub is_finished: bool,
    /// Whether 'Go to Next Checklist' is available.
    pub has_next: bool,
}

/// The checklist menu (fig. 14-52).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChecklistMenuView {
    /// Whether a checklist file is loaded.
    pub has_file: bool,
    /// Active group name.
    pub group_name: Text<CHECKLIST_NAME_PLACES>,
    /// Active checklist title.
    pub list_title: Text<CHECKLIST_NAME_PLACES>,
    /// Whether 'Group' can be opened.
    pub can_choose_group: bool,
    /// Whether 'Checklist' can be opened.
    pub can_choose_list: bool,
    /// Whether 'Clear Current Checklist' is enabled.
    pub can_clear_current: bool,
    /// Whether 'Clear All Checklists' is enabled.
    pub can_clear_all: bool,
}

/// A group or checklist selection list (fig. 14-53).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChecklistChoiceView {
    /// Visible choices.
    pub choices: [Option<ChecklistChoice>; CHECKLIST_ROWS],
}

impl Navigator {
    pub(super) fn checklists_view(&self, page: ChecklistPage) -> ChecklistsView {
        let answer = self.inputs.checklists();
        match page {
            ChecklistPage::List(_) => ChecklistsView::List(match answer {
                Some(a) if a.has_file => ChecklistView {
                    has_file: true,
                    title: a.list_title,
                    lines: a.lines,
                    is_finished: a.checkable_count > 0 && a.checked_count >= a.checkable_count,
                    has_next: a.next.is_some(),
                },
                _ => ChecklistView {
                    has_file: false,
                    title: Text::EMPTY,
                    lines: [None; CHECKLIST_ROWS],
                    is_finished: false,
                    has_next: false,
                },
            }),
            ChecklistPage::Menu => ChecklistsView::Menu(match answer {
                Some(a) if a.has_file => ChecklistMenuView {
                    has_file: true,
                    group_name: a.group_name,
                    list_title: a.list_title,
                    can_choose_group: a.group_count > 0,
                    can_choose_list: a.list_count > 0,
                    can_clear_current: a.checked_count > 0,
                    can_clear_all: a.any_checked_all,
                },
                _ => ChecklistMenuView {
                    has_file: false,
                    group_name: Text::EMPTY,
                    list_title: Text::EMPTY,
                    can_choose_group: false,
                    can_choose_list: false,
                    can_clear_current: false,
                    can_clear_all: false,
                },
            }),
            ChecklistPage::Groups(_) => ChecklistsView::Groups(ChecklistChoiceView {
                choices: answer.map_or([None; CHECKLIST_ROWS], |a| a.choices),
            }),
            ChecklistPage::Lists(_) => ChecklistsView::Lists(ChecklistChoiceView {
                choices: answer.map_or([None; CHECKLIST_ROWS], |a| a.choices),
            }),
        }
    }
}
