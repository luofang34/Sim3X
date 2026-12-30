//! The page for a direct course (sec. 5).

use sim3x_lines::{Direction, Refused};

use crate::choices::choices;
use crate::home::HomeKey;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::{Page, Pages};
use crate::scroll::Scroll;

use super::{
    HoldAt, HoldPage, PLAN_IN_VIEW, PlanNumber, PlanPage, PlanRequest, PreviewPage, PreviewWay,
    Purpose, Waypoint,
};

choices!(
    /// A tab at the left edge of the page.
    DirectTab {
        /// The waypoint, and what is done with it.
        Waypoint => "Waypoint",
        /// The waypoints of the plan.
        Plan => "FPL",
        /// The nearest airports.
        Nearest => "NRST APT",
    }
);

/// The page for a direct course, with what was chosen on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DirectPage {
    pub(crate) tab: DirectTab,
    /// Where the list behind the tab stands.
    pub(crate) scroll: Scroll,
    pub(crate) chosen: Option<Waypoint>,
    /// The course that was entered, counted as the crew wants it.
    pub(crate) course: Option<Direction>,
    /// The hold at the waypoint that was loaded.
    pub(crate) hold: Option<HoldPage>,
}

/// A touch of the page for a direct course.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectTouch {
    /// A tab.
    Tab(DirectTab),
    /// The key with the waypoint.
    Waypoint,
    /// 'Course To'.
    Course,
    /// 'Hold'.
    Hold,
    /// A waypoint in a list, by its place in view.
    Line(usize),
    /// 'Activate'.
    Activate,
    /// 'Remove'.
    Remove,
}

impl Navigator {
    /// The key for a direct course opens its page with the waypoint that is looked at (sec. 12.1) or
    /// the place at the pointer on the map (sec. 5.5), or else with the one to which the aircraft flies direct already (fig. 5-8). From a page that
    /// stands on this one it leads back to it; that is assumed.
    pub(crate) fn open_direct(&mut self) {
        while self.stands_on_direct() && self.session.pages.back() {}
        let looked_at = self.asks_about().or_else(|| self.pointed_waypoint());
        let page = DirectPage {
            tab: DirectTab::Waypoint,
            scroll: Scroll::default(),
            chosen: looked_at.or_else(|| self.flown_direct()),
            course: None,
            hold: None,
        };
        self.open(PlanPage::Direct(page));
    }

    /// Whether the page for a direct course is shown, or one that it has opened.
    const fn stands_on_direct(&self) -> bool {
        matches!(
            self.session.pages.shown,
            Page::Plan(
                PlanPage::Direct(_)
                    | PlanPage::Hold(HoldAt::Direct(_), _)
                    | PlanPage::Preview(PreviewPage {
                        way: PreviewWay::Hold(HoldAt::Direct(_), _),
                        ..
                    })
                    | PlanPage::Number(
                        PlanNumber::Course | PlanNumber::Hold(HoldAt::Direct(_), _),
                        _
                    )
            )
        ) || matches!(self.looks_for(), Some(Purpose::Direct))
    }

    /// The waypoint to which the aircraft flies direct.
    fn flown_direct(&self) -> Option<Waypoint> {
        let plan = self.plan()?;
        let active = plan.active.filter(|active| active.is_direct);
        let of_plan = || active?.waypoint;
        plan.direct.or_else(of_plan)
    }

    /// Whether the aircraft flies direct to a waypoint.
    pub(crate) fn flies_direct(&self) -> bool {
        let of_plan = |plan: &super::Plan| plan.active.is_some_and(|active| active.is_direct);
        let direct = |plan: &super::Plan| plan.direct.is_some() || of_plan(plan);
        self.plan().is_some_and(direct)
    }

    /// The page for a direct course while its waypoint is shown.
    pub(crate) const fn direct_waypoint(&self) -> Option<DirectPage> {
        match self.session.pages.shown {
            Page::Plan(PlanPage::Direct(page)) if matches!(page.tab, DirectTab::Waypoint) => {
                Some(page)
            }
            _ => None,
        }
    }

    /// How many lines the list behind `tab` has.
    pub(crate) fn direct_rows(&self, tab: DirectTab) -> usize {
        match tab {
            DirectTab::Waypoint => 0,
            DirectTab::Plan => self.plan_lines(),
            DirectTab::Nearest => self.places().map_or(0, super::Places::count),
        }
    }

