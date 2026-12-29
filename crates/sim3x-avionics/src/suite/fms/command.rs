//! What the pilot can do to the flight plan, to the plans in memory and to waypoints.

mod carried_out;

use alloc::boxed::Box;
use alloc::string::String;
use serde::{Deserialize, Serialize};

use crate::earth::LatLon;
use crate::navdata::{AltitudeLimit, NavPoint, ProcedureKind};

use super::{
    CardCommand, CdiScale, CrewHold, FlightPlan, ParallelTrack, PlanLeg, PlanSource, Transition,
    WidestScale,
};

/// A change to a plan, the active one or one in memory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PlanEdit {
    /// Puts a point before the plan's point at the index, or at its end.
    Insert(usize, Box<NavPoint>),
    /// Puts the points of an airway after the plan's point at the index, to its exit.
    InsertAirway {
        /// The point the airway is joined at.
        index: usize,
        /// The airway.
        route: String,
        /// The point it is left at.
        exit: String,
    },
    /// Takes a point out.
    Remove(usize),
    /// Moves a point to another place.
    Move(usize, usize),
    /// Puts an altitude on a point, or takes it off.
    Limit(usize, Option<AltitudeLimit>),
    /// Takes the procedure of a kind out.
    RemoveProcedure(ProcedureKind),
    /// Turns the plan round.
    Invert,
    /// Names the plan, or lets its ends name it.
    Name(Option<String>),
    /// Sets the fuel flow it is worked out with, gallons an hour.
    Fuel(Option<f64>),
    /// Sets the speed it is worked out with, knots.
    Speed(Option<f64>),
    /// Lets the aircraft hold at a point.
    Hold(usize, CrewHold),
    /// Puts a point so many nautical miles behind another on the way along the plan, or before it
    /// where that is negative.
    AlongTrack(usize, i16),
    /// Takes out all points of the airway to which the one at the index belongs.
    RemoveAirway(usize),
    /// Puts the points of another airway in their place, from the same waypoint on.
    ReplaceAirway {
        /// A point of the airway that goes.
        place: usize,
        /// The other airway.
        route: String,
        /// The point it is left at.
        exit: String,
    },
}

/// Something the pilot does to the plans in memory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StoredCommand {
    /// Starts an empty plan at the end of the list.
    New,
    /// Copies the active plan into memory, under a name if one is given.
    Save(Option<String>),
    /// Makes a copy of a plan the active one.
    Activate(usize),
    /// Changes a plan.
    Edit(usize, PlanEdit),
    /// Loads a procedure into a plan.
    Load {
        /// The plan.
        index: usize,
        /// The procedure's airport.
        airport: String,
        /// The database's name for it.
        key: String,
        /// The transition; none is vectors to final.
        transition: Option<String>,
    },
    /// Copies a plan to the end of the list.
    Copy(usize),
    /// Takes a plan out of memory.
    Delete(usize),
    /// Takes every plan out of memory.
    DeleteAll,
}

/// Something the pilot does to the waypoints in memory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UserCommand {
    /// Stores a waypoint, replacing one of the same name.
    Store(Box<NavPoint>),
    /// Changes the waypoint of a name, in the plans it is in too.
    Change(String, Box<NavPoint>),
    /// Takes the waypoint of a name out.
    Delete(String),
}

/// Something the pilot does to the flight plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PlanCommand {
    /// Changes the active plan.
    Edit(PlanEdit),
    /// Stops navigating and takes the active plan away.
    Clear,
    /// Replaces the whole plan.
    Replace(Box<FlightPlan>),
    /// Flies the leg at the index.
    ActivateLeg(usize),
    /// Flies direct to a point, on a magnetic course when one is given.
    DirectTo(Box<NavPoint>, Option<f64>),
    /// Ends direct-to navigation and rejoins the plan.
    CancelDirect,
    /// Loads a procedure, and starts it at once when `activate`.
    Load {
        /// Its airport.
        airport: String,
        /// The database's name for it.
        key: String,
        /// The transition; none is vectors to final.
        transition: Option<String>,
        /// Fly it now.
        activate: bool,
    },
    /// Flies the loaded approach from its first fix.
    ActivateApproach,
    /// Flies the final course, intercepted from vectors.
    VectorsToFinal,
    /// Flies the missed approach.
    MissedApproach,
    /// Holds a magnetic course through the active point, or releases it.
    Obs(Option<f64>),
    /// Stops the plan on the active leg, which is flown on beyond its end.
    Suspend,
    /// Lets a plan go on that waits for the pilot.
    Resume,
    /// Works on the plans in memory.
    Stored(StoredCommand),
    /// Works on the waypoints in memory.
    User(UserCommand),
    /// Works the memory card.
    Card(CardCommand),
    /// Chooses the navigator that steers.
    Source(PlanSource),
    /// Chooses the deviation scale.
    Scale(CdiScale),
    /// Chooses when a leg gives way to the next.
    SetTransition(Transition),
    /// Sends every change of the display's own plan to the external navigator, or does not.
    Crossfill(bool),
    /// Sends the display's own plan to the external navigator now.
    Send,
    /// A plan comes in from outside, from a tablet: the pilot is asked what to do with it.
    Receive(Box<FlightPlan>),
    /// Answers for the plan that came in.
    Answer(Answer),
    /// Leaves out the hold that lies ahead on the way in to the approach being flown.
    SkipHold,
    /// Flies direct to a point, on a magnetic course when one is given, and holds there.
    DirectToHold(Box<NavPoint>, Option<f64>, CrewHold),
    /// Flies beside the plan, or along it again.
    Parallel(Option<ParallelTrack>),
}

