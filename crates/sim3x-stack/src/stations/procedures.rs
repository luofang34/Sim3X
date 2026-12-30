//! What the databases tell the navigator of the procedures of an airport.

use alloc::vec::Vec;

use sim3x_avionics::navdata::{NavDb, ProcedureHead, ProcedureKind as Kind, PublishedRoute};
use sim3x_avionics::suite::fms::visual_approaches;
use sim3x_navigator::{
    Channel, ForRunway, KEY_PLACES, Navigator, Procedure, ProcedureAnswer, ProcedureKind,
    ProcedureList, ProcedureQuery, ProcedureRow, Text, Transition,
};

use super::Stations;
use super::kinds::cut;
use crate::procedures::level;

/// The procedures of the airport that was asked about last, with what was answered.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Airport {
    ident: Text<8>,
    has: Vec<Known>,
    answer: Option<ProcedureAnswer>,
}

/// A procedure with what can be chosen of it.
#[derive(Debug, Clone, PartialEq)]
struct Known {
    procedure: Procedure,
    transitions: Vec<Transition>,
    runways: Vec<ForRunway>,
}

impl Stations {
    /// The answer to what `unit` [wants to know](Navigator::asks_procedures) of procedures.
    pub(crate) fn procedures(
        &mut self,
        unit: &Navigator,
        db: &dyn NavDb,
    ) -> Option<ProcedureAnswer> {
        let Some(query) = unit.asks_procedures() else {
            self.procedures = None;
            return None;
        };
        let (ProcedureList::Procedures { airport, .. }
        | ProcedureList::Every { airport }
        | ProcedureList::Transitions { airport, .. }
        | ProcedureList::Runways { airport, .. }
        | ProcedureList::Channel { airport, .. }) = query.list;
        let known = self
            .procedures
            .take()
            .filter(|known| known.ident == airport);
        let mut known = known.unwrap_or_else(|| Airport {
            ident: airport,
            has: all_of(airport.as_str(), db),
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
        let of_key = |key: Text<KEY_PLACES>| self.has.iter().find(|it| it.procedure.key == key);
        match list {
            ProcedureList::Procedures { kind, .. } => self.such(|it| it.kind == kind),
            ProcedureList::Every { .. } => self.such(|_| true),
            ProcedureList::Channel { number, .. } => {
                self.such(|it| it.channel.is_some_and(|channel| channel.number == number))
            }
            ProcedureList::Transitions { key, .. } => {
                let rows = of_key(key).into_iter().flat_map(|it| &it.transitions);
                rows.copied().map(ProcedureRow::Transition).collect()
            }
            ProcedureList::Runways { key, .. } => {
                let rows = of_key(key).into_iter().flat_map(|it| &it.runways);
                rows.copied().map(ProcedureRow::Runway).collect()
            }
        }
    }

    fn such(&self, is_wanted: impl Fn(&Procedure) -> bool) -> Vec<ProcedureRow> {
        let has = self.has.iter().map(|it| it.procedure);
        let such = has.filter(is_wanted);
        such.map(ProcedureRow::Procedure).collect()
    }
}

/// The procedures of the airport `ident`: the approaches first, as in the list of all
/// (fig. 7-7), then the departures and the arrivals. One is missing whose name in the databases
/// the unit has no room for: it could not ask for it.
fn all_of(ident: &str, db: &dyn NavDb) -> Vec<Known> {
    let heads = db.procedures(ident).into_iter();
    let approaches = heads.filter(|head| head.kind == Kind::Approach);
    let visual = visual_approaches(ident, db);
    let approaches = approaches
        .chain(visual)
        .filter_map(|head| approach(&head, ident, db));
    let routes = db.routes(ident).into_iter();
    let routes = routes.filter_map(|route| of_route(&route));
    approaches.chain(routes).collect()
}

/// What satellites guide along has a channel. Vectors stand before the fixes (fig. 6-19).
fn approach(head: &ProcedureHead, ident: &str, db: &dyn NavDb) -> Option<Known> {
    let channel = db.satellite_channel(ident, &head.key).and_then(|channel| {
        Some(Channel {
            number: channel.number,
            ident: Text::new(&channel.ident).ok()?,
        })
    });
    let fixes = head.transitions.iter();
    let fixes = fixes.map(|ident| Transition::Fix(cut(ident)));
    Some(Known {
        procedure: Procedure {
            key: Text::new(&head.key).ok()?,
            kind: ProcedureKind::Approach,
            name: cut(&head.title),
            level: level(head.guidance),
            channel,
            transition: Some(Transition::Vectors),
            runway: None,
        },
        transitions: [Transition::Vectors].into_iter().chain(fixes).collect(),
        runways: Vec::new(),
    })
}

fn of_route(route: &PublishedRoute) -> Option<Known> {
    let fixes = route.transitions.iter();
    let mut transitions: Vec<_> = fixes.map(|it| Transition::Fix(cut(it))).collect();
    if transitions.is_empty() {
        transitions.push(Transition::None);
    }
    let runways = route.runways.iter();
    let mut runways: Vec<_> = runways.map(|it| ForRunway::One(cut(it))).collect();
    if runways.is_empty() {
        runways.push(ForRunway::All);
    }
    Some(Known {
        procedure: Procedure {
            key: Text::new(&route.ident).ok()?,
            kind: match route.kind {
                Kind::Departure => ProcedureKind::Departure,
                Kind::Arrival => ProcedureKind::Arrival,
                Kind::Approach => ProcedureKind::Approach,
            },
            name: cut(&route.ident),
            level: None,
            channel: None,
            transition: only(&transitions),
            runway: only(&runways),
        },
        transitions,
        runways,
    })
}

/// What nobody has to choose.
fn only<T: Copy>(among: &[T]) -> Option<T> {
    match among {
        [one] => Some(*one),
        _ => None,
    }
}
