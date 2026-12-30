//! Electronic checklists from the datacard (190-01004-03 Rev. P, sec. 14.9).
//!
//! The unit keeps no copy of the checklist file and no unbounded tick matrix in memory: it asks
//! the host for the visible window of the active checklist, group list, or checklist list, and
//! emits one-shot [`ChecklistRequest`] actions to toggle or clear ticks. All selection and tick
//! state is cleared on a power cycle.

use sim3x_lines::Refused;

use crate::home::UtilityPage;
use crate::navigator::Navigator;
use crate::scroll::Scroll;
use crate::text::Text;

/// Rows shown at once in the checklist viewer and selection lists (figs. 14-53 and 14-54).
pub const CHECKLIST_ROWS: usize = 3;
/// Characters reserved for a checklist group name or checklist title.
pub const CHECKLIST_NAME_PLACES: usize = 32;
/// Characters reserved for a checklist challenge or read-only line.
pub const CHECKLIST_TEXT_PLACES: usize = 48;
/// Characters reserved for a checklist item response.
pub const CHECKLIST_RESPONSE_PLACES: usize = 24;

/// Which checklist group and checklist are selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ChecklistAt {
    /// Group index.
    pub group: usize,
    /// Checklist index within that group.
    pub list: usize,
}

/// Which checklist page is open under Utilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChecklistPage {
    /// The active checklist viewer (fig. 14-54).
    List(Scroll),
    /// The checklist menu (fig. 14-52).
    Menu,
    /// Selecting a checklist group (fig. 14-53 style).
    Groups(Scroll),
    /// Selecting a checklist within the active group (fig. 14-53).
    Lists(Scroll),
}

/// A touch on one of the checklist pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChecklistTouch {
    /// 'Menu' on the viewer.
    Menu,
    /// Toggles completion of item `index` in the active checklist.
    Toggle(usize),
    /// 'Go to Next Checklist' on the viewer.
    Next,
    /// 'Group' on the menu.
    Groups,
    /// 'Checklist' on the menu.
    Lists,
    /// Selects group `index`.
    ChooseGroup(usize),
    /// Selects checklist `index` in the active group.
    ChooseList(usize),
    /// 'Clear Current Checklist' on the menu.
    ClearCurrent,
    /// 'Clear All Checklists' on the menu.
    ClearAll,
}

/// What the navigator asks the host to supply for the visible checklist page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecklistAsk {
    /// Rows of the active checklist starting at `from`.
    List {
        /// Active checklist.
        at: ChecklistAt,
        /// First item index in view.
        from: usize,
    },
    /// Summary of the active group, checklist, and clear-button availability.
    Menu {
        /// Active checklist.
        at: ChecklistAt,
    },
    /// Checklist groups starting at `from`.
    Groups {
        /// Active checklist.
        at: ChecklistAt,
        /// First group index in view.
        from: usize,
    },
    /// Checklists in `at.group` starting at `from`.
    Lists {
        /// Active checklist.
        at: ChecklistAt,
        /// First checklist index in view.
        from: usize,
    },
}

/// Kind and completion state of one checklist row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecklistLineKind {
    /// A checkable challenge/response item.
    Check {
        /// Whether this item is completed.
        checked: bool,
    },
    /// A section heading.
    Heading,
    /// A warning line.
    Warning,
    /// A caution line.
    Caution,
    /// A note line.
    Note,
    /// Plain text.
    Plain,
    /// Blank spacer line.
    Blank,
}

/// One row of a checklist supplied by the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChecklistLine {
    /// Item index within the active checklist.
    pub index: usize,
    /// Line kind and completion state.
    pub kind: ChecklistLineKind,
    /// Challenge or read-only text.
    pub text: Text<CHECKLIST_TEXT_PLACES>,
    /// Response text for checkable items.
    pub response: Text<CHECKLIST_RESPONSE_PLACES>,
}

/// One row of a group or checklist selection list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChecklistChoice {
    /// Index of the group or checklist.
    pub index: usize,
    /// Display name.
    pub name: Text<CHECKLIST_NAME_PLACES>,
    /// Whether this choice is currently active.
    pub selected: bool,
}

/// Host answer to [`Navigator::asks_checklists`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChecklistAnswer {
    /// The question this answer corresponds to.
    pub ask: ChecklistAsk,
    /// Whether a valid checklist file is loaded.
    pub has_file: bool,
    /// Active group name.
    pub group_name: Text<CHECKLIST_NAME_PLACES>,
    /// Active checklist title.
    pub list_title: Text<CHECKLIST_NAME_PLACES>,
    /// Total number of groups in the file.
    pub group_count: usize,
    /// Total number of checklists in the active group.
    pub list_count: usize,
    /// Total number of lines in the active checklist.
    pub total_items: usize,
    /// Number of checkable items in the active checklist.
    pub checkable_count: usize,
    /// Number of completed items in the active checklist.
    pub checked_count: usize,
    /// Whether any item in any checklist is completed.
    pub any_checked_all: bool,
    /// The next checklist after the active one, if any.
    pub next: Option<ChecklistAt>,
    /// Visible rows for [`ChecklistAsk::List`].
    pub lines: [Option<ChecklistLine>; CHECKLIST_ROWS],
    /// Visible rows for [`ChecklistAsk::Groups`] or [`ChecklistAsk::Lists`].
    pub choices: [Option<ChecklistChoice>; CHECKLIST_ROWS],
}

