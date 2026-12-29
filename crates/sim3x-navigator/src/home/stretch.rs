//! How the crew chooses the stretch that it plans (190-01004-03 Rev. P, sec. 14.4 and 14.5):
//! between two places, or along a plan, which is the one that is flown or one of the catalogue.
//!
//! Where the section leaves it open 190-02327-03 Rev. H, "Fuel Planning", tells how it begins:
//! with two places, with the plan that is flown, and with all of that. Assumed: the choice does
//! not outlast the power, one leg that has left the plan leaves all of it chosen, another plan is
//! chosen with all of it, and once a plan has left the catalogue nothing is known of it until the
//! crew chooses another.

use sim3x_lines::Refused;

use crate::choices::choices;
use crate::navigator::Navigator;
use crate::pages::Page;
use crate::plan::{Plan, PlanName, PlanPart, PointName, Purpose, Stretch, StretchEnd, Waypoint};
use crate::scroll::Scroll;
use crate::view::LINES_IN_VIEW;

use super::{FuelPage, TripPlanPage, UtilityPage};

choices!(
    /// What the crew chooses a stretch from.
    StretchMode {
        /// Two places.
        Points => "Point to Point",
        /// A plan.
        Plan => "Flight Plan",
    }
);

/// The page for which a stretch is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Planner {
    /// That for the fuel.
    Fuel,
    /// That for a trip.
    Trip,
}

/// An end of a stretch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StretchSide {
    /// Where it begins.
    From,
    /// Where it ends.
    To,
}

impl StretchSide {
    /// Both.
    pub const ALL: [Self; 2] = [Self::From, Self::To];

    /// The name of its key.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::From => "From",
            Self::To => "To",
        }
    }
}

/// A touch that has to do with the stretch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StretchTouch {
    /// 'Mode'.
    Mode,
    /// 'P.POS', which has it begin at the aircraft.
    Here,
    /// 'From' or 'To'.
    End(StretchSide),
    /// 'Flight Plan'.
    Plan,
    /// 'Leg'.
    Leg,
    /// A line of a list, by its place in view.
    Line(usize),
    /// 'Prev'.
    Before,
    /// 'Next'.
    Behind,
}

/// A list from which it is chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum StretchPage {
    /// The plans.
    Plans(Scroll),
    /// All of the plan, and its legs.
    Legs(Scroll),
}

/// A plan along which the crew can plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanChoice {
    /// The one that is flown, by the points where it begins and ends.
    Active([PointName; 2]),
    /// One of the catalogue, by its name.
    Stored(PlanName),
}

/// What the crew has chosen on one of the pages for planning.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct StretchPlan {
    pub(crate) mode: StretchMode,
    pub(crate) begins_here: bool,
    /// The waypoints between which it lies.
    pub(crate) ends: [Option<Waypoint>; 2],
    /// The number of the plan in the catalogue along which it lies. None for the one that is
    /// flown.
    pub(crate) stored: Option<u32>,
    pub(crate) part: PlanPart,
}

impl StretchPlan {
    fn stretch(&self) -> Stretch {
        match self.mode {
            StretchMode::Points => {
                let chosen =
                    |end: Option<Waypoint>| end.map_or(StretchEnd::Leg, StretchEnd::Waypoint);
                let [from, to] = self.ends.map(chosen);
                let from = if self.begins_here {
                    StretchEnd::Aircraft
                } else {
                    from
                };
                Stretch::Between([from, to])
            }
            StretchMode::Plan => Stretch::Plan(self.stored, self.part),
        }
    }
}

impl Navigator {
    /// The stretch that the crew plans, while a page is open that needs it. Whoever has the plan
    /// tells how long it is.
    pub fn stretch(&self) -> Option<Stretch> {
        Some(self.stretch_plan()?.stretch())
    }

    /// What was chosen for the page that is open.
    pub(crate) fn stretch_plan(&self) -> Option<&StretchPlan> {
        Some(match self.planner()? {
            Planner::Fuel => &self.session.fuel.stretch,
            Planner::Trip => &self.session.trip_plan.stretch,
        })
    }