    pub(super) fn touch_direct(
        &mut self,
        page: DirectPage,
        touch: DirectTouch,
    ) -> Result<(), Refused> {
        match (page.tab, touch) {
            (_, DirectTouch::Tab(tab)) => self.turn_to(tab),
            (DirectTab::Waypoint, DirectTouch::Waypoint) => self.open_ident(Purpose::Direct),
            (DirectTab::Waypoint, DirectTouch::Course) => self.open_course(page),
            (DirectTab::Waypoint, DirectTouch::Hold) => self.open_direct_hold(page),
            (DirectTab::Waypoint, DirectTouch::Activate) => self.activate_direct(page),
            (DirectTab::Plan | DirectTab::Nearest, DirectTouch::Line(line)) => {
                let waypoint = self.direct_line(page, line);
                self.choose_direct(waypoint.ok_or(Refused::KeyInhibited)?)
            }
            (DirectTab::Waypoint, DirectTouch::Remove) if self.flies_direct() => {
                self.ask_for(PlanRequest::LeaveDirect)?;
                self.show_course();
                Ok(())
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    fn turn_to(&mut self, tab: DirectTab) -> Result<(), Refused> {
        let top = self.plan_top();
        let Page::Plan(PlanPage::Direct(page)) = &mut self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        page.tab = tab;
        page.scroll = match tab {
            DirectTab::Plan => top,
            DirectTab::Waypoint | DirectTab::Nearest => Scroll::default(),
        };
        Ok(())
    }

    /// The waypoint in a line of the list that is in view.
    fn direct_line(&self, page: DirectPage, line: usize) -> Option<Waypoint> {
        if page.tab == DirectTab::Nearest {
            let place = self.place_in_view(page.scroll, line);
            return place.map(|place| place.waypoint);
        }
        let first = page.scroll.first(self.plan_lines(), PLAN_IN_VIEW);
        let row = self.plan()?.row(first.checked_add(line)?)?;
        row.waypoint
            .filter(|_| line < PLAN_IN_VIEW && !row.is_head())
    }

    /// `waypoint` stands on the page then, whichever way it was found (sec. 5.2 and 5.3).
    pub(super) fn choose_direct(&mut self, waypoint: Waypoint) -> Result<(), Refused> {
        loop {
            if let Page::Plan(PlanPage::Direct(page)) = &mut self.session.pages.shown {
                *page = DirectPage {
                    tab: DirectTab::Waypoint,
                    scroll: Scroll::default(),
                    chosen: Some(waypoint),
                    course: None,
                    hold: None,
                };
                return Ok(());
            }
            if !self.session.pages.back() {
                return Err(Refused::KeyInhibited);
            }
        }
    }

    /// The course to the waypoint that would be flown: the one that was entered, or the bearing.
    pub(crate) fn direct_course(&self, page: DirectPage) -> Option<Direction> {
        let bearing = || {
            let [place, ..] = self.places()?.found;
            self.angle(place?.bearing?).map(|angle| angle.direction)
        };
        page.course.or_else(bearing)
    }

    fn open_course(&mut self, page: DirectPage) -> Result<(), Refused> {
        if page.chosen.is_none() || self.north_deg().is_none() {
            return Err(Refused::KeyInhibited);
        }
        let shown = self.direct_course(page).map(Direction::get);
        self.open_number(PlanNumber::Course, shown);
        Ok(())
    }

    /// The course on a keypad.
    pub(crate) fn entered_course(&self, entry: &NumberEntry) -> Result<Direction, Refused> {
        let value = entry.value().ok_or(Refused::KeyInhibited)?;
        if value > 360.0 {
            return Err(Refused::ValueOutOfRange);
        }
        Direction::new(value % 360.0)
    }

    /// 'Enter' on the keypad for the course.
    pub(super) fn enter_course(&mut self, entry: &NumberEntry) -> Result<(), Refused> {
        let entered = self.entered_course(entry)?;
        self.session.pages.back();
        if let Page::Plan(PlanPage::Direct(page)) = &mut self.session.pages.shown {
            page.course = Some(entered);
        }
        Ok(())
    }

    /// 'Activate', and the press of the small knob in its place (sec. 5.1).
    pub(crate) fn activate_direct(&mut self, page: DirectPage) -> Result<(), Refused> {
        let waypoint = page.chosen.ok_or(Refused::KeyInhibited)?;
        let course = match page.course {
            Some(shown) => Some(self.true_one(shown).ok_or(Refused::KeyInhibited)?),
            None => None,
        };
        let hold = match page.hold {
            Some(page) => Some(self.hold_of(&page).ok_or(Refused::KeyInhibited)?),
            None => None,
        };
        self.ask_for(PlanRequest::DirectTo(waypoint, course, hold))?;
        self.show_course();
        Ok(())
    }

    /// The new course is shown on the map (sec. 5.1). Until the unit has one, the page of the
    /// plan stands for it, which has the direct course too.
    fn show_course(&mut self) {
        self.session.pages = Pages::first(Page::Home(Scroll::default()));
        self.open_from_home(HomeKey::FlightPlan);
    }
}
