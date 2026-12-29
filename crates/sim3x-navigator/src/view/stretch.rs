//! The stretch that the crew plans, as it stands on the pages for it (sec. 14.5).

use crate::home::{StretchMode, StretchPage};
use crate::navigator::Navigator;
use crate::place::WrittenAngle;
use crate::plan::{PlanPart, PointName, Waypoint};
use crate::text::Text;
use crate::view::LINES_IN_VIEW;

/// The stretch on the page with what the crew sets, and on that with what is worked out
/// (fig. 14-25 to 14-28, 14-33 and 14-36).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StretchView {
    /// What it is chosen from.
    pub mode: StretchMode,
    /// It begins at the aircraft.
    pub begins_here: bool,
    /// Where that is.
    pub here: Option<[WrittenAngle; 2]>,
    /// What the points are called at which it begins and ends. One that is not known is empty.
    pub names: [PointName; 2],
    /// The waypoints there, as far as they are chosen or the leg that is flown has them.
    pub waypoints: [Option<Waypoint>; 2],
    /// It is all of the plan.
    pub is_whole: bool,
    /// 'Prev' and 'Next' lead somewhere.
    pub leads: [bool; 2],
    /// There is a plan, and there are legs to choose from.
    pub has: [bool; 2],
}

impl StretchView {
    /// The key for the place of the aircraft.
    pub const HERE: &str = "P.POS";
    /// The names of the keys for what the stretch is chosen from, for the plan and for its leg.
    pub const NAMES: [&str; 3] = ["Mode", "Flight Plan", "Leg"];
    /// The plan that is flown.
    pub const ACTIVE: &str = "Active FPL";
    /// What stands behind the points of all of the plan.
    pub const WHOLE: &str = "(Cum)";
    /// The keys for the leg before and the one behind.
    pub const BESIDE: [&str; 2] = ["Prev", "Next"];
}

/// The list from which it is chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StretchList {
    /// The plan that is flown, by the points where it begins and ends (fig. 14-34).
    Plans([PointName; 2]),
    /// All of the plan, and its legs (fig. 14-35).
    Legs([Option<StretchLine>; LINES_IN_VIEW]),
}

impl StretchList {
    /// What stands behind the plan that is flown.
    pub const ACTIVE: &str = "(Active)";

    /// The title of the list.
    pub const fn title(&self) -> &'static str {
        match self {
            Self::Plans(_) => "Select Flight Plan",
            Self::Legs(_) => "Select Leg",
        }
    }
}

/// A line of the list with the legs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StretchLine {
    /// The points between which it lies.
    pub names: [PointName; 2],
    /// It is all of the plan.
    pub is_whole: bool,
    /// It is the one that is chosen.
    pub is_chosen: bool,
}

impl Navigator {
    /// None while no page is open that needs it.
    pub(super) fn stretch_view(&self) -> Option<StretchView> {
        let plan = self.stretch_plan()?;
        let facts = self.stretch_facts();
        let position = self.position();
        let waypoints = match plan.mode {
            StretchMode::Points => {
                // What was chosen just now stands there before anything is known of it.
                let [from, to] = plan.ends;
                let [first, last] = facts.map_or([None; 2], |facts| facts.waypoints);
                let from = from.or(first).filter(|_| !plan.begins_here);
                [from, to.or(last)]
            }
            StretchMode::Plan => [None; 2],
        };
        let names = match plan.mode {
            StretchMode::Points => {
                waypoints.map(|end| end.map_or(Text::EMPTY, |waypoint| waypoint.ident))
            }
            StretchMode::Plan => facts.map_or([Text::EMPTY; 2], |facts| facts.names),
        };
        let beside = facts.map_or([None; 2], |facts| facts.beside);
        let count = self.plan_count();
        Some(StretchView {
            mode: plan.mode,
            begins_here: plan.begins_here,
            here: position.map(|position| self.written(position.latitude, position.longitude)),
            names,
            waypoints,
            is_whole: self.stretch_part() == Some(PlanPart::Whole),
            leads: beside.map(|part| part.is_some()),
            has: [count > 0, count > 1],
        })
    }

    /// The part of the plan that is chosen.
    fn stretch_part(&self) -> Option<PlanPart> {
        self.stretch_facts()?.part
    }

    pub(super) fn stretch_list(&self, page: StretchPage) -> StretchList {
        match page {
            StretchPage::Plans => {
                StretchList::Plans(self.plan().map_or([Text::EMPTY; 2], |plan| plan.ends))
            }
            StretchPage::Legs(scroll) => StretchList::Legs(core::array::from_fn(|line| {
                let (part, names) = self.stretch_line(scroll, line)?;
                Some(StretchLine {
                    names,
                    is_whole: part == PlanPart::Whole,
                    is_chosen: self.stretch_part() == Some(part),
                })
            })),
        }
    }
}