    fn stretch_plan_mut(&mut self) -> Option<&mut StretchPlan> {
        Some(match self.planner()? {
            Planner::Fuel => &mut self.session.fuel.stretch,
            Planner::Trip => &mut self.session.trip_plan.stretch,
        })
    }

    /// The page that is open, or on which the pages stand that are.
    pub(super) fn planner(&self) -> Option<Planner> {
        self.session.pages.down().find_map(|page| match page {
            Page::Utilities(UtilityPage::Fuel(_)) => Some(Planner::Fuel),
            Page::Utilities(UtilityPage::TripPlan(_)) => Some(Planner::Trip),
            _ => None,
        })
    }

    pub(super) fn touch_stretch(
        &mut self,
        page: UtilityPage,
        touch: StretchTouch,
    ) -> Result<(), Refused> {
        let [before, behind] = self.stretch_facts().map_or([None; 2], |facts| facts.beside);
        let [has_plans, has_legs] = self.stretch_has();
        let is_set = matches!(
            page,
            UtilityPage::Fuel(FuelPage::Shown) | UtilityPage::TripPlan(TripPlanPage::Shown)
        );
        let is_worked_out = matches!(
            page,
            UtilityPage::Fuel(FuelPage::Results) | UtilityPage::TripPlan(TripPlanPage::Results)
        );
        let plan = self.stretch_plan_mut().ok_or(Refused::KeyInhibited)?;
        match (touch, plan.mode) {
            (StretchTouch::Mode, mode) if is_set => {
                plan.mode = match mode {
                    StretchMode::Points => StretchMode::Plan,
                    StretchMode::Plan => StretchMode::Points,
                };
            }
            (StretchTouch::Here, StretchMode::Points) if is_set => {
                plan.begins_here = !plan.begins_here;
            }
            (StretchTouch::End(side), StretchMode::Points)
                if is_set && (side == StretchSide::To || !plan.begins_here) =>
            {
                return self.open_ident(Purpose::Stretch(side));
            }
            (StretchTouch::Plan, StretchMode::Plan) if is_set && has_plans => {
                let list = StretchPage::Plans(Scroll::default());
                self.open_utility(UtilityPage::Stretch(list));
            }
            (StretchTouch::Leg, StretchMode::Plan) if is_set && has_legs => {
                let list = StretchPage::Legs(Scroll::default());
                self.open_utility(UtilityPage::Stretch(list));
            }
            (StretchTouch::Before, StretchMode::Plan) if is_worked_out => {
                plan.part = before.ok_or(Refused::KeyInhibited)?;
            }
            (StretchTouch::Behind, StretchMode::Plan) if is_worked_out => {
                plan.part = behind.ok_or(Refused::KeyInhibited)?;
            }
            (StretchTouch::Line(line), _) => return self.touch_stretch_line(page, line),
            _ => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    fn touch_stretch_line(&mut self, page: UtilityPage, line: usize) -> Result<(), Refused> {
        match page {
            UtilityPage::Stretch(StretchPage::Plans(scroll)) => {
                let (stored, _) = self
                    .stretch_choice(scroll, line)
                    .ok_or(Refused::KeyInhibited)?;
                if let Some(plan) = self.stretch_plan_mut()
                    && plan.stored != stored
                {
                    plan.stored = stored;
                    plan.part = PlanPart::Whole;
                }
            }
            UtilityPage::Stretch(StretchPage::Legs(scroll)) => {
                let (part, _) = self
                    .stretch_line(scroll, line)
                    .ok_or(Refused::KeyInhibited)?;
                if let Some(plan) = self.stretch_plan_mut() {
                    plan.part = part;
                }
            }
            _ => return Err(Refused::KeyInhibited),
        }
        self.session.pages.back();
        Ok(())
    }

    /// A waypoint was found for one end, and the page for it is shown again.
    pub(crate) fn choose_stretch_end(
        &mut self,
        side: StretchSide,
        waypoint: Waypoint,
    ) -> Result<(), Refused> {
        let plan = self.stretch_plan_mut().ok_or(Refused::KeyInhibited)?;
        let [from, to] = &mut plan.ends;
        *match side {
            StretchSide::From => from,
            StretchSide::To => to,
        } = Some(waypoint);
        self.back_to_utilities()
    }

    /// The crew plans along a plan.
    pub(crate) fn plans_along(&self) -> bool {
        let plan = self.stretch_plan();
        plan.is_some_and(|plan| plan.mode == StretchMode::Plan)
    }

    /// The number of the plan in the catalogue along which it does.
    pub(crate) fn stretch_stored(&self) -> Option<u32> {
        self.stretch_plan()
            .filter(|_| self.plans_along())
            .and_then(|plan| plan.stored)
    }

    /// That plan, or the one that is flown. None while there is none, or nothing is known of it.
    pub(crate) fn chosen_plan(&self) -> Option<PlanChoice> {
        let Some(number) = self.stretch_stored() else {
            let flown = self.plan().filter(|plan| plan.count > 0)?;
            return Some(PlanChoice::Active(flown.ends));
        };
        let name = self.stored_route(number)?.name;
        (!name.is_empty()).then_some(PlanChoice::Stored(name))
    }

    /// The plan from whose legs it chooses.
    fn stretch_route(&self) -> Option<&Plan> {
        match self.stretch_stored() {
            Some(number) => Some(&self.stored_route(number)?.plan),
            None => self.plan(),
        }
    }

    /// Whether there is a plan to choose, and whether the chosen one has legs.
    pub(crate) fn stretch_has(&self) -> [bool; 2] {
        let legs = self.stretch_route().map_or(0, |plan| plan.count);
        [self.stretch_plans() > 0, legs > 1]
    }

    /// The lines of the list of the plans that the one has which is flown. It stands before
    /// those of the catalogue (fig. 14-23 and 14-34).
    fn flown_lines(&self) -> usize {
        usize::from(self.plan_count() > 0)
    }

    /// How many lines that list has.
    pub(crate) fn stretch_plans(&self) -> usize {
        self.flown_lines().saturating_add(self.catalog_used())
    }

    /// The first plan of the catalogue that is in view of it, by its place there.
    pub(crate) fn first_stored(&self, scroll: Scroll) -> usize {
        let first = scroll.first(self.stretch_plans(), LINES_IN_VIEW);
        first.saturating_sub(self.flown_lines())
    }

    /// What stands in a line of it: a plan, with its number if it is one of the catalogue.
    pub(crate) fn stretch_choice(
        &self,
        scroll: Scroll,
        line: usize,
    ) -> Option<(Option<u32>, PlanChoice)> {
        let first = scroll.first(self.stretch_plans(), LINES_IN_VIEW);
        let nth = first.checked_add(line).filter(|_| line < LINES_IN_VIEW)?;
        let Some(nth) = nth.checked_sub(self.flown_lines()) else {
            return Some((None, PlanChoice::Active(self.plan()?.ends)));
        };
        let plan = self.catalog_row(nth)?.plan;
        Some((Some(plan.number), PlanChoice::Stored(plan.name)))
    }

    /// How many lines the list of the legs has. All of the plan stands in the place of the point
    /// where it begins (fig. 14-35).
    pub(crate) fn stretch_lines(&self) -> usize {
        self.stretch_route().map_or(0, |plan| plan.lines)
    }

    /// What stands in a line of it: the part of the plan, and the points between which that lies.
    pub(crate) fn stretch_line(
        &self,
        scroll: Scroll,
        line: usize,
    ) -> Option<(PlanPart, [PointName; 2])> {
        let plan = self.stretch_route()?;
        let first = scroll.first(self.stretch_lines(), LINES_IN_VIEW);
        let nth = first.checked_add(line).filter(|_| line < LINES_IN_VIEW)?;
        if nth == 0 {
            return Some((PlanPart::Whole, plan.ends));
        }
        let row = plan.row(nth).filter(|row| !row.is_head())?;
        Some((
            PlanPart::Leg(row.point()),
            [plan.before(row.place)?, row.ident],
        ))
    }
}
