//! The pages with the procedures of an airport (sec. 6).
//!
//! The databases tell which there are, a part of a list at a time. What of them is in the plan, and
//! what of that can be flown now, whoever flies by the plan tells with every step, and does what
//! the crew asks for here ([`Navigator::take_request`]).

mod fix;
mod lists;
mod work;

use crate::navigator::Navigator;
use crate::text::Text;
use crate::view::WindowView;

pub use fix::ApproachFix;
pub use lists::{
    Channel, ForRunway, KEY_PLACES, PROCEDURE_ROWS, Procedure, ProcedureAnswer, ProcedureList,
    ProcedureQuery, ProcedureRow, Transition,
};
pub(crate) use work::{ProcedurePage, Selection};

/// What a procedure leads along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProcedureKind {
    /// The way from an airport to the first point on the way.
    Departure,
    /// The way from the last of them to an airport.
    Arrival,
    /// The way to a runway.
    Approach,
}

impl ProcedureKind {
    /// Every kind, as their keys stand on the page.
    pub const ALL: [Self; 3] = [Self::Departure, Self::Arrival, Self::Approach];

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Departure => "Departure",
            Self::Arrival => "Arrival",
            Self::Approach => "Approach",
        }
    }
}

/// What the plan has of procedures, and what can be done with it now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Procedures {
    /// Those in the plan, in the order of [`ProcedureKind::ALL`]. There is one of a kind at most.
    pub loaded: [Option<LoadedProcedure>; ProcedureKind::ALL.len()],
    /// The airports at which the plan needs them.
    pub airports: [Option<Text<8>>; ProcedureKind::ALL.len()],
    /// The approach can be flown from its first fix.
    pub offers_approach: bool,
    /// Its final course can be flown to from vectors.
    pub offers_vectors: bool,
    /// Its missed approach can be flown.
    pub offers_missed: bool,
    /// The aircraft has passed the missed approach point, and the plan waits for what the crew
    /// says.
    pub asks_missed: bool,
    /// The fix of the hold ahead, on the way in to the approach that is flown, if the crew may
    /// leave it out.
    pub hold: Option<Text<8>>,
}

/// A procedure in the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadedProcedure {
    /// Its airport.
    pub airport: Text<8>,
    /// What it is called. Of a departure and of an arrival the way that is flown is in it, as in
    /// `BDF.MOTIF3.ALL`.
    pub name: Text<24>,
    /// How well satellites lead along an approach. None if they do not lead at all.
    pub level: Option<Text<12>>,
}

/// A key that has the approach in the plan flown (fig. 6-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlyKey {
    /// From its first fix.
    Approach,
    /// From vectors to its final course.
    Vectors,
    /// The missed approach.
    Missed,
}

impl FlyKey {
    /// Every key, from the top.
    pub const ALL: [Self; 3] = [Self::Approach, Self::Vectors, Self::Missed];

    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Approach => "Activate Approach",
            Self::Vectors => "Activate Vectors To Final",
            Self::Missed => "Activate Missed Approach",
        }
    }
}

/// A key of the page on which a procedure is put together (fig. 6-5, 6-12 and 6-18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionKey {
    /// The airport.
    Airport,
    /// The procedure itself.
    Procedure,
    /// Where it is joined or left.
    Transition,
    /// The runway that a departure or an arrival is for.
    Runway,
    /// The channel by which an approach with satellites is found.
    Channel,
    /// It on a map.
    Preview,
    /// Puts it into the plan.
    Load,
    /// Puts it there and flies it.
    LoadAndActivate,
}

impl SelectionKey {
    /// Every key, row by row.
    pub const ALL: [Self; 8] = [
        Self::Airport,
        Self::Procedure,
        Self::Transition,
        Self::Runway,
        Self::Channel,
        Self::Preview,
        Self::Load,
        Self::LoadAndActivate,
    ];

    /// Whether the page of a procedure of `kind` has it.
    pub const fn is_for(self, kind: ProcedureKind) -> bool {
        let is_approach = matches!(kind, ProcedureKind::Approach);
        match self {
            Self::Runway => !is_approach,
            Self::Channel | Self::LoadAndActivate => is_approach,
            _ => true,
        }
    }
}

