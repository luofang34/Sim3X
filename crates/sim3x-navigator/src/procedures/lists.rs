//! What the unit asks its databases about procedures, and what they answer.

use crate::navigator::Navigator;
use crate::pages::Page;
use crate::scroll::Scroll;
use crate::text::Text;
use crate::view::LINES_IN_VIEW;

use super::{ProcedureKind, ProcedurePage, Selection};

/// Places of the name that the databases have for a procedure.
pub const KEY_PLACES: usize = 12;

/// Rows of a list that the unit is told at once.
pub const PROCEDURE_ROWS: usize = 12;

/// A list that the unit wants to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcedureList {
    /// The procedures of a kind.
    Procedures {
        /// Their airport.
        airport: Text<8>,
        /// What they are.
        kind: ProcedureKind,
    },
    /// Those of every kind (sec. 7.2.3).
    Every {
        /// Their airport.
        airport: Text<8>,
    },
    /// Where one of them can be joined or left.
    Transitions {
        /// Its airport.
        airport: Text<8>,
        /// The name that the databases have for it.
        key: Text<KEY_PLACES>,
    },
    /// The runways that a departure or an arrival is for.
    Runways {
        /// Its airport.
        airport: Text<8>,
        /// The name that the databases have for it.
        key: Text<KEY_PLACES>,
    },
    /// The approaches with a channel. There is one mostly (sec. 6.4).
    Channel {
        /// Their airport.
        airport: Text<8>,
        /// The channel.
        number: u32,
    },
}

/// What the unit wants to know of procedures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcedureQuery {
    /// The list.
    pub list: ProcedureList,
    /// The place in it of the first row that is wanted.
    pub from: usize,
}

/// The answer to that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcedureAnswer {
    /// What was asked. An answer about another list than the page needs is not shown.
    pub query: ProcedureQuery,
    /// How many rows the whole list has.
    pub count: usize,
    /// They, from that place on.
    pub rows: [Option<ProcedureRow>; PROCEDURE_ROWS],
}

/// A row of a list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProcedureRow {
    /// A procedure.
    Procedure(Procedure),
    /// A place where it is joined or left.
    Transition(Transition),
    /// A runway that it is for.
    Runway(ForRunway),
}

/// A procedure of an airport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Procedure {
    /// The name that the databases have for it, unique at its airport.
    pub key: Text<KEY_PLACES>,
    /// What it is.
    pub kind: ProcedureKind,
    /// What it is called.
    pub name: Text<24>,
    /// How well satellites lead along an approach. None if they do not lead at all.
    pub level: Option<Text<12>>,
    /// Its channel, if it has one.
    pub channel: Option<Channel>,
    /// Where it is joined or left as long as the crew chooses nothing else: an approach from
    /// vectors (fig. 6-18), and another where there is no choice.
    pub transition: Option<Transition>,
    /// The runway that a departure or an arrival is for, where there is no choice.
    pub runway: Option<ForRunway>,
}

/// By what the chart of an approach with satellites calls it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Channel {
    /// Five figures.
    pub number: u32,
    /// The name of its path: `W26A`.
    pub ident: Text<4>,
}

/// Where a procedure is joined or left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    /// Its final course is flown to from vectors.
    Vectors,
    /// The fix that is called so.
    Fix(Text<8>),
    /// Nowhere else than it begins or ends itself.
    None,
}

/// The runways that a departure or an arrival is flown for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForRunway {
    /// It is the same for all.
    All,
    /// The one that is called so, as in `RW25`. `RW10B` are both runways 10 (sec. 6.2).
    One(Text<8>),
}

impl ForRunway {
    /// What it is called.
    pub fn as_str(&self) -> &str {
        match self {
            Self::All => "ALL",
            Self::One(ident) => ident.as_str(),
        }
    }
}

impl Transition {
    /// What it is called.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Vectors => "Vectors",
            Self::Fix(ident) => ident.as_str(),
            // The word is ours.
            Self::None => "NONE",
        }
    }
}

impl ProcedureAnswer {
    /// The row at `place` of the whole list, if the unit was told it.
    fn row(&self, place: usize) -> Option<ProcedureRow> {
        let nth = place.checked_sub(self.query.from)?;
        self.rows.get(nth).copied().flatten()
    }
}

impl Navigator {
    /// The list that is shown, or that a key of the page leads to, and where it stands.
    pub(super) fn procedure_list(&self) -> Option<(ProcedureList, Scroll)> {
        match self.session.pages.shown {
            Page::Procedures(ProcedurePage::List(list, scroll)) => Some((list, scroll)),
            Page::Procedures(ProcedurePage::Selection(Selection {
                kind,
                airport: Some(airport),
                chosen: None,
                ..
            })) => {
                let list = ProcedureList::Procedures { airport, kind };
                Some((list, Scroll::default()))
            }
            Page::Procedures(ProcedurePage::Channel(airport, entry)) => {
                let number = entry.value()? as u32;
                Some((
                    ProcedureList::Channel { airport, number },
                    Scroll::default(),
                ))
            }
            _ => None,
        }
    }

    /// What the page that is shown wants to know of procedures. A list that is moved finds rows
    /// on either side of those in view.
    pub fn asks_procedures(&self) -> Option<ProcedureQuery> {
        const BEFORE: usize = (PROCEDURE_ROWS - LINES_IN_VIEW) / 2;
        let (list, scroll) = self.procedure_list().filter(|_| self.is_started())?;
        let first = scroll.first(self.procedure_rows(), LINES_IN_VIEW);
        Some(ProcedureQuery {
            list,
            from: first.saturating_sub(BEFORE),
        })
    }

    /// What is known of that list.
    pub(crate) fn procedure_answer(&self) -> Option<&ProcedureAnswer> {
        let (list, _) = self.procedure_list()?;
        let answer = self.inputs.procedure_answer.as_ref();
        answer.filter(|answer| answer.query.list == list)
    }

    /// How many rows it has.
    pub(crate) fn procedure_rows(&self) -> usize {
        self.procedure_answer().map_or(0, |answer| answer.count)
    }

    /// The row `line` of those that are in view.
    pub(crate) fn procedure_row(&self, scroll: Scroll, line: usize) -> Option<ProcedureRow> {
        let first = scroll.first(self.procedure_rows(), LINES_IN_VIEW);
        let place = first.checked_add(line).filter(|_| line < LINES_IN_VIEW)?;
        self.procedure_answer()?.row(place)
    }
}
