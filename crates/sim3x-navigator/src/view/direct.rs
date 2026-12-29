//! What stands on the page for a direct course (190-01004-03 Rev. P, sec. 5).

use sim3x_lines::{Direction, Miles};

use crate::navigator::Navigator;
use crate::plan::{
    DirectPage, DirectTab, PLAN_IN_VIEW, Place, PlanRow, PointName, RowKind, Waypoint,
};
use crate::text::Text;
use crate::view::LINES_IN_VIEW;
use crate::view::angle::Angle;

/// The page for a direct course: the tab that is chosen, and what stands beside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DirectView {
    /// The waypoint, and what is done with it (fig. 5-1).
    Waypoint {
        /// It, once one was chosen.
        chosen: Option<Waypoint>,
        /// What the databases have of it, and the way to it.
        place: Option<Place>,
        /// The bearing to it.
        bearing: Option<Angle>,
        /// The course that would be flown.
        course: Option<Angle>,
        /// The course away from it on which the hold there lies: that of fig. 5-13, where the one
        /// to it was entered.
        hold: Option<Angle>,
    },
    /// A list to choose one from.
    List(DirectList),
}

impl DirectView {
    /// What stands in the place of a waypoint.
    pub const EMPTY: &str = "Select Waypoint";

    /// The tab that is chosen.
    pub const fn tab(&self) -> DirectTab {
        match self {
            Self::Waypoint { .. } => DirectTab::Waypoint,
            Self::List(DirectList::Plan(_)) => DirectTab::Plan,
            Self::List(DirectList::Nearest(_)) => DirectTab::Nearest,
        }
    }
}

/// A list of waypoints on that page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DirectList {
    /// Those of the plan (fig. 5-4).
    Plan([Option<DirectLine>; PLAN_IN_VIEW]),
    /// The nearest airports (fig. 5-6).
    Nearest([Option<NearestLine>; LINES_IN_VIEW]),
}

/// A row of the plan in that list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectLine {
    /// The point at its end, or what is flown until it ends at none.
    pub ident: PointName,
    /// The name of that point.
    pub name: Text<24>,
    /// What is flown there.
    pub kind: RowKind,
    /// The aircraft can fly direct to it. It cannot to a hold (sec. 5.2).
    pub works: bool,
}

impl From<PlanRow> for DirectLine {
    fn from(row: PlanRow) -> Self {
        Self {
            ident: row.ident,
            name: row.name,
            kind: row.kind,
            works: row.waypoint.is_some(),
        }
    }
}

/// An airport in that list, and the way to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearestLine {
    /// Its identifier.
    pub ident: PointName,
    /// Its name.
    pub name: Text<24>,
    /// How far it is.
    pub distance: Option<Miles>,
    /// Which way it lies, from the track of the aircraft.
    pub ahead: Option<Direction>,
}

impl From<Place> for NearestLine {
    fn from(place: Place) -> Self {
        Self {
            ident: place.waypoint.ident,
            name: place.name,
            distance: place.distance,
            ahead: place.ahead,
        }
    }
}

impl Navigator {
    pub(super) fn direct_view(&self, page: DirectPage) -> DirectView {
        match page.tab {
            DirectTab::Waypoint => {
                let place = self.places().and_then(|places| {
                    let [place, ..] = places.found;
                    place
                });
                let from = self.memory.settings.units.angle;
                let angle = |direction| Angle { direction, from };
                DirectView::Waypoint {
                    chosen: page.chosen,
                    place,
                    bearing: place.and_then(|place| self.angle(place.bearing?)),
                    course: self.direct_course(page).map(angle),
                    hold: page.hold.and_then(|hold| hold.outbound()).map(angle),
                }
            }
            DirectTab::Plan => {
                let first = page.scroll.first(self.plan_lines(), PLAN_IN_VIEW);
                let line = |nth: usize| {
                    let row = self.plan()?.row(first.saturating_add(nth))?;
                    (!row.is_head()).then_some(DirectLine::from(row))
                };
                DirectView::List(DirectList::Plan(core::array::from_fn(line)))
            }
            DirectTab::Nearest => {
                let mut places = self.places_from(page.scroll);
                let lines = core::array::from_fn(|_| places.next().map(NearestLine::from));
                DirectView::List(DirectList::Nearest(lines))
            }
        }
    }
}