impl ChecklistAnswer {
    /// An empty answer for when no valid checklist file is present.
    pub const fn empty(ask: ChecklistAsk) -> Self {
        Self {
            ask,
            has_file: false,
            group_name: Text::EMPTY,
            list_title: Text::EMPTY,
            group_count: 0,
            list_count: 0,
            total_items: 0,
            checkable_count: 0,
            checked_count: 0,
            any_checked_all: false,
            next: None,
            lines: [None; CHECKLIST_ROWS],
            choices: [None; CHECKLIST_ROWS],
        }
    }
}

/// One-shot tick modification requested by the navigator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecklistRequest {
    /// Toggle completion of one checkable item.
    Toggle {
        /// Active checklist.
        at: ChecklistAt,
        /// Item index.
        item: usize,
    },
    /// Clear all ticks in one checklist.
    Clear {
        /// Checklist to clear.
        at: ChecklistAt,
    },
    /// Clear all ticks across every checklist.
    ClearAll,
}

impl Navigator {
    /// What the open checklist page wants from the host, if any.
    pub fn asks_checklists(&self) -> Option<ChecklistAsk> {
        let crate::pages::Page::Utilities(UtilityPage::Checklist(page)) = self.shown() else {
            return None;
        };
        let at = self.session.checklist_at;
        let answer = self.inputs.checklists();
        Some(match page {
            ChecklistPage::List(scroll) => {
                let total = answer.map_or(0, |a| a.total_items);
                ChecklistAsk::List {
                    at,
                    from: scroll.first(total, CHECKLIST_ROWS),
                }
            }
            ChecklistPage::Menu => ChecklistAsk::Menu { at },
            ChecklistPage::Groups(scroll) => {
                let total = answer.map_or(0, |a| a.group_count);
                ChecklistAsk::Groups {
                    at,
                    from: scroll.first(total, CHECKLIST_ROWS),
                }
            }
            ChecklistPage::Lists(scroll) => {
                let total = answer.map_or(0, |a| a.list_count);
                ChecklistAsk::Lists {
                    at,
                    from: scroll.first(total, CHECKLIST_ROWS),
                }
            }
        })
    }

    /// Takes the pending checklist mutation request, if any.
    pub const fn take_checklist_request(&mut self) -> Option<ChecklistRequest> {
        self.session.checklist_request.take()
    }

    pub(super) fn checklist_rows(&self, page: ChecklistPage) -> [usize; 2] {
        let answer = self.inputs.checklists();
        let rows = match page {
            ChecklistPage::List(_) => answer.map_or(0, |a| a.total_items),
            ChecklistPage::Groups(_) => answer.map_or(0, |a| a.group_count),
            ChecklistPage::Lists(_) => answer.map_or(0, |a| a.list_count),
            ChecklistPage::Menu => return [0; 2],
        };
        [rows, CHECKLIST_ROWS]
    }

    pub(super) fn touch_checklists(
        &mut self,
        page: ChecklistPage,
        touch: ChecklistTouch,
    ) -> Result<(), Refused> {
        let at = self.session.checklist_at;
        let answer = self.inputs.checklists().copied();
        match (page, touch) {
            (ChecklistPage::List(_), ChecklistTouch::Menu) => {
                self.open_utility(UtilityPage::Checklist(ChecklistPage::Menu));
            }
            (ChecklistPage::List(_), ChecklistTouch::Toggle(item)) => {
                self.session.checklist_request = Some(ChecklistRequest::Toggle { at, item });
            }
            (ChecklistPage::List(_), ChecklistTouch::Next) => {
                let next = answer.and_then(|a| a.next).ok_or(Refused::KeyInhibited)?;
                self.session.checklist_at = next;
                self.show_utility(UtilityPage::Checklist(ChecklistPage::List(
                    Scroll::default(),
                )));
            }
            (ChecklistPage::Menu, ChecklistTouch::Groups)
                if answer.is_some_and(|a| a.group_count > 0) =>
            {
                let scroll = Scroll::round(Some(at.group));
                self.open_utility(UtilityPage::Checklist(ChecklistPage::Groups(scroll)));
            }
            (ChecklistPage::Menu, ChecklistTouch::Lists)
                if answer.is_some_and(|a| a.list_count > 0) =>
            {
                let scroll = Scroll::round(Some(at.list));
                self.open_utility(UtilityPage::Checklist(ChecklistPage::Lists(scroll)));
            }
            (ChecklistPage::Menu, ChecklistTouch::ClearCurrent)
                if answer.is_some_and(|a| a.checked_count > 0) =>
            {
                self.session.checklist_request = Some(ChecklistRequest::Clear { at });
            }
            (ChecklistPage::Menu, ChecklistTouch::ClearAll)
                if answer.is_some_and(|a| a.any_checked_all) =>
            {
                self.session.checklist_request = Some(ChecklistRequest::ClearAll);
            }
            (ChecklistPage::Groups(_), ChecklistTouch::ChooseGroup(group))
                if answer.is_some_and(|a| group < a.group_count) =>
            {
                self.session.checklist_at = ChecklistAt { group, list: 0 };
                self.session.pages.back();
            }
            (ChecklistPage::Lists(_), ChecklistTouch::ChooseList(list))
                if answer.is_some_and(|a| list < a.list_count) =>
            {
                self.session.checklist_at.list = list;
                self.show_utility(UtilityPage::Checklist(ChecklistPage::List(
                    Scroll::default(),
                )));
            }
            _ => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }
}
