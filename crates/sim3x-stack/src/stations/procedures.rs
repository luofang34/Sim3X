//! What the databases tell the navigator of the procedures of an airport.

use alloc::vec::Vec;

use sim3x_avionics::navdata::{NavDb, ProcedureHead, ProcedureKind as Kind};
use sim3x_navigator::{
    Navigator, Procedure, ProcedureAnswer, ProcedureKind, ProcedureList, ProcedureQuery,
    ProcedureRow, Text, Transition,
};

use super::Stations;
use super::kinds::cut;
use crate::procedures::{kind_of, level, name};

/// The procedures of the airport that was asked about last, with what was answered.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Airport {
    ident: Text<8>,
    heads: Vec<ProcedureHead>,
    answer: Option<ProcedureAnswer>,
}

impl Stations {
    /// The answer to what `unit` [wants to know](Navigator::asks_procedures) of procedures.
    pub fn procedures(&mut self, unit: &Navigator, db: &dyn NavDb) -> Option<ProcedureAnswer> {
        let Some(query) = unit.asks_procedures() else {
            self.procedures = None;
            return None;
        };
        let (ProcedureList::Procedures { airport, .. }
        | ProcedureList::Transitions { airport, .. }) = query.list;
        let known = self
            .procedures
            .take()
            .filter(|known| known.ident == airport);
        let mut known = known.unwrap_or_else(|| Airport {
            ident: airport,
            heads: db.procedures(airport.as_str()),
            answer: None,
        });
        let still_holds = known.answer.filter(|answer| answer.query == query);
        let answer = still_holds.unwrap_or_else(|| known.told(query));
        known.answer = Some(answer);
        self.procedures = Some(known);
        Some(answer)
    }
}

impl Airport {
    fn told(&self, query: ProcedureQuery) -> ProcedureAnswer {
        let rows = self.rows(query.list);
        let mut told = rows.iter().copied().skip(query.from);
        ProcedureAnswer {
            query,
            count: rows.len(),
            rows: core::array::from_fn(|_| told.next()),
        }
    }

    fn rows(&self, list: ProcedureList) -> Vec<ProcedureRow> {
        match list {
            ProcedureList::Procedures { kind, .. } => {
                let of_kind = self.heads.iter().filter(|head| head.kind == kind_of(kind));
                of_kind
                    .filter_map(procedure)
                    .map(ProcedureRow::Procedure)
                    .collect()
            }
            ProcedureList::Transitions { key, .. } => {
                let head = self.heads.iter().find(|head| head.key == key.as_str());
                let transitions = head.map(transitions).unwrap_or_default();
                transitions
                    .into_iter()
                    .map(ProcedureRow::Transition)
                    .collect()
            }
        }
    }
}

/// None for a procedure whose name in the databases the unit has no room for: it could not ask for
/// it.
fn procedure(head: &ProcedureHead) -> Option<Procedure> {
    Some(Procedure {
        key: Text::new(&head.key).ok()?,
        kind: match head.kind {
            Kind::Departure => ProcedureKind::Departure,
            Kind::Arrival => ProcedureKind::Arrival,
            Kind::Approach => ProcedureKind::Approach,
        },
        name: name(&head.title),
        level: level(head.guidance),
    })
}

/// Vectors stand before the fixes of an approach (fig. 6-19).
fn transitions(head: &ProcedureHead) -> Vec<Transition> {
    let vectors = (head.kind == Kind::Approach).then_some(Transition::Vectors);
    let fixes = head.transitions.iter();
    let fixes = fixes.map(|ident| Transition::Fix(cut(ident)));
    vectors.into_iter().chain(fixes).collect()
}
