//! What stands on the pages with procedures (190-01004-03 Rev. P, sec. 6).

use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::Page;
use crate::procedures::{
    FlyKey, ForRunway, LoadedProcedure, OptionKey, Procedure, ProcedureKind, ProcedureList,
    ProcedurePage, ProcedureRow, Selection, SelectionKey, Transition, WindowKey,
};
use crate::scroll::Scroll;
use crate::text::Text;
use crate::view::LINES_IN_VIEW;

/// A page with procedures.
#[expect(
    clippy::large_enum_variant,
    reason = "the unit is one value that is copied whole, without a heap"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProceduresView {
    /// Those in the plan (fig. 6-2).
    Overview(OverviewView),
    /// The page on which one is put together (fig. 6-5, 6-12 and 6-18).
    Selection(SelectionView),
    /// A list for that (fig. 6-3, 6-4, 6-17 and 6-19).
    List(ProcedureListView),
    /// The keypad for a channel.
    Channel(ChannelView),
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
    /// The runway that a departure or an arrival is for.
    pub runway: Option<ForRunway>,
    /// Its keys, and whether they do anything now.
    pub keys: [Option<(SelectionKey, bool)>; SelectionKey::ALL.len()],
}

/// The keypad for a channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelView {
    /// What was entered.
    pub entry: NumberEntry,
    /// The approach that has it, or the first of several.
    pub found: Option<Procedure>,
    /// None at the airport has what was entered.
    pub is_unknown: bool,
}

impl ChannelView {
    /// Its title.
    pub const TITLE: &str = "Channel";
    /// What stands under the field when none has it. The words are ours.
    pub const NONE: &str = "Not found";
}

/// The part of a list that is in view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcedureListView {
    /// What it lists.
    pub list: ProcedureList,
    /// The procedure whose transitions or runways they are.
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

/// What is asked over whatever page there is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowView {
    /// What is flown behind the missed approach point (fig. 6-21).
    Missed,
    /// Whether the hold at this fix is flown (sec. 6.7). The guide has no figure of that, so the
    /// words are ours.
    Hold(Text<8>),
}

impl WindowView {
    /// Its keys, from the left.
    pub const fn keys(&self) -> [WindowKey; 2] {
        match self {
            Self::Missed => [WindowKey::Remain, WindowKey::Missed],
            Self::Hold(_) => [WindowKey::FlyHold, WindowKey::SkipHold],
        }
    }

    /// The two lines of its title.
    pub fn title(&self) -> [&str; 2] {
        match self {
            Self::Missed => ["Missed Approach", "Waypoint Reached"],
            Self::Hold(fix) => ["Holding Pattern", fix.as_str()],
        }
    }

    /// The two lines under that.
    pub const fn text(&self) -> [&'static str; 2] {
        match self {
            Self::Missed => ["Automatic Waypoint Sequencing", "Suspended"],
            Self::Hold(_) => ["The approach has a hold.", "Fly it or skip it?"],
        }
    }
}

impl Navigator {
    pub(super) fn procedures_view(&self, page: ProcedurePage) -> ProceduresView {
        match page {
            ProcedurePage::Overview(_) => {
                let procedures = self.procedures();
                ProceduresView::Overview(OverviewView {
                    kinds: ProcedureKind::ALL.map(|kind| (kind, procedures.loaded(kind))),
                    keys: FlyKey::ALL.map(|key| (key, self.can_fly(key))),
                })
            }
            ProcedurePage::Selection(selection) => {
                ProceduresView::Selection(self.selection_view(&selection))
            }
            ProcedurePage::List(list, scroll) => {
                ProceduresView::List(self.procedure_list_view(list, scroll))
            }
            ProcedurePage::Channel(_, entry) => {
                let answer = self.procedure_answer();
                let first = self.procedure_row(Scroll::default(), 0);
                ProceduresView::Channel(ChannelView {
                    entry,
                    found: match first {
                        Some(ProcedureRow::Procedure(found)) => Some(found),
                        _ => None,
                    },
                    is_unknown: answer.is_some_and(|answer| answer.count == 0),
                })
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

    pub(super) fn selection_view(&self, selection: &Selection) -> SelectionView {
        SelectionView {
            kind: selection.kind,
            airport: selection.airport,
            chosen: selection.chosen,
            transition: selection.transition,
            runway: selection.runway,
            keys: SelectionKey::ALL.map(|key| {
                let works = self.selection_key_works(selection, key);
                key.is_for(selection.kind).then_some((key, works))
            }),
        }
    }

    fn procedure_list_view(&self, list: ProcedureList, scroll: Scroll) -> ProcedureListView {
        let selection = match self.session.pages.under() {
            Some(Page::Procedures(ProcedurePage::Selection(selection))) => Some(selection),
            _ => None,
        };
        let is_chosen = |row: &ProcedureRow| {
            selection.is_some_and(
                |Selection {
                     chosen,
                     transition,
                     runway,
                     ..
                 }| match row {
                    ProcedureRow::Procedure(row) => {
                        chosen.is_some_and(|chosen: Procedure| chosen.key == row.key)
                    }
                    ProcedureRow::Transition(row) => transition == Some(*row),
                    ProcedureRow::Runway(row) => runway == Some(*row),
                },
            )
        };
        ProcedureListView {
            list,
            of: selection
                .and_then(|selection| selection.chosen)
                .filter(|_| {
                    matches!(
                        list,
                        ProcedureList::Transitions { .. } | ProcedureList::Runways { .. }
                    )
                }),
            lines: core::array::from_fn(|line| {
                let row = self.procedure_row(scroll, line)?;
                Some((row, is_chosen(&row)))
            }),
        }
    }
}
