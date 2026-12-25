//! The messages of the system: what they say, and what holds them.
//!
//! Most messages have a cause that lasts, and go when it ends. The others tell of something
//! that happened; those go some time after the pilot has read them.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::navdata::{Database, NavDb, PointKind};
use crate::refusal::Refusal;
use crate::sensed::Unit;

use super::Suite;
use super::fms::{Fms, PlanCommand, PlanLeg, PointOrigin};
use super::receiver::GpsState;
use super::status::AhrsInput;

/// The autopilot's message that a descent waits for the crew.
const SELECT_LOWER: &str = "VNAV Unavailable - Select altitude for descent";
/// A point of a stored plan this far from the database's has moved, nautical miles.
const MOVED_NM: f64 = 0.1;

/// Messages that say the same whatever they are about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Notice {
    /// The final altitude of the vertical profile is near.
    ApproachingTarget,
    /// The descent of the vertical profile starts within a minute.
    ApproachingProfile,
    /// A change of the plan ended vertical navigation.
    VnavCancelled,
    /// A file was read from the memory card or written to it.
    TransferComplete,
    /// The tanks are to be changed.
    SwitchTanks,
    /// The turn ahead is steep.
    SteepTurn,
    /// The satellite signal is lost.
    LostReception,
    /// Two proximity circles overlap.
    ProximityOverlap,
    /// What the unit remembers cannot be saved.
    MemoryFull,
    /// No more plans can be stored.
    RouteMemoryFull,
    /// A plan that came in had more points than there is room for.
    RouteTruncated,
    /// The track log is full and its recording has ended.
    TrackLogFull,
    /// No more waypoints can be stored.
    WaypointMemoryFull,
    /// A point of a stored plan is not in the database any more.
    WaypointDeleted,
    /// A point of a stored plan is elsewhere in the database.
    WaypointMoved,
    /// The active plan has a point the database does not know.
    PointUnknown,
    /// The display is being demonstrated.
    Demonstration,
}

impl Notice {
    /// What the crew reads.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::ApproachingTarget => "Approaching Target Altitude",
            Self::ApproachingProfile => "Approaching VNAV Profile",
            Self::VnavCancelled => "VNAV Cancelled",
            Self::TransferComplete => "Transfer Complete",
            Self::SwitchTanks => "Switch Fuel Tanks",
            Self::SteepTurn => "Steep Turn Ahead",
            Self::LostReception => "Lost Satellite Reception",
            Self::ProximityOverlap => "Proximity Waypoints Overlap",
            Self::MemoryFull => "Memory Full",
            Self::RouteMemoryFull => "Route Memory Full",
            Self::RouteTruncated => "Route Truncated",
            Self::TrackLogFull => "Track Log Full",
            Self::WaypointMemoryFull => "Waypoint Memory Full",
            Self::WaypointDeleted => "Aviation waypoint was deleted",
            Self::WaypointMoved => "Aviation waypoint has moved",
            Self::PointUnknown => "Point no longer in navigation database",
            Self::Demonstration => "Demo Mode - Do not use for navigation",
        }
    }

    /// Whether it is about what is installed, and not about the flight.
    const fn is_of_the_system(self) -> bool {
        matches!(
            self,
            Self::WaypointDeleted | Self::WaypointMoved | Self::PointUnknown | Self::Demonstration
        )
    }

    /// The guide's own words for a command refused for want of memory.
    pub(super) const fn of(refusal: Refusal, command: &Command) -> Option<Self> {
        match (refusal, command) {
            (Refusal::MemoryFull, Command::Plan(PlanCommand::User(_))) => {
                Some(Self::WaypointMemoryFull)
            }
            (Refusal::MemoryFull, Command::Plan(_) | Command::Navigator(_)) => {
                Some(Self::RouteMemoryFull)
            }
            _ => None,
        }
    }
}

/// What holds a message now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Cause {
    /// What the message is about. A cause that changes its text keeps this.
    pub(super) about: String,
    /// What the crew reads.
    pub(super) text: String,
    /// A message that becomes more urgent is new to the pilot.
    pub(super) urgency: u8,
    /// It is about what is installed, and not about the flight.
    pub(super) system: bool,
}

impl Cause {
    /// A message that is about just what it says.
    pub(super) fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            about: text.clone(),
            text,
            urgency: 0,
            system: false,
        }
    }

    /// A message about what is installed.
    fn system(text: impl Into<String>) -> Self {
        Self {
            system: true,
            ..Self::new(text)
        }
    }

    /// A message about `subject`, whose text changes with the `urgency`.
    pub(super) fn about(subject: &str, text: String, urgency: u8) -> Self {
        Self {
            about: subject.to_owned(),
            text,
            urgency,
            system: false,
        }
    }
}

