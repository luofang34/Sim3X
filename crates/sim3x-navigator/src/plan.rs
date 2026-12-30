//! The flight plan, as far as the unit shows it, and what it asks to be done to it.
//!
//! The plan is not in here: it is with whoever flies by it, who tells the unit with every step
//! the part that it looks at ([`Navigator::plan_from`]) and does what it asks
//! ([`Navigator::take_request`]). So every screen that shows the plan shows the same one.

mod airway;
mod along;
mod catalog;
mod columns;
mod course;
mod direct;
mod finding;
mod guidance;
mod hold;
mod ident;
mod keys;
mod parallel;
mod places;
mod preview;
mod stored;
mod stretch;
mod work;

use sim3x_lines::{Direction, Height, Latitude, Longitude, Miles};

use crate::map::EditRequest;
use crate::navigator::Navigator;
use crate::procedures::{ApproachFix, ProcedureKind, ProcedureRequest, Procedures};
use crate::text::Text;
use crate::user::UserRequest;
use crate::view::Notice;

pub(crate) use airway::AirwayPage;
pub use airway::{
    AIRWAY_ROWS, AirwayAt, AirwayChoice, AirwayKey, AirwayList, AirwayName, AirwayRow, AirwayRows,
    AirwayTouch, Airways,
};
pub use along::AlongTrack;
pub(crate) use catalog::CatalogPage;
pub use catalog::{
    CATALOG_PLANS, CATALOG_ROWS, Catalog, CatalogKey, CatalogQuestion, CatalogRequest, CatalogRow,
    CatalogTouch, PlanName, RouteKey, StoredPlan,
};
pub use columns::{ColumnTouch, LegAltitude, LegMore, LegsAsked, PlanColumn};
pub use course::{CourseBy, LegCourse};
pub(crate) use direct::DirectPage;
pub use direct::{DirectTab, DirectTouch};
pub(crate) use finding::FindPage;
pub use finding::{Sought, WORD_PLACES, WaypointSource};
pub(crate) use guidance::GuidancePage;
pub use guidance::{
    CourseSource, Destination, Guidance, GuidanceTouch, Leg, LegBegin, LegPoint, Sequence, Stop,
};
pub(crate) use hold::HoldTimer;
pub use hold::{
    Hold, HoldAt, HoldLeg, HoldLegs, HoldLength, HoldNumber, HoldPage, HoldProgress, HoldShown,
    HoldTouch, HoldWay,
};
pub(crate) use ident::{IdentPage, Purpose};
pub use keys::{PlanKey, WaypointKey};
pub use parallel::{Beside, Hand, ParallelEnd, ParallelLimit, ParallelTouch, ParallelTrack};
pub use places::{Around, FOUND, NEAREST_NM, Place, Places, Search};
pub use preview::{
    PREVIEW_CORNERS, PREVIEW_MARKS, PREVIEW_ROWS, Preview, PreviewAsked, PreviewCorner, PreviewMap,
    PreviewMark, PreviewOf, PreviewRow,
};
pub(crate) use preview::{PREVIEW_IN_VIEW, PreviewPage, PreviewWay};
pub use stored::StoredRoute;
pub use stretch::{PlanPart, Stretch, StretchEnd, StretchFacts, SunTimes};
pub(crate) use work::PlanPage;
pub use work::{PlanNumber, PlanQuestion, PlanTouch};

/// Places of an identifier on the keypad (sec. 4.1).
pub const IDENT_PLACES: usize = 6;

/// What a point of the plan is called. One that lies along the plan from another has the longest
/// name (fig. 4-15).
pub type PointName = Text<12>;

/// Rows of the plan that the unit is told at once.
pub const PLAN_ROWS: usize = 16;

/// Points of the plan in view at once (sec. 4.2).
pub(crate) const PLAN_IN_VIEW: usize = 3;

/// The part of the plan that the unit is told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    /// The points at which it begins and ends. A plan of one point only ends.
    pub ends: [PointName; 2],
    /// How many legs it has.
    pub count: usize,
    /// How many rows its list has, with the airways as the unit [wants
    /// them](Navigator::airway_rows).
    pub lines: usize,
    /// The place in the list of the first of the rows.
    pub from: usize,
    /// The rows.
    pub rows: [Option<PlanRow>; PLAN_ROWS],
    /// The leg that is flown.
    pub active: Option<ActiveRow>,
    /// The point outside the plan to which the aircraft flies instead.
    pub direct: Option<Waypoint>,
    /// Where the aircraft is from the last airport of the plan.
    pub airport: Option<Apart>,
    /// What it has of procedures.
    pub procedures: Procedures,
    /// What there is of a course beside it.
    pub beside: Beside,
    /// The time is over at which the crew expected to be cleared on from a hold it has made.
    pub is_hold_expired: bool,
    /// The [waypoint of the crew](Navigator::descent_point) at which its descent ends, or the last
    /// one.
    pub descent: Option<DescentTarget>,
    /// What is known of the [stretch](Navigator::stretch) that the crew plans.
    pub stretch: Option<StretchFacts>,
}

