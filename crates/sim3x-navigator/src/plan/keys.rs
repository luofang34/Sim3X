//! The keys of the options of a waypoint and of the menu of the plan (sec. 4.2.1 and 4.3).

use super::{PlanPoint, RowKind, WaypointKind};

/// A key of the options of a waypoint (sec. 4.2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaypointKey {
    /// Flies the leg to it.
    Activate,
    /// Loads a procedure of it.
    LoadProcedure,
    /// Puts another before it.
    InsertBefore,
    /// Puts another behind it.
    InsertAfter,
    /// Shows what is known of it.
    Info,
    /// Puts a point before or behind it on the way.
    AlongTrack,
    /// Holds at it.
    Hold,
    /// Flies on along an airway.
    LoadAirway,
    /// Takes it out.
    Remove,
}

/// A key of the menu of the plan (sec. 4.3). Those for the descent and for the temperature are
/// missing: an installer has to enable them, and none is known to have done so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlanKey {
    /// The plans in memory.
    Catalog,
    /// Keeps this one there.
    Store,
    /// Takes it away.
    Delete,
    /// Chooses what stands beside its points.
    DataFields,
    /// Shows it on a map.
    Preview,
    /// Flies beside it.
    ParallelTrack,
    /// Turns it round.
    Invert,
    /// Enters a holding pattern at the aircraft's present position (`P.POS`).
    HoldHere,
}

impl WaypointKey {
    /// Every key, as they stand on the page.
    pub const ALL: [Self; 9] = [
        Self::Activate,
        Self::LoadProcedure,
        Self::InsertBefore,
        Self::InsertAfter,
        Self::Info,
        Self::AlongTrack,
        Self::Hold,
        Self::LoadAirway,
        Self::Remove,
    ];

    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Activate => "Activate Leg",
            Self::LoadProcedure => "Load PROC",
            Self::InsertBefore => "Insert Before",
            Self::InsertAfter => "Insert After",
            Self::Info => "Waypoint Info",
            Self::AlongTrack => "Along Track",
            Self::Hold => "Hold at WPT",
            Self::LoadAirway => "Load Airway",
            Self::Remove => "Remove",
        }
    }

    /// Whether the key is there for a row of `kind`, and then whether it does something. The
    /// options of a hold are only to take it out (sec. 4.2.3.2). Procedures are those of
    /// airports, and airways lead over other points (fig. 4-1). The first point of a plan has no
    /// leg that leads to it (fig. 4-4).
    pub const fn at(self, point: PlanPoint, kind: RowKind) -> Option<bool> {
        let is_airport = matches!(kind, RowKind::Waypoint(WaypointKind::Airport));
        let is_waypoint = matches!(kind, RowKind::Waypoint(_));
        match (self, kind) {
            // A procedure has options of its own.
            (_, RowKind::Procedure(_)) => None,
            (Self::Remove, _) => Some(true),
            (_, RowKind::Hold) => None,
            (Self::LoadProcedure, _) if !is_airport => None,
            (Self::LoadAirway, _) if is_airport => None,
            (Self::Activate, _) if point.place == 0 => Some(false),
            (Self::Hold, RowKind::AlongTrack) => Some(true),
            (Self::LoadAirway | Self::Info | Self::AlongTrack | Self::Hold, _) => Some(is_waypoint),
            _ => Some(true),
        }
    }
}

impl PlanKey {
    /// Every key, as they stand on the page.
    pub const ALL: [Self; 8] = [
        Self::Catalog,
        Self::Store,
        Self::Delete,
        Self::Preview,
        Self::ParallelTrack,
        Self::Invert,
        Self::HoldHere,
        Self::DataFields,
    ];

    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Catalog => "Catalog",
            Self::Store => "Store",
            Self::Delete => "Delete",
            Self::DataFields => "Edit Data Fields",
            Self::Preview => "Preview",
            Self::ParallelTrack => "Parallel Track",
            Self::Invert => "Invert",
            Self::HoldHere => "Hold at P.POS",
        }
    }
}
