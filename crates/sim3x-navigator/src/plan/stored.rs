//! The list of the plan that the crew works on: the one that is flown, or one of the catalogue
//! while that is changed (sec. 4.3.7 and 4.3.7.4). Both have the same pages. The legs of either
//! stand in a list too while the crew plans along it (sec. 14.4.2 and 14.5.2).

use crate::home::{DescentPage, StretchPage, UtilityPage};
use crate::navigator::Navigator;
use crate::pages::Page;
use crate::procedures::Procedures;
use crate::scroll::Scroll;

use super::{DirectPage, DirectTab, PLAN_IN_VIEW, PLAN_ROWS, Plan, PlanName, PlanPage};

/// A plan of the catalogue that the crew changes, or along which it plans.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StoredRoute {
    /// Its number.
    pub number: u32,
    /// Its name. One that is not in the catalogue has none.
    pub name: PlanName,
    /// The part of it that the unit wants. Nobody flies it.
    pub plan: Plan,
}

impl Plan {
    /// The rows of the list, and the key for one more point (sec. 4.1).
    fn rows(&self) -> usize {
        self.lines.saturating_add(1)
    }

    /// Where the list stands until the crew moves it: with the leg that is flown in view, and
    /// the point where it begins. That is assumed.
    fn top(&self) -> Scroll {
        Scroll::at(self.active.map_or(0, |row| row.line.saturating_sub(1)))
    }

    /// The first row to be told of a list that the crew has `moved`.
    fn wanted_from(&self, moved: Option<Scroll>) -> usize {
        const BEFORE: usize = (PLAN_ROWS - PLAN_IN_VIEW) / 2;
        let first = moved.unwrap_or(self.top()).first(self.rows(), PLAN_IN_VIEW);
        first.saturating_sub(BEFORE)
    }
}

impl Navigator {
    /// The list on which the page stands that is shown. Those for a direct course and all that
    /// do not lead back to a list belong to none.
    fn list_below(&self) -> Option<PlanPage> {
        for page in self.session.pages.down() {
            match page {
                Page::Plan(list @ (PlanPage::List(_) | PlanPage::Stored(..))) => return Some(list),
                Page::Plan(PlanPage::Direct(_)) => return None,
                Page::Plan(_) | Page::Procedures(_) => {}
                _ => return None,
            }
        }
        None
    }

    /// The number of the plan in the catalogue that the crew changes. What the unit
    /// [asks](Self::take_request) then is for [that one](Self::request_for).
    pub fn edits(&self) -> Option<u32> {
        match self.list_below() {
            Some(PlanPage::Stored(number, _)) => Some(number),
            _ => None,
        }
    }

    /// The number of the plan in the catalogue of which the unit wants to be told the list: of the
    /// one that the crew [changes](Self::edits), or along which it [plans](Self::stretch).
    pub fn lists(&self) -> Option<u32> {
        self.edits().or_else(|| self.stretch_stored())
    }

    /// The first row of the plan that is flown that the unit wants to be told. A list that is
    /// moved finds rows on either side of those in view, and so do the pages for one of them.
    pub fn plan_from(&self) -> usize {
        let list = |page| match page {
            Page::Plan(PlanPage::List(moved)) => Some(moved),
            Page::Plan(PlanPage::Direct(DirectPage {
                tab: DirectTab::Plan,
                scroll,
                ..
            })) => Some(Some(scroll)),
            Page::Utilities(UtilityPage::Descent(DescentPage::Targets(scroll))) => {
                Some(Some(Scroll::at(self.first_target(scroll))))
            }
            Page::Utilities(UtilityPage::Stretch(StretchPage::Legs(scroll))) => Some(Some(scroll)),
            _ => None,
        };
        let moved = self.session.pages.down().find_map(list).flatten();
        self.plan().map_or(0, |plan| plan.wanted_from(moved))
    }

    /// The first row of the one [of the catalogue](Self::lists).
    pub fn stored_from(&self) -> usize {
        let moved = match (self.list_below(), self.session.pages.shown) {
            (Some(PlanPage::Stored(_, moved)), _) => moved,
            (_, Page::Utilities(UtilityPage::Stretch(StretchPage::Legs(scroll)))) => Some(scroll),
            _ => None,
        };
        let told = self.lists().and_then(|number| self.stored_route(number));
        told.map_or(0, |route| route.plan.wanted_from(moved))
    }

    /// What the unit was told of the plan with this number.
    pub(crate) fn stored_route(&self, number: u32) -> Option<&StoredRoute> {
        let listed = self.catalog()?.listed.as_ref();
        listed.filter(|route| route.number == number)
    }

    /// The plan that the crew works on.
    pub(crate) fn worked_plan(&self) -> Option<&Plan> {
        let Some(number) = self.edits() else {
            return self.plan();
        };
        Some(&self.stored_route(number)?.plan)
    }

    /// What it has of procedures. Without a plan there are none.
    pub(crate) fn procedures(&self) -> Procedures {
        let plan = self.worked_plan();
        plan.map(|plan| plan.procedures).unwrap_or_default()
    }

    /// How many legs it has.
    pub(crate) fn plan_count(&self) -> usize {
        self.worked_plan().map_or(0, |plan| plan.count)
    }

    /// The rows of its list, and the key for one more point.
    pub(crate) fn plan_rows(&self) -> usize {
        self.worked_plan().map_or(1, Plan::rows)
    }

    /// The rows of the list without that key.
    pub(crate) fn plan_lines(&self) -> usize {
        self.worked_plan().map_or(0, |plan| plan.lines)
    }

    /// Where the list stands that was opened with `moved`: where the crew has moved it.
    pub(crate) fn list_scroll(&self, moved: Option<Scroll>) -> Scroll {
        moved.unwrap_or(self.plan_top())
    }

    /// Where it stands until then.
    pub(crate) fn plan_top(&self) -> Scroll {
        self.worked_plan().map_or(Scroll::at(0), Plan::top)
    }
}