/// The waypoint from which the end of a descent is counted (sec. 14.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DescentTarget {
    /// It.
    pub waypoint: Waypoint,
    /// How high it lies, if it is an airport.
    pub elevation: Option<Height>,
    /// No waypoint follows it.
    pub is_last: bool,
    /// How far it is along the plan, nautical miles. One that the aircraft has passed lies below
    /// zero.
    pub ahead_nm: Option<f64>,
    /// The aircraft is led by hand to the final course of an approach, or has the final approach fix
    /// behind it.
    pub is_final: bool,
}

/// Where the aircraft is from a place, straight over the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Apart {
    /// The true direction from there.
    pub direction: Direction,
    /// How far it is.
    pub distance: Miles,
}

/// The leg of the plan that is flown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveRow {
    /// Its place in the plan.
    pub place: usize,
    /// The place in the list of the row that stands for it.
    pub line: usize,
    /// The waypoint at its end, if the aircraft can fly direct to it.
    pub waypoint: Option<Waypoint>,
    /// It is flown to by itself and not from the point before.
    pub is_direct: bool,
}

/// A leg of the plan, or an airway or a procedure of it. What is not known, or was flown already,
/// is none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanRow {
    /// Its place in the plan. That of an airway or a procedure is the place of its first leg.
    pub place: usize,
    /// The point at its end, or what else ends it. It is empty for a procedure, which is
    /// [told](crate::Procedures) by itself.
    pub ident: PointName,
    /// The name of that point, or that of the airway.
    pub name: Text<24>,
    /// What is flown there.
    pub kind: RowKind,
    /// What that point is for in the approach.
    pub fix: Option<ApproachFix>,
    /// What is flown until it ends at no point.
    pub course: Option<LegCourse>,
    /// The waypoint at its end, if the aircraft can fly direct to it (sec. 5.2). Of an airway it
    /// is the one where that is joined.
    pub waypoint: Option<Waypoint>,
    /// It belongs to the airway in the last row of one before it.
    pub is_under_head: bool,
    /// Its true course.
    pub track: Option<Direction>,
    /// Its length, or how far it is still to its end.
    pub distance: Option<Miles>,
    /// How far it is to its end over all legs before it.
    pub total: Option<Miles>,
    /// It is flown beside the plan (sec. 4.3.5).
    pub is_beside: bool,
}

/// What a row of the plan stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowKind {
    /// The way to a waypoint.
    Waypoint(WaypointKind),
    /// The way to a point that the crew has put on it, before or behind a waypoint
    /// (sec. 4.2.1.4).
    AlongTrack,
    /// A holding pattern at the point before.
    Hold,
    /// A leg that ends at no point.
    Leg,
    /// All the way along an airway.
    Airway {
        /// How many legs it has.
        legs: usize,
    },
    /// All the way of a procedure (fig. 6-7, 6-14 and 6-22).
    Procedure(ProcedureKind),
}

impl RowKind {
    /// How many legs the row can stand for alone. None for a procedure, whose legs always have
    /// rows of their own.
    const fn legs(self) -> Option<usize> {
        match self {
            Self::Airway { legs } => Some(legs),
            Self::Procedure(_) => None,
            Self::Waypoint(_) | Self::AlongTrack | Self::Hold | Self::Leg => Some(1),
        }
    }
}

impl PlanRow {
    /// It, for whoever wants it again.
    pub(crate) const fn point(&self) -> PlanPoint {
        PlanPoint {
            place: self.place,
            ident: self.ident,
        }
    }

    /// Whether the row stands for legs that belong together and not for one.
    pub const fn is_head(&self) -> bool {
        matches!(self.kind, RowKind::Airway { .. } | RowKind::Procedure(_))
    }

    /// Whether the row is that of an airway.
    pub(crate) const fn is_airway(&self) -> bool {
        matches!(self.kind, RowKind::Airway { .. })
    }

    /// Whether the leg at `place` of the plan is the last of those the row stands for.
    fn ends_with(&self, place: usize) -> bool {
        let end = |legs| self.place.checked_add(legs);
        self.kind.legs().and_then(end) == place.checked_add(1)
    }
}

/// A row of the plan, by its place and by what stands there. The plan can change at another
/// screen: nothing is to be done to a row that has moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanPoint {
    /// Its place in the plan.
    pub place: usize,
    /// The name of the row.
    pub ident: PointName,
}

/// A waypoint as the databases have it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Waypoint {
    /// Its identifier.
    pub ident: PointName,
    /// What it is.
    pub kind: WaypointKind,
    /// Its latitude.
    pub latitude: Latitude,
    /// Its longitude.
    pub longitude: Longitude,
}

