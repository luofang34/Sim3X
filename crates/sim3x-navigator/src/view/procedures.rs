//! What stands on the pages with procedures (190-01004-03 Rev. P, sec. 6).

use crate::navigator::Navigator;
use crate::pages::Page;
use crate::procedures::{
    FlyKey, LoadedProcedure, OptionKey, Procedure, ProcedureKind, ProcedureList, ProcedurePage,
    ProcedureRow, Selection, SelectionKey, Transition, WindowKey,
};
use crate::scroll::Scroll;
use crate::text::Text;
use crate::view::LINES_IN_VIEW;

/// A page with procedures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProceduresView {
    /// Those in the plan (fig. 6-2).
    Overview(OverviewView),
    /// The page on which one is put together (fig. 6-5, 6-12 and 6-18).
    Selection(SelectionView),
    /// A list for that (fig. 6-3, 6-4, 6-17 and 6-19).
    List(ProcedureListView),
    /// What can be done with one in the plan (fig. 6-22).
    Options(OptionsView),
    /// The question before it is taken out.
    Removes(ProcedureKind, Option<LoadedProcedure>),
}

/// The page with the procedures in the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverviewView {
    /// The key of each kind, with the one that is in the plan.
    pub kinds: [(ProcedureKind, Option<LoadedProcedure>); ProcedureKind::ALL.len()],
    /// The keys that have the approach flown, and whether they do anything now.
    pub keys: [(FlyKey, bool); FlyKey::ALL.len()],
}

impl OverviewView {
    /// Its title.
    pub const TITLE: &str = "Procedures";
}

/// The page on which a procedure is put together.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelectionView {
    /// What it is.
    pub kind: ProcedureKind,
    /// Its airport.
    pub airport: Option<Text<8>>,
    /// It, once it was chosen.
    pub chosen: Option<Procedure>,
    /// Where it is joined or left.
    pub transition: Option<Transition>,
    /// Its keys, as they stand on the page, and whether they do anything now.
    pub keys: [(SelectionKey, bool); SelectionKey::ALL.len()],
}

/// The part of a list that is in view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcedureListView {
    /// What it lists.
    pub list: ProcedureList,
    /// The procedure whose transitions they are.
    pub of: Option<Procedure>,
    /// Those in view, and whether each is the chosen one.
    pub lines: [Option<(ProcedureRow, bool)>; LINES_IN_VIEW],
}

/// What can be done with a procedure in the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OptionsView {
    /// What it is.
    pub kind: ProcedureKind,
    /// The keys that are there, and whether they do anything now.
    pub keys: [Option<(OptionKey, bool)>; OptionKey::ALL.len()],
}

/// What is asked at the missed approach point, over whatever page there is (fig. 6-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissedView {
    /// Its keys, from the left.
    pub keys: [WindowKey; WindowKey::ALL.len()],
}

impl MissedView {
    /// Its title, in two lines.
    pub const TITLE: &str = "Missed Approach\nWaypoint Reached";
    /// What stands under it.
    pub const TEXT: &str = "Automatic Waypoint Sequencing\nSuspended";
}

impl Navigator {
    pub(super) fn window(&self) -> Option<MissedView> {
        self.asks_missed().then_some(MissedView {
            keys: WindowKey::ALL,
        })
    }

    pub(super) fn procedures_view(&self, page: ProcedurePage) -> ProceduresView {
        match page {
            ProcedurePage::Overview => {
                let procedures = self.procedures();
                ProceduresView::Overview(OverviewView {
                    kinds: ProcedureKind::ALL.map(|kind| (kind, procedures.loaded(kind))),
                    keys: FlyKey::ALL.map(|key| (key, self.can_fly(key))),
                })
            }
            ProcedurePage::Selection(selection) => ProceduresView::Selection(SelectionView {
                kind: selection.kind,
                airport: selection.airport,
                chosen: selection.chosen,
                transition: selection.transition,
                keys: SelectionKey::ALL.map(|key| (key, self.selection_key_works(&selection, key))),
            }),
            ProcedurePage::List(list, scroll) => {
                ProceduresView::List(self.procedure_list_view(list, scroll))
            }
            ProcedurePage::Options(kind) => ProceduresView::Options(OptionsView {
                kind,
                keys: OptionKey::ALL.map(|key| {
                    let is_there =
                        kind == ProcedureKind::Approach || !matches!(key, OptionKey::Fly(_));
                    is_there.then(|| (key, self.option_key_works(kind, key)))
                }),
            }),
            ProcedurePage::Removes(kind) => {
                ProceduresView::Removes(kind, self.procedures().loaded(kind))
            }
        }
    }

    fn procedure_list_view(&self, list: ProcedureList, scroll: Scroll) -> ProcedureListView {
        let selection = match self.session.pages.beneath() {
            Some(Page::Procedures(ProcedurePage::Selection(selection))) => Some(selection),
            _ => None,
        };
        let is_chosen = |row: &ProcedureRow| {
            selection.is_some_and(
                |Selection {
                     chosen, transition, ..
                 }| match row {
                    ProcedureRow::Procedure(row) => {
                        chosen.is_some_and(|chosen: Procedure| chosen.key == row.key)
                    }
                    ProcedureRow::Transition(row) => transition == Some(*row),
                },
            )
        };
        ProcedureListView {
            list,
            of: selection
                .and_then(|selection| selection.chosen)
                .filter(|_| matches!(list, ProcedureList::Transitions { .. })),
            lines: core::array::from_fn(|line| {
                let row = self.procedure_row(scroll, line)?;
                Some((row, is_chosen(&row)))
            }),
        }
    }
}
