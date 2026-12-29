//! The procedures of the flight plan at the navigator (190-01004-03 Rev. P, sec. 6).
//!
//! They stand in the one plan that the display's suite has, which also says what of them can be
//! flown now. What the crew asks for at the unit is done there as the same command at the display.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::navdata::{
    ApproachGuidance, NavPoint, PointKind, ProcedureKind as Kind, PublishedRoute,
};
use sim3x_avionics::suite::fms::{
    FlightPlan, LoadedProcedure as Loaded, NavigatorCommand, PlanCommand, PlanEdit,
};
use sim3x_navigator::{
    FlyKey, ForRunway, LoadedProcedure, ProcedureKind, ProcedureRequest, ProcedureWay, Procedures,
    Text,
};

use crate::stations::cut;

/// What the databases put behind the kind of an approach by satellites. The unit has a sign of its
/// own for it, behind the name (fig. 6-17).
const BY_SATELLITES: &str = " (GPS)";

/// What the navigator is to be told of the procedures in `plan` while nobody flies it.
pub(crate) fn of(plan: &FlightPlan) -> Procedures {
    let of = |kind| plan.procedure(kind_of(kind));
    Procedures {
        loaded: ProcedureKind::ALL.map(|kind| of(kind).map(loaded)),
        airports: ProcedureKind::ALL.map(|kind| {
            let own = of(kind).map(|loaded| cut(&loaded.airport));
            own.or_else(|| airport(kind, plan).map(|point| cut(&point.ident)))
        }),
        ..Procedures::default()
    }
}

/// The same of those in its own plan, which `suite` has. Without one an arrival or an approach is
/// looked for at the airport to which the aircraft flies direct; that is assumed.
pub(crate) fn flown(suite: &Suite) -> Procedures {
    let flown = &suite.fms.navigator.flown;
    let of_plan = of(&flown.plan);
    let direct = || {
        let point = flown.leg.as_ref()?.to.point().filter(is_airport)?;
        Some(cut(&point.ident))
    };
    let [departure, arrival, approach] = of_plan.airports;
    Procedures {
        airports: [departure, arrival.or_else(direct), approach.or_else(direct)],
        offers_approach: flown.offers_approach(),
        offers_vectors: flown.offers_vectors(),
        offers_missed: flown.offers_missed(),
        asks_missed: suite.fms.navigator.advice.asks_missed,
        hold: flown.hold_ahead().map(|hold| cut(hold.ident())),
        ..of_plan
    }
}

/// The airport at which `plan` needs a procedure of `kind`: a departure at its first one, the
/// others at its destination.
fn airport(kind: ProcedureKind, plan: &FlightPlan) -> Option<&NavPoint> {
    match kind {
        ProcedureKind::Departure => plan.points().find(is_airport),
        ProcedureKind::Arrival | ProcedureKind::Approach => plan.destination(),
    }
}

fn is_airport(point: &&NavPoint) -> bool {
    point.kind == PointKind::Airport
}

fn loaded(loaded: &Loaded) -> LoadedProcedure {
    let is_approach = loaded.kind == Kind::Approach;
    LoadedProcedure {
        airport: cut(&loaded.airport),
        name: if is_approach {
            name(&loaded.title)
        } else {
            way(loaded)
        },
        level: level(loaded.guidance).filter(|_| is_approach),
    }
}

/// A departure and an arrival are called by the whole way that is flown, from where it begins to
/// where it ends (fig. 6-7 and 6-14).
fn way(loaded: &Loaded) -> Text<24> {
    let (ident, runway) = PublishedRoute::parts(&loaded.key);
    let runway = Some(runway.unwrap_or(ForRunway::All.as_str()));
    let transition = loaded.transition.as_deref();
    let [first, last] = match loaded.kind {
        Kind::Arrival => [transition, runway],
        Kind::Departure | Kind::Approach => [runway, transition],
    };
    let parts = [first, Some(ident), last].into_iter().flatten();
    let parts: Vec<&str> = parts.collect();
    cut(&parts.join("."))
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

/// What the databases call the procedure of `way`.
pub(crate) fn key_of(way: &ProcedureWay) -> String {
    let runway = way.runway.as_ref().map(Text::as_str);
    PublishedRoute::key(way.key.as_str(), runway)
}

/// `request` in the terms of the display.
pub(crate) fn command(request: ProcedureRequest) -> Command {
    let owned = |text: &str| text.to_owned();
    let plan = match request {
        ProcedureRequest::RemainSuspended => {
            return Command::Navigator(NavigatorCommand::RemainSuspended);
        }
        ProcedureRequest::Load { way, activates } => PlanCommand::Load {
            airport: owned(way.airport.as_str()),
            key: key_of(&way),
            transition: way.transition.map(|ident| owned(ident.as_str())),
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