/// What the pilot does with a plan that has come in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    /// Throws it away.
    Ignore,
    /// Keeps it in memory.
    Store,
    /// Flies it, without keeping it.
    Activate,
}

/// Something the crew does at the external navigator's own controls.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NavigatorCommand {
    /// Works on its flight plan, whichever navigator steers.
    Plan(PlanCommand),
    /// Has read its messages.
    ReadMessages,
    /// Sets the widest full scale of the needle.
    Scale(WidestScale),
    /// Flies on along the final course when it asks about the missed approach.
    RemainSuspended,
}

impl PlanEdit {
    fn is_sound(&self) -> bool {
        match self {
            Self::Insert(_, point) => point.at.is_on_earth(),
            Self::Fuel(Some(value)) | Self::Speed(Some(value)) => {
                value.is_finite() && (1.0..1_000.0).contains(value)
            }
            Self::Hold(_, how) => how.is_sound(),
            _ => true,
        }
    }
}

impl PlanCommand {
    /// It changes what the unit flies, or which unit steers. The others work on what is kept
    /// beside the active plan and on how it is flown.
    pub(in crate::suite) const fn changes_way(&self) -> bool {
        match self {
            Self::Edit(_)
            | Self::Clear
            | Self::Replace(_)
            | Self::ActivateLeg(_)
            | Self::DirectTo(..)
            | Self::DirectToHold(..)
            | Self::Parallel(_)
            | Self::CancelDirect
            | Self::Load { .. }
            | Self::ActivateApproach
            | Self::SkipHold
            | Self::VectorsToFinal
            | Self::MissedApproach
            | Self::Obs(_)
            | Self::Suspend
            | Self::Resume
            | Self::Stored(StoredCommand::Activate(_))
            | Self::Source(PlanSource::Internal)
            | Self::Send
            | Self::Answer(Answer::Activate) => true,
            Self::Stored(_)
            | Self::User(_)
            | Self::Card(_)
            | Self::Source(PlanSource::Navigator)
            | Self::Scale(_)
            | Self::SetTransition(_)
            | Self::Crossfill(_)
            | Self::Receive(_)
            | Self::Answer(Answer::Ignore | Answer::Store) => false,
        }
    }

    /// Its places are on the Earth and its values are numbers: it may come over a network.
    fn is_sound(&self) -> bool {
        match self {
            Self::Edit(edit) | Self::Stored(StoredCommand::Edit(_, edit)) => edit.is_sound(),
            Self::User(UserCommand::Store(point) | UserCommand::Change(_, point))
            | Self::DirectTo(point, None) => point.at.is_on_earth(),
            Self::DirectTo(point, Some(course)) => point.at.is_on_earth() && course.is_finite(),
            Self::DirectToHold(point, course, how) => {
                point.at.is_on_earth() && course.is_none_or(f64::is_finite) && how.is_sound()
            }
            Self::Parallel(Some(track)) => track.is_sound(),
            Self::Obs(Some(course)) => course.is_finite(),
            Self::Replace(plan) | Self::Receive(plan) => plan.legs.iter().all(PlanLeg::is_sound),
            _ => true,
        }
    }
}

/// Where the aircraft is and which way north is there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Here {
    /// Where it is, while there is a position.
    pub at: Option<LatLon>,
    /// How far magnetic north is east of true north there, degrees.
    pub variation_deg: f64,
}
