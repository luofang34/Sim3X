//! What the databases tell the navigator of the procedures of an airport.

use alloc::vec::Vec;

use sim3x_avionics::navdata::{NavDb, ProcedureHead, ProcedureKind as Kind};
use sim3x_navigator::{
    Channel, Navigator, Procedure, ProcedureAnswer, ProcedureKind, ProcedureList, ProcedureQuery,
    ProcedureRow, Text, Transition,
};

use super::Stations;
use super::kinds::cut;
use crate::procedures::{kind_of, level, name};

/// The procedures of the airport that was asked about last, with what was answered.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Airport {
    ident: Text<8>,
    /// Each with the channel that it has.
    heads: Vec<(ProcedureHead, Option<Channel>)>,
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
        | ProcedureList::Transitions { airport, .. }
        | ProcedureList::Channel { airport, .. }) = query.list;
        let known = self
            .procedures
            .take()
            .filter(|known| known.ident == airport);
        let mut known = known.unwrap_or_else(|| Airport {
            ident: airport,
            heads: heads(airport.as_str(), db),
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
        let such = |is_wanted: &dyn Fn(&ProcedureHead, Option<Channel>) -> bool| {
            let heads = self.heads.iter();
            let heads = heads.filter(|(head, channel)| is_wanted(head, *channel));
            let rows = heads.filter_map(|(head, channel)| procedure(head, *channel));
            rows.map(ProcedureRow::Procedure).collect()
        };
        match list {
            ProcedureList::Procedures { kind, .. } => such(&|head, _| head.kind == kind_of(kind)),
            ProcedureList::Channel { number, .. } => {
                such(&|_, channel| channel.is_some_and(|channel| channel.number == number))
            }
            ProcedureList::Transitions { key, .. } => {
                let mut heads = self.heads.iter().map(|(head, _)| head);
                let head = heads.find(|head| head.key == key.as_str());
                let transitions = head.map(transitions).unwrap_or_default();
                transitions
                    .into_iter()
                    .map(ProcedureRow::Transition)
                    .collect()
            }
        }
    }
}

/// The procedures of the airport `ident`. What satellites guide along has a channel.
fn heads(ident: &str, db: &dyn NavDb) -> Vec<(ProcedureHead, Option<Channel>)> {
    let channel = |head: &ProcedureHead| {
        let channel = db.satellite_channel(ident, &head.key)?;
        Some(Channel {
            number: channel.number,
            ident: Text::new(&channel.ident).ok()?,
        })
    };
    let heads = db.procedures(ident).into_iter();
    heads
        .map(|head| {
            let channel = channel(&head).filter(|_| head.kind == Kind::Approach);
            (head, channel)
        })
        .collect()
}

/// None for a procedure whose name in the databases the unit has no room for: it could not ask for
/// it.
fn procedure(head: &ProcedureHead, channel: Option<Channel>) -> Option<Procedure> {
    Some(Procedure {
        key: Text::new(&head.key).ok()?,
        kind: match head.kind {
            Kind::Departure => ProcedureKind::Departure,
            Kind::Arrival => ProcedureKind::Arrival,
            Kind::Approach => ProcedureKind::Approach,
        },
        name: name(&head.title),
        level: level(head.guidance),
        channel,
    })
}

/// Vectors stand before the fixes of an approach (fig. 6-19).
fn transitions(head: &ProcedureHead) -> Vec<Transition> {
    let vectors = (head.kind == Kind::Approach).then_some(Transition::Vectors);
    let fixes = head.transitions.iter();
    let fixes = fixes.map(|ident| Transition::Fix(cut(ident)));
    vectors.into_iter().chain(fixes).collect()
}
