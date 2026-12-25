//! Why the avionics did not do what a pilot asked.

use serde::{Deserialize, Serialize};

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

impl LinkRefusal {
    /// What the crew is told.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Off => "Bluetooth is off",
            Self::NotNear => "Device is not in range",
            Self::Full => "Two devices are connected already",
        }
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
    /// The path of an approach is being flown, and no other descent goes on from there.
    OnApproachPath,
    /// A descent is not flown on the ground.
    OnGround,
    /// A descent is not flown while the needle follows a receiver.
    SourceNotGps,
    /// A descent is not flown while the crew holds a course to a waypoint.
    CourseHeld,
    /// A descent is not flown from the final approach fix to the missed approach point.
    PastFinalFix,
    /// The autopilot does not take the controls from so steep an attitude.
    TooSteep,
}

impl From<DirectorRefusal> for Refusal {
    fn from(why: DirectorRefusal) -> Self {
        Self::Director(why)
    }
}

impl DirectorRefusal {
    /// What the crew is told.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::AutopilotEngaged => "Disconnect the autopilot first",
            Self::Off => "Flight director is off",
            Self::NothingToAdjust => "Nothing to adjust in this mode",
            Self::NoPath => "No glideslope or glidepath here",
            Self::NotOnGps => "VNAV needs GPS as the lateral mode",
            Self::OnApproachPath => "No VNAV on the approach path",
            Self::OnGround => "No VNAV on the ground",
            Self::SourceNotGps => "VNAV needs GPS as the source",
            Self::CourseHeld => "No VNAV while OBS holds a course",
            Self::PastFinalFix => "No VNAV past the final approach fix",
            Self::TooSteep => "Attitude too steep for autopilot",
        }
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

impl LogRefusal {
    /// What the crew is told.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::TrackExists => "Track Already Exists",
            Self::TrackMemoryFull => "Track Memory Full",
            Self::NothingRecorded => "No track was recorded then",
            Self::ProximityMemoryFull => "Proximity Alarm Memory Full",
        }
    }
}

/// Why a plan or the memory did not take a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlanRefusal {
    /// A plan with an approach is flown one way only.
    HasApproach,
    /// The points of an approach stay together.
    PartOfApproach,
    /// The plan has as many waypoints as one can have.
    PlanFull,
    /// The display's own receiver flies no departures, arrivals or approaches.
    NavigatorOnly,
    /// The external navigator, or the line to it, has failed.
    NavigatorLost,
    /// The external navigator has no power.
    NavigatorOff,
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

impl PlanRefusal {
    /// What the crew is told.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::HasApproach => "Remove the approach first",
            Self::PartOfApproach => "The approach cannot be changed",
            Self::PlanFull => "Route Waypoint Memory Full",
            Self::NavigatorOnly => "Select FPL Source External for procedures",
            Self::NavigatorLost => "External GPS navigator not available",
            Self::NavigatorOff => "The GPS navigator is not working",
            Self::NavigatorScale => "The GPS navigator sets the CDI scale",
            Self::PutAside => "Flight plan not available in an emergency glide",
            Self::WaypointExists => "Waypoint Already Exists",
            Self::PlanExists => "Route Already Exists",
            Self::NoCard => "No memory card",
            Self::CardBusy => "The memory card is in use",
        }
    }
}

impl Refusal {
    /// What the crew is told; nothing when the control is simply dead at the moment.
    #[must_use]
    pub const fn message(self) -> Option<&'static str> {
        Some(match self {
            Self::KeyInhibited
            | Self::NoReference
            | Self::NothingMeasured
            | Self::UnitSilent
            | Self::NoSuchItem
            | Self::NotArmed => return None,
            Self::AttitudeOrAirDataInvalid => "Attitude or air data invalid",
            Self::ServosUnavailable => "Autopilot servos not available",
            Self::PreflightTest => "Autopilot preflight test in progress",
            Self::NotInstalled => "Not installed",
            Self::NoGuidance => "No valid navigation signal",
            Self::NoVerticalProfile => "No vertical profile",
            Self::NoSuchRadio => "No such radio",
            Self::FrequencyOutOfRange => "Frequency out of range",
            Self::CodeOutOfRange => "Invalid transponder code",
            Self::NoDatabase => "Navigation database missing",
            Self::NoPosition => "No GPS position",
            Self::NoSuchWaypoint => "No such waypoint",
            Self::AirwayNotJoined => "Airway does not join those waypoints",
            Self::NoSuchProcedure => "Procedure is not in the database",
            Self::ProcedureNotFlyable => "Procedure has no flyable legs",
            Self::NoApproach => "No approach is loaded",
            Self::NoFinalCourse => "The approach has no final course",
            Self::NoMissedApproach => "No missed approach is loaded",
            Self::NoNextLeg => "No leg follows this one",
            Self::MemoryFull => "Flight plan memory is full",
            Self::FrequenciesFull => "User frequency memory is full",
            Self::NoSuchPlan => "No such flight plan",
            Self::ValueOutOfRange => "Value out of range",
            Self::Director(why) => why.message(),
            Self::Log(why) => why.message(),
            Self::Plan(why) => why.message(),
            Self::Link(why) => why.message(),
        })
    }
}