/// What a waypoint is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaypointKind {
    /// An airport.
    Airport,
    /// An intersection.
    Intersection,
    /// An omnidirectional range.
    Vor,
    /// A non-directional beacon.
    Ndb,
    /// A visual reporting point.
    Visual,
    /// One of the crew's own.
    User,
}

impl WaypointKind {
    /// Its letters.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Airport => "APT",
            Self::Intersection => "INT",
            Self::Vor => "VOR",
            Self::Ndb => "NDB",
            Self::Visual => "VRP",
            Self::User => "USR",
        }
    }
}

/// What the unit asks of whoever flies by the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlanRequest {
    /// Puts a point at the end of the plan (sec. 4.1).
    Append(Waypoint),
    /// Puts a point before another (sec. 4.2.1.2).
    InsertBefore(PlanPoint, Waypoint),
    /// Puts a point behind another (sec. 4.2.1.3).
    InsertAfter(PlanPoint, Waypoint),
    /// Puts a point so many nautical miles behind another on the way, or before it where that is
    /// negative (sec. 4.2.1.4).
    AlongTrack(PlanPoint, i16),
    /// Holds at a point of the plan, or changes how (sec. 4.2.3.1).
    HoldAt(PlanPoint, Hold),
    /// Holds at the aircraft's present position (`P.POS`).
    HoldHere(Hold),
    /// Takes a row out (sec. 4.2.1.5).
    Remove(PlanPoint),
    /// Flies along an airway up to a point of it (sec. 4.2.2).
    LoadAirway(AirwayAt, AirwayName, PointName),
    /// Takes an airway out with its points.
    RemoveAirway(PlanPoint),
    /// Flies the leg to a row (sec. 4.2.1.1).
    Activate(PlanPoint),
    /// Turns the plan round (sec. 4.3.2).
    Invert,
    /// Takes the plan away (sec. 4.3.8).
    Delete,
    /// Flies direct to a waypoint, on the true course if one is given (sec. 5.1), and holds there
    /// if a hold is (sec. 5.8).
    DirectTo(Waypoint, Option<Direction>, Option<Hold>),
    /// Ends that, and flies on along the plan (sec. 5.4).
    LeaveDirect,
    /// Holds a true course through the end of the leg (sec. 8.5).
    Hold(Direction),
    /// Lets it go.
    Release,
    /// Stops the plan on the leg that is flown.
    Suspend,
    /// Lets it go on.
    Resume,
    /// Flies beside the plan, or along it again (sec. 4.3.5).
    Parallel(Option<ParallelTrack>),
    /// Shows the other source on the course indicator (sec. 8.4).
    Follow(CourseSource),
    /// Does something with a procedure (sec. 6).
    Procedure(ProcedureRequest),
    /// Does something with the plans in memory (sec. 4.3.1 and 4.3.7).
    Catalog(CatalogRequest),
    /// Does something with the waypoints of the crew (sec. 7.7 and 7.8).
    User(UserRequest),
    /// Changes a copy of the plan on the map (sec. 8.3.3).
    OnMap(EditRequest),
}

impl Plan {
    /// The row at `line` of the list, if the unit was told it.
    pub(crate) fn row(&self, line: usize) -> Option<PlanRow> {
        let nth = line.checked_sub(self.from)?;
        self.rows.get(nth).copied().flatten()
    }

    /// The leg at `place`, if the unit was told it.
    pub(crate) fn leg(&self, place: usize) -> Option<PlanRow> {
        let is_it = |row: &PlanRow| row.place == place && !row.is_head();
        self.rows.iter().flatten().copied().find(is_it)
    }

    /// The row of the airway of which the first leg is at `place`.
    pub(crate) fn airway(&self, place: usize) -> Option<PlanRow> {
        let is_it = |row: &PlanRow| row.place == place && row.is_airway();
        self.rows.iter().flatten().copied().find(is_it)
    }

    /// The point at which the leg before the one at `place` ends.
    pub(crate) fn before(&self, place: usize) -> Option<PointName> {
        let last = place.checked_sub(1)?;
        let mut rows = self.rows.iter().flatten();
        rows.find(|row| row.ends_with(last)).map(|row| row.ident)
    }
}

impl Navigator {
    /// The plan that is flown, once the start pages are over.
    pub(crate) fn plan(&self) -> Option<&Plan> {
        self.inputs.plan.as_ref().filter(|_| self.is_started())
    }

    /// What the crew has asked to be done to the plan since this was last called.
    pub const fn take_request(&mut self) -> Option<PlanRequest> {
        self.session.request.take()
    }

    /// The number of the plan in the catalogue to which that is to be done. None if it is for the
    /// one that is flown.
    pub const fn request_for(&self) -> Option<u32> {
        self.session.request_for
    }

    /// What was asked last could not be done.
    pub const fn refuse_request(&mut self) {
        self.session.notice = Some(Notice::NotPossible);
        self.session.asks_hold = false;
    }
}