/// A key of the options of a procedure in the plan (fig. 6-22).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OptionKey {
    /// Has it flown.
    Fly(FlyKey),
    /// Leads to another in its place.
    Select,
    /// Takes it out.
    Remove,
}

impl OptionKey {
    /// Every key, row by row.
    pub const ALL: [Self; 5] = [
        Self::Fly(FlyKey::Approach),
        Self::Fly(FlyKey::Vectors),
        Self::Fly(FlyKey::Missed),
        Self::Select,
        Self::Remove,
    ];
}

/// An answer to what the unit asks over a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowKey {
    /// The plan goes on waiting.
    Remain,
    /// The missed approach is flown.
    Missed,
    /// The hold is flown.
    FlyHold,
    /// It is left out.
    SkipHold,
}

impl WindowKey {
    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Remain => "Remain Suspended",
            Self::Missed => "Activate GPS Missed Approach",
            Self::FlyHold => "Fly Hold",
            Self::SkipHold => "Skip Hold",
        }
    }
}

/// A touch of a page with procedures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcedureTouch {
    /// The key with the procedure of a kind.
    Kind(ProcedureKind),
    /// A key that has the approach flown.
    Fly(FlyKey),
    /// A key of the page on which one is put together.
    Selection(SelectionKey),
    /// A row of a list, by its place in view.
    Choose(usize),
    /// A key of the options.
    Option(OptionKey),
    /// 'OK'.
    Accept,
}

/// What is asked to be done with a procedure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProcedureRequest {
    /// Puts one into the plan (sec. 6.2 to 6.4).
    Load {
        /// Its airport.
        airport: Text<8>,
        /// The name that the databases have for it.
        key: Text<KEY_PLACES>,
        /// Where it is joined or left. An approach without one is flown from vectors.
        transition: Option<Text<8>>,
        /// The runway that a departure or an arrival is for, if it is not the same for all.
        runway: Option<Text<8>>,
        /// Flies it at once.
        activates: bool,
    },
    /// Has the approach in the plan flown.
    Fly(FlyKey),
    /// Leaves the plan waiting behind the missed approach point.
    RemainSuspended,
    /// Leaves out the hold ahead.
    SkipHold,
    /// Takes the one of a kind out.
    Remove(ProcedureKind),
}

impl Procedures {
    /// The one of `kind` in the plan.
    pub(crate) fn loaded(&self, kind: ProcedureKind) -> Option<LoadedProcedure> {
        self.loaded.get(kind as usize).copied().flatten()
    }

    fn airport(&self, kind: ProcedureKind) -> Option<Text<8>> {
        self.airports.get(kind as usize).copied().flatten()
    }

    fn offers(&self, key: FlyKey) -> bool {
        match key {
            FlyKey::Approach => self.offers_approach,
            FlyKey::Vectors => self.offers_vectors,
            FlyKey::Missed => self.offers_missed,
        }
    }
}

impl Navigator {
    /// What the plan has of procedures, once the start pages are over.
    pub(crate) fn procedures(&self) -> Procedures {
        let told = self.inputs.procedures.filter(|_| self.is_started());
        told.unwrap_or_default()
    }

    /// What the crew has to answer before it does anything else on the screen. About a hold it is
    /// asked once, as it activates the approach (sec. 6.7).
    pub(crate) fn window(&self) -> Option<WindowView> {
        let told = self.procedures();
        if told.asks_missed {
            return Some(WindowView::Missed);
        }
        let is_done = self.session.request.is_none();
        let hold = told.hold.filter(|_| self.session.asks_hold && is_done);
        hold.map(WindowView::Hold)
    }

    /// Without a hold ahead once the approach is activated nothing is left to ask, whoever
    /// activates another later.
    pub(crate) fn follow_hold(&mut self) {
        let is_done = self.session.request.is_none();
        if is_done && self.procedures().hold.is_none() {
            self.session.asks_hold = false;
        }
    }

    /// Whether `key` does something now.
    pub(crate) fn can_fly(&self, key: FlyKey) -> bool {
        self.procedures().offers(key)
    }
}
