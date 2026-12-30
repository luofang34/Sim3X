//! Why the avionics did not do what a pilot asked.

mod words;

use serde::{Deserialize, Serialize};
use sim3x_lines::Refused;

/// The reason a command was refused. A refused command has changed nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Refusal {
    /// The director cannot fly without attitude, airspeed and altitude.
    AttitudeOrAirDataInvalid,
    /// The servos are not powered, or the disconnect button is held.
    ServosUnavailable,
    /// The servos are still testing themselves.
    PreflightTest,
    /// The aircraft does not have what the key is for.
    NotInstalled,
    /// The key does nothing while the autopilot is engaged.
    KeyInhibited,
    /// The active mode holds nothing the control could change.
    NoReference,
    /// There is no guidance from the navigation source to follow.
    NoGuidance,
    /// No descent is planned.
    NoVerticalProfile,
    /// The aircraft has no such radio.
    NoSuchRadio,
    /// Nothing is heard from the unit that would have to do it.
    UnitSilent,
    /// The radio does not cover the frequency, or it is not one of its channels.
    FrequencyOutOfRange,
    /// The code is not four digits from 0 to 7.
    CodeOutOfRange,
    /// The satellite receiver has no position.
    NoPosition,
    /// There is no navigation database.
    NoDatabase,
    /// The plan has no such waypoint.
    NoSuchWaypoint,
    /// The airway does not join the waypoints.
    AirwayNotJoined,
    /// The database does not have the procedure.
    NoSuchProcedure,
    /// The procedure has no leg that can be flown.
    ProcedureNotFlyable,
    /// No approach is loaded.
    NoApproach,
    /// The loaded approach has no final course.
    NoFinalCourse,
    /// The loaded approach has no missed approach.
    NoMissedApproach,
    /// No leg follows the one that is flown.
    NoNextLeg,
    /// The memory of flight plans is full.
    MemoryFull,
    /// The memory of the crew's own frequencies is full.
    FrequenciesFull,
    /// The memory has no such flight plan.
    NoSuchPlan,
    /// The value is not a number the control can take.
    ValueOutOfRange,
    /// The sensor the value is taken from gives nothing.
    NothingMeasured,
    /// There is no such item.
    NoSuchItem,
    /// The function is not armed.
    NotArmed,
    /// The flight director does not take the key now.
    Director(DirectorRefusal),
    /// The logs or the proximity waypoints cannot take it.
    Log(LogRefusal),
    /// The plan or the memory does not allow it.
    Plan(PlanRefusal),
    /// The link to the crew's own devices does not allow it.
    Link(LinkRefusal),
    /// The unit that would have to do it is heard, but has failed.
    UnitFailed,
}

/// What a unit beside the display has refused, the display refuses for the same reason.
impl From<Refused> for Refusal {
    fn from(why: Refused) -> Self {
        match why {
            Refused::NoSuchRadio => Self::NoSuchRadio,
            Refused::UnitSilent => Self::UnitSilent,
            Refused::UnitFailed => Self::UnitFailed,
            Refused::FrequencyOutOfRange => Self::FrequencyOutOfRange,
            Refused::CodeOutOfRange => Self::CodeOutOfRange,
            Refused::ValueOutOfRange => Self::ValueOutOfRange,
            Refused::KeyInhibited => Self::KeyInhibited,
        }
    }
}

/// Why the link to the crew's own devices did not take a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LinkRefusal {
    /// It is switched off.
    Off,
    /// The device cannot be heard.
    NotNear,
    /// As many devices are connected as can be.
    Full,
}

impl From<LinkRefusal> for Refusal {
    fn from(why: LinkRefusal) -> Self {
        Self::Link(why)
    }
}

/// Why the flight director did not take a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DirectorRefusal {
    /// It stays on while the autopilot follows it.
    AutopilotEngaged,
    /// It is off, and holds nothing that could be changed.
    Off,
    /// The active mode holds nothing that the control could change.
    NothingToAdjust,
    /// The course is flown already, and no glide slope or glidepath belongs to it.
    NoPath,
    /// A descent of the external navigator's plan is flown along its course only.
    NotOnGps,
    /// The external navigator gives no vertical path where the aircraft is.
    NoVerticalPath,
    /// The path of an approach is being flown, and no other descent goes on from there.
    OnApproachPath,
    /// A descent is not flown on the ground.
    OnGround,
    /// A descent is not flown while the needle follows a receiver.
    SourceNotGps,
    /// A descent is not flown while the crew holds a course to a waypoint.
    CourseHeld,
    /// The final fix is behind and the end of the approach still ahead. What leads down there is
    /// the approach itself, not a descent of the plan.
    PastFinalFix,
    /// A descent is not flown while the navigator has no position but reckons it.
    DeadReckoning,
    /// A descent is not flown along a track beside that of the plan.
    ParallelTrack,
    /// The autopilot does not take the controls from so steep an attitude.
    TooSteep,
}

impl From<DirectorRefusal> for Refusal {
    fn from(why: DirectorRefusal) -> Self {
        Self::Director(why)
    }
}

/// Why the logs or the list of proximity waypoints did not take a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LogRefusal {
    /// Another saved track has the name.
    TrackExists,
    /// There is no room for another saved track.
    TrackMemoryFull,
    /// Nothing was recorded in the time asked for.
    NothingRecorded,
    /// There is no room for another proximity waypoint.
    ProximityMemoryFull,
}

impl From<LogRefusal> for Refusal {
    fn from(why: LogRefusal) -> Self {
        Self::Log(why)
    }
}

/// Why a plan or the memory did not take a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlanRefusal {
    /// A plan with an approach is flown one way only.
    HasApproach,
    /// The points of an approach stay together.
    PartOfApproach,
    /// No hold that could be left out lies ahead on the approach.
    NoHoldAhead,
    /// No course beside the plan can be flown from this leg.
    NoParallel,
    /// The plan has as many waypoints as one can have.
    PlanFull,
    /// The display's own receiver flies no departures, arrivals or approaches.
    NavigatorOnly,
    /// The external navigator, or the line to it, has failed.
    NavigatorLost,
    /// The external navigator has no power.
    NavigatorOff,
    /// The crew has switched off at the external navigator that it takes plans.
    NavigatorDeclines,
    /// The external navigator chooses its deviation scale itself.
    NavigatorScale,
    /// The emergency glide has put the plan aside until it is cancelled.
    PutAside,
    /// Another stored waypoint has the name.
    WaypointExists,
    /// Another stored flight plan has the name.
    PlanExists,
    /// No memory card is in the unit.
    NoCard,
    /// The memory card is being read or written.
    CardBusy,
}

impl From<PlanRefusal> for Refusal {
    fn from(why: PlanRefusal) -> Self {
        Self::Plan(why)
    }
}
