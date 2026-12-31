//! Which flight plan the windows on the screen work on.

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::OwnProcedures;
use sim3x_avionics::command::Command;
use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::suite::fms::{
    FlightPlan, GpsGuidance, Navigation, NavigatorCommand, PlanCommand, PlanEdit, PlanSource,
    StoredCommand,
};

use super::act::{Act, DraftAct, HoldAct, PlanWindow, PointFor, Popup};
use super::state::State;

/// A flight plan that is being worked on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Worked {
    /// The one the display shows as flown. While the external navigator steers it is that
    /// navigator's, and only read here.
    Active,
    /// That of the external navigator, at its own controls.
    Navigator,
    /// One in memory, by its place in the list.
    Stored(usize),
}

impl Worked {
    /// The plan the topmost of `popups` works on: the one whose window lies beneath it, else
    /// the active one.
    pub(crate) fn beneath(popups: &[Popup]) -> Self {
        let window = popups.iter().rev().find_map(|popup| match popup {
            Popup::Plan(PlanWindow::Stored(index) | PlanWindow::Options(index)) => {
                Some(Self::Stored(*index))
            }
            Popup::Plan(PlanWindow::Navigator) => Some(Self::Navigator),
            _ => None,
        });
        window.unwrap_or(Self::Active)
    }

    pub(crate) fn plan(self, suite: &Suite) -> Option<&FlightPlan> {
        match self {
            Self::Stored(index) => suite.fms.stored.get(index),
            _ => self.flown(suite).map(|flown| &flown.plan),
        }
    }

    /// How it is flown. A plan in memory is not.
    pub(crate) fn flown(self, suite: &Suite) -> Option<&Navigation> {
        match self {
            Self::Active => Some(&suite.fms),
            Self::Navigator => Some(&suite.fms.navigator.flown),
            Self::Stored(_) => None,
        }
    }

    /// The plan that has come in for the navigator it is flown by, and waits for an answer.
    pub(crate) fn received(self, suite: &Suite) -> Option<&FlightPlan> {
        match self {
            Self::Active => suite.fms.received.as_deref(),
            Self::Navigator => suite.fms.navigator.received.as_deref(),
            Self::Stored(_) => None,
        }
    }

    /// The course of its leg, or the one held in its place, degrees magnetic.
    pub(crate) fn course(self, suite: &Suite) -> Option<f64> {
        let flown = self.flown(suite)?;
        let along = |guidance: GpsGuidance| guidance.shown_deg - suite.flight.variation_deg;
        let leg = || flown.guidance.map(|guidance| wrap_360(along(guidance)));
        flown.obs_deg().or_else(leg)
    }

    /// The pilot may change it here, and choose how it is flown.
    pub(crate) fn is_open(self, suite: &Suite) -> bool {
        match self {
            Self::Active => suite.fms.source == PlanSource::Internal,
            Self::Navigator => suite.fms.navigator.is_on(),
            Self::Stored(_) => true,
        }
    }

    /// An approach may be loaded into it here. The display's own plans, the active one and
    /// those in memory, take one only where the installation has its receiver fly them.
    pub(crate) fn takes_approaches(self, suite: &Suite) -> bool {
        let own = suite.aircraft.navigators.own_procedures != OwnProcedures::None;
        self == Self::Navigator || own && self.is_open(suite)
    }

    /// Of an approach it takes the final course and nothing else.
    pub(crate) fn takes_final_only(self, suite: &Suite) -> bool {
        let own = suite.aircraft.navigators.own_procedures;
        self != Self::Navigator && own == OwnProcedures::FinalCourse
    }

    /// What asks the navigator it is flown by for `command`.
    pub(crate) const fn command(self, command: PlanCommand) -> Command {
        match self {
            Self::Navigator => Command::Navigator(NavigatorCommand::Plan(command)),
            Self::Active | Self::Stored(_) => Command::Plan(command),
        }
    }

    /// What asks the avionics for `edit` of it.
    pub(crate) fn edit(self, edit: PlanEdit) -> Command {
        self.command(match self {
            Self::Active | Self::Navigator => PlanCommand::Edit(edit),
            Self::Stored(index) => PlanCommand::Stored(StoredCommand::Edit(index, edit)),
        })
    }
}

/// Why `act` is not done, if it is not: while the external navigator steers, the display's own
/// pages only read its plan. Their buttons are dim then, but the navigator may have taken the
/// lead back while a keypad or the map stood open to change the display's plan.
pub(crate) fn withheld(act: &Act, state: &State, suite: &Suite) -> Option<&'static str> {
    let shut = |worked: Worked| worked == Worked::Active && !worked.is_open(suite);
    let withheld = match act {
        Act::All(acts) => return acts.iter().find_map(|act| withheld(act, state, suite)),
        Act::Edit(_) | Act::Take(PointFor::Insert(_), _) => shut(state.worked_on()),
        Act::Hold(HoldAct::Open(_) | HoldAct::Load) => shut(state.worked_on()),
        Act::Draft(DraftAct::Save) => state.draft.as_ref().is_some_and(|d| shut(d.worked)),
        Act::Send(Command::Plan(command)) | Act::SendClose(Command::Plan(command)) => {
            shut(Worked::Active) && changes_flight(command, &suite.fms)
        }
        _ => false,
    };
    withheld.then_some("Set FPL Source to Internal")
}

/// Whether `command` changes the plan that is `flown`, or how it is flown. A course the
/// navigator holds may be turned and let go at the display too.
fn changes_flight(command: &PlanCommand, flown: &Navigation) -> bool {
    match command {
        PlanCommand::Edit(_)
        | PlanCommand::Clear
        | PlanCommand::Replace(_)
        | PlanCommand::ActivateLeg(_)
        | PlanCommand::DirectTo(..)
        | PlanCommand::DirectToHold(..)
        | PlanCommand::Parallel(_)
        | PlanCommand::CancelDirect
        | PlanCommand::Load { .. }
        | PlanCommand::ActivateApproach
        | PlanCommand::SkipHold
        | PlanCommand::VectorsToFinal
        | PlanCommand::MissedApproach
        | PlanCommand::Suspend
        | PlanCommand::Resume
        | PlanCommand::Send
        | PlanCommand::Scale(_)
        | PlanCommand::Stored(StoredCommand::Activate(_)) => true,
        PlanCommand::Obs(_) => flown.obs_deg().is_none(),
        PlanCommand::Stored(_)
        | PlanCommand::User(_)
        | PlanCommand::Card(_)
        | PlanCommand::Source(_)
        | PlanCommand::SetTransition(_)
        | PlanCommand::Crossfill(_)
        | PlanCommand::Receive(_)
        | PlanCommand::Answer(_) => false,
    }
}
