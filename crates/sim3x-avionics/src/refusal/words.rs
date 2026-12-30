//! The words for each refusal, as the crew reads them.

use super::{DirectorRefusal, LinkRefusal, LogRefusal, PlanRefusal, Refusal};

impl Refusal {
    /// What the crew is told; nothing when the control is simply dead at the moment.
    #[must_use]
    pub const fn message(self) -> Option<&'static str> {
        Some(match self {
            Self::KeyInhibited
            | Self::NoReference
            | Self::NothingMeasured
            | Self::UnitSilent
            | Self::UnitFailed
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
            Self::NoVerticalPath => "The navigator gives no VNAV path here",
            Self::OnApproachPath => "No VNAV on the approach path",
            Self::OnGround => "No VNAV on the ground",
            Self::SourceNotGps => "VNAV needs GPS as the source",
            Self::CourseHeld => "No VNAV while OBS holds a course",
            Self::PastFinalFix => "No VNAV past the final approach fix",
            Self::DeadReckoning => "No VNAV in dead reckoning",
            Self::ParallelTrack => "No VNAV on a parallel track",
            Self::TooSteep => "Attitude too steep for autopilot",
        }
    }
}

impl PlanRefusal {
    /// What the crew is told.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::HasApproach => "Remove the approach first",
            Self::PartOfApproach => "The approach cannot be changed",
            Self::NoHoldAhead => "No hold ahead on the approach",
            Self::NoParallel => "Parallel track not supported on this leg",
            Self::PlanFull => "Route Waypoint Memory Full",
            Self::NavigatorOnly => "Select FPL Source External for procedures",
            Self::NavigatorLost => "External GPS navigator not available",
            Self::NavigatorOff => "The GPS navigator is not working",
            Self::NavigatorDeclines => "External FPL XFILL is off at the navigator",
            Self::NavigatorScale => "The GPS navigator sets the CDI scale",
            Self::PutAside => "Flight plan not available in an emergency glide",
            Self::WaypointExists => "Waypoint Already Exists",
            Self::PlanExists => "Route Already Exists",
            Self::NoCard => "No memory card",
            Self::CardBusy => "The memory card is in use",
        }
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
