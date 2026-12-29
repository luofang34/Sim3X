//! The procedures of the flight plan at the navigator (190-01004-03 Rev. P, sec. 6).
//!
//! They stand in the one plan that the display's suite has, which also says what of them can be
//! flown now. What the crew asks for at the unit is done there as the same command at the display.

use alloc::borrow::ToOwned;
use alloc::string::String;

use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::navdata::{ApproachGuidance, PointKind, ProcedureKind as Kind};
use sim3x_avionics::suite::fms::{
    LoadedProcedure as Loaded, Navigation, NavigatorCommand, PlanCommand, PlanEdit,
};
use sim3x_navigator::{FlyKey, LoadedProcedure, ProcedureKind, ProcedureRequest, Procedures, Text};

use crate::Stack;
use crate::stations::cut;

/// What the databases put behind the kind of an approach by satellites. The unit has a sign of its
/// own for it, behind the name (fig. 6-17).
const BY_SATELLITES: &str = " (GPS)";

impl Stack {
    /// What the navigator is to be told of the procedures in its plan, which `suite` has. None
    /// without the unit.
    #[must_use]
    pub fn procedures(&self, suite: &Suite) -> Option<Procedures> {
        self.navigator()?;
        let flown = &suite.fms.navigator.flown;
        let of = |kind| flown.plan.procedure(kind_of(kind));
        Some(Procedures {
            loaded: ProcedureKind::ALL.map(|kind| of(kind).map(loaded)),
            airports: ProcedureKind::ALL.map(|kind| {
                let own = of(kind).map(|loaded| cut(&loaded.airport));
                own.or_else(|| airport(kind, flown))
            }),
            offers_approach: flown.offers_approach(),
            offers_vectors: flown.offers_vectors(),
            offers_missed: flown.offers_missed(),
            asks_missed: suite.fms.navigator.advice.asks_missed,
            hold: flown.hold_ahead().map(|hold| cut(hold.ident())),
        })
    }
}

/// The airport at which `flown` needs a procedure of `kind`: a departure at the first of the plan,
/// the others at its destination. Without a plan that is the airport to which the aircraft flies
/// direct; that is assumed.
fn airport(kind: ProcedureKind, flown: &Navigation) -> Option<Text<8>> {
    let is_airport = |point: &&_| is_airport(point);
    let of_plan = match kind {
        ProcedureKind::Departure => flown.plan.points().find(is_airport),
        ProcedureKind::Arrival | ProcedureKind::Approach => flown.plan.destination(),
    };
    let direct = || flown.leg.as_ref()?.to.point().filter(is_airport);
    let point = match kind {
        ProcedureKind::Departure => of_plan,
        ProcedureKind::Arrival | ProcedureKind::Approach => of_plan.or_else(direct),
    };
    point.map(|point| cut(&point.ident))
}

fn is_airport(point: &sim3x_avionics::navdata::NavPoint) -> bool {
    point.kind == PointKind::Airport
}

fn loaded(loaded: &Loaded) -> LoadedProcedure {
    LoadedProcedure {
        airport: cut(&loaded.airport),
        name: name(&loaded.title),
        level: level(loaded.guidance),
    }
}

/// What the unit calls the procedure that the databases call `title`.
pub(crate) fn name(title: &str) -> Text<24> {
    let written: String = title.replacen(BY_SATELLITES, "", 1);
    cut(&written)
}

/// How well satellites lead along an approach with that `guidance` (sec. 6.1). None if a radio aid
/// leads there.
pub(crate) fn level(guidance: ApproachGuidance) -> Option<Text<12>> {
    let words = match guidance {
        ApproachGuidance::Lpv => "LPV",
        ApproachGuidance::Lp => "LP",
        ApproachGuidance::LpPlusV => "LP+V",
        ApproachGuidance::LnavVnav => "LNAV/VNAV",
        ApproachGuidance::LnavPlusV => "LNAV+V",
        ApproachGuidance::Lnav => "LNAV",
        ApproachGuidance::Ils
        | ApproachGuidance::Localizer
        | ApproachGuidance::Vor
        | ApproachGuidance::Ndb
        | ApproachGuidance::Visual => return None,
    };
    Some(cut(words))
}

pub(crate) const fn kind_of(kind: ProcedureKind) -> Kind {
    match kind {
        ProcedureKind::Departure => Kind::Departure,
        ProcedureKind::Arrival => Kind::Arrival,
        ProcedureKind::Approach => Kind::Approach,
    }
}

/// `request` in the terms of the display.
pub(crate) fn command(request: ProcedureRequest) -> Command {
    let owned = |text: &str| text.to_owned();
    let plan = match request {
        ProcedureRequest::RemainSuspended => {
            return Command::Navigator(NavigatorCommand::RemainSuspended);
        }
        ProcedureRequest::Load {
            airport,
            key,
            transition,
            activates,
        } => PlanCommand::Load {
            airport: owned(airport.as_str()),
            key: owned(key.as_str()),
            transition: transition.map(|ident| owned(ident.as_str())),
            activate: activates,
        },
        ProcedureRequest::Fly(FlyKey::Approach) => PlanCommand::ActivateApproach,
        ProcedureRequest::Fly(FlyKey::Vectors) => PlanCommand::VectorsToFinal,
        ProcedureRequest::Fly(FlyKey::Missed) => PlanCommand::MissedApproach,
        ProcedureRequest::SkipHold => PlanCommand::SkipHold,
        ProcedureRequest::Remove(kind) => {
            PlanCommand::Edit(PlanEdit::RemoveProcedure(kind_of(kind)))
        }
    };
    Command::Navigator(NavigatorCommand::Plan(plan))
}