impl From<Notice> for Cause {
    fn from(notice: Notice) -> Self {
        Self {
            system: notice.is_of_the_system(),
            ..Self::new(notice.text())
        }
    }
}

/// What the avionics have found out about their database, which is looked at now and then.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) struct Installed {
    missing: Vec<Database>,
    notices: Vec<Notice>,
}

impl Installed {
    pub(super) fn look(fms: &Fms, db: &dyn NavDb) -> Self {
        let missing = db.missing();
        let mut notices = Vec::new();
        // Without a database every waypoint would count as deleted.
        if !missing.contains(&Database::Navigation) {
            let stored = fms.stored.iter().flat_map(|plan| &plan.legs);
            let found: Vec<_> = stored.map(|leg| find(leg, db)).collect();
            if found.contains(&Found::Nowhere) {
                notices.push(Notice::WaypointDeleted);
            }
            if found.contains(&Found::Elsewhere) {
                notices.push(Notice::WaypointMoved);
            }
            let mut flown = fms.plan.legs.iter();
            if flown.any(|leg| find(leg, db) == Found::Nowhere) {
                notices.push(Notice::PointUnknown);
            }
        }
        Self { missing, notices }
    }

    /// There is a navigation database.
    pub(super) fn has_navigation(&self) -> bool {
        !self.missing.contains(&Database::Navigation)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Found {
    Here,
    Elsewhere,
    Nowhere,
}

/// Where the database has the point of `planned`. It is asked only for what it lists by
/// name: not for what the pilot stored, nor for the fixes of a procedure.
fn find(planned: &PlanLeg, db: &dyn NavDb) -> Found {
    let Some(point) = planned.point() else {
        return Found::Here;
    };
    let published = matches!(
        point.kind,
        PointKind::Airport
            | PointKind::Vor
            | PointKind::Ndb
            | PointKind::Fix
            | PointKind::VisualPoint
    );
    if !published || matches!(planned.origin, PointOrigin::Procedure(_)) {
        return Found::Here;
    }
    let named = db.named(&point.ident, point.at);
    let mut alike = named.iter().filter(|known| known.kind == point.kind);
    match alike.next() {
        None => Found::Nowhere,
        Some(known) if known.at.distance_nm(point.at) > MOVED_NM => Found::Elsewhere,
        Some(_) => Found::Here,
    }
}

impl Suite {
    /// Everything that holds a message now.
    pub(super) fn message_causes(&self) -> Vec<Cause> {
        let mut causes = Vec::new();
        let mut hold = |notice: Notice, holds: bool| {
            if holds {
                causes.push(Cause::from(notice));
            }
        };
        let logs = &self.logs;
        hold(Notice::Demonstration, self.sensed.demonstration);
        hold(Notice::LostReception, self.receiver.state == GpsState::Lost);
        hold(Notice::MemoryFull, self.status.memory_full);
        hold(Notice::TrackLogFull, logs.track.full);
        hold(Notice::ProximityOverlap, self.proximity.overlap());
        for notice in &self.installed.notices {
            hold(*notice, true);
        }
        causes.extend(self.fms.notices().map(Cause::system));
        causes.extend(self.sensed.faults.iter().map(|f| Cause::system(f.text())));
        causes.extend(self.status.lacking.iter().map(|input| {
            Cause::system(match input {
                AhrsInput::Gps => "AHRS not receiving GPS data",
                AhrsInput::AirData => "AHRS not receiving air data",
                AhrsInput::Magnetometer => "AHRS not receiving magnetometer data",
            })
        }));
        let display = Unit::Display.name();
        causes.extend(self.installed.missing.iter().map(|database| {
            Cause::system(format!("{display} {} database missing", database.name()))
        }));
        if self.afcs.waits_for_lower_altitude(&self.situation()) {
            causes.push(Cause::new(SELECT_LOWER));
        }
        causes.extend(self.near_circles());
        causes.extend(self.advisories.causes());
        causes.extend(self.hazards.airspace_causes());
        causes
    }

    /// The proximity circles the aircraft is in.
    fn near_circles(&self) -> impl Iterator<Item = Cause> + '_ {
        let fix = self.sensed.gps.filter(|_| self.settings.alarms.proximity);
        let points = self.proximity.points.iter();
        points
            .filter(move |kept| fix.is_some_and(|fix| kept.holds(fix.at)))
            .map(|kept| Cause::new(format!("Proximity Alarm {}", kept.point.ident)))
    }
}
