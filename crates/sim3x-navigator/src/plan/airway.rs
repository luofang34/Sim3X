//! Airways in the plan (sec. 4.2.2).

use sim3x_lines::Refused;

use crate::choices::choices;
use crate::home::{DescentPage, StretchPage, UtilityPage};
use crate::navigator::Navigator;
use crate::pages::Page;
use crate::scroll::Scroll;
use crate::text::Text;
use crate::view::LINES_IN_VIEW;

use super::{
    Place, PlanPage, PlanPoint, PlanQuestion, PlanRequest, PlanRow, PointName, PreviewPage,
    PreviewWay, Waypoint, WaypointKey,
};

/// The name of an airway.
pub type AirwayName = Text<8>;

/// Rows of a list for an airway that the unit is told at once.
pub const AIRWAY_ROWS: usize = 16;

/// What the unit wants a list of from its databases.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AirwayList {
    /// The airways that lead over a waypoint (fig. 4-23).
    Over(Waypoint),
    /// The points at which an airway can be left that is joined at the waypoint (fig. 4-24).
    Exits(AirwayName, Waypoint),
}

/// The part of such a list that the unit is told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Airways {
    /// What is listed.
    pub list: AirwayList,
    /// How many rows the whole list has.
    pub count: usize,
    /// The place in the list of the first of the rows.
    pub from: usize,
    /// The rows.
    pub rows: [Option<AirwayRow>; AIRWAY_ROWS],
}

/// A row of such a list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AirwayRow {
    /// An airway.
    Airway(AirwayName),
    /// A point of one.
    Exit(Place),
}

/// How the airways, and with them the procedures, stand among the rows of the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AirwayRows {
    /// Their points stand there as all others, and so do those of the procedures.
    Unmarked,
    /// Each has a row of its own before its points (fig. 4-27).
    Whole,
    /// Each has only that row.
    Collapsed,
}

/// Where an airway goes in the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AirwayAt {
    /// Behind the point where it is joined.
    Behind(PlanPoint),
    /// In the place of the one with that row.
    Instead(PlanPoint),
}

/// The page on which an airway is put together (fig. 4-25).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AirwayPage {
    pub(crate) at: AirwayAt,
    pub(crate) entry: Waypoint,
    pub(crate) airway: Option<AirwayName>,
    pub(crate) exit: Option<PointName>,
}

/// What is chosen from a list for that page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AirwayChoice {
    /// The airway.
    Airway,
    /// The point where it is left.
    Exit,
}

choices!(
    /// A key of the options of an airway (fig. 4-28).
    AirwayKey {
        /// Shows only the rows of all airways and not their points, or these again.
        Collapse => "Collapse All Airways",
        /// Chooses another in its place.
        Select => "Select Airway",
        /// Takes it out.
        Remove => "Remove Airway",
    }
);

/// A touch of a page for an airway.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AirwayTouch {
    /// A key of its options.
    Option(AirwayKey),
    /// 'Airway' or 'Exit Waypoint', which open their lists.
    Choose(AirwayChoice),
    /// A row of such a list, by its place in view.
    Row(usize),
    /// 'Preview'.
    Preview,
    /// 'Load'.
    Load,
}

impl AirwayPage {
    fn list(&self, choice: AirwayChoice) -> Option<AirwayList> {
        match choice {
            AirwayChoice::Airway => Some(AirwayList::Over(self.entry)),
            AirwayChoice::Exit => Some(AirwayList::Exits(self.airway?, self.entry)),
        }
    }

    /// What is asked for, once all of it is chosen.
    pub(crate) fn request(&self) -> Option<PlanRequest> {
        Some(PlanRequest::LoadAirway(self.at, self.airway?, self.exit?))
    }
}

impl Navigator {
    /// How the unit wants the airways to stand among the rows of the plan. The page for a direct
    /// course has the points only (sec. 5.2).
    pub const fn airway_rows(&self) -> AirwayRows {
        match self.session.pages.shown {
            Page::Plan(PlanPage::Direct(_))
            | Page::Utilities(
                UtilityPage::Descent(DescentPage::Targets(_))
                | UtilityPage::Stretch(StretchPage::Legs(_)),
            ) => AirwayRows::Unmarked,
            _ if self.session.collapses_airways => AirwayRows::Collapsed,
            _ => AirwayRows::Whole,
        }
    }

    /// The list that the page which is shown needs, and the first row of it that the unit wants
    /// to be told.
    pub fn airway_list(&self) -> Option<(AirwayList, usize)> {
        const BEFORE: usize = (AIRWAY_ROWS - LINES_IN_VIEW) / 2;
        let Page::Plan(page) = self.session.pages.shown else {
            return None;
        };
        match page {
            PlanPage::Options(point, kind, Some(waypoint)) => {
                let is_offered = WaypointKey::LoadAirway.at(point, kind) == Some(true);
                is_offered.then_some((AirwayList::Over(waypoint), 0))
            }
            PlanPage::AirwayOptions(_, Some(page)) | PlanPage::Airway(page) => {
                Some((AirwayList::Over(page.entry), 0))
            }
            PlanPage::AirwayList(page, choice, scroll) => {
                let list = page.list(choice)?;
                let answer = self.inputs.airways.filter(|answer| answer.list == list);
                let count = answer.map_or(0, |answer| answer.count);
                let first = scroll.first(count, LINES_IN_VIEW);
                Some((list, first.saturating_sub(BEFORE)))
            }
            _ => None,
        }
    }

    /// The answer to that.
    pub(crate) fn airways(&self) -> Option<&Airways> {
        let (list, _) = self.airway_list()?;
        let answer = self.inputs.airways.as_ref();
        answer.filter(|answer| answer.list == list)
    }

    /// How many rows it has.
    pub(crate) fn airway_count(&self) -> usize {
        self.airways().map_or(0, |airways| airways.count)
    }

    /// The rows of it from the first in view on, which stand there by their places in view.
    pub(crate) fn airway_row(&self, scroll: Scroll, line: usize) -> Option<AirwayRow> {
        let airways = self.airways()?;
        let first = scroll.first(airways.count, LINES_IN_VIEW);
        let nth = first.checked_add(line)?.checked_sub(airways.from)?;
        let row = airways.rows.get(nth).copied().flatten();
        row.filter(|_| line < LINES_IN_VIEW)
    }

    /// Whether `key` of the options of an airway does something. Where nobody knows the waypoint
    /// at which it is joined, another cannot be joined there.
    pub(crate) fn airway_key_works(&self, key: AirwayKey) -> bool {
        match key {
            AirwayKey::Collapse | AirwayKey::Remove => true,
            AirwayKey::Select => self.airway_count() > 0,
        }
    }

    /// Opens the page for an airway from `point` on, with the list of those that lead there on it
    /// (fig. 4-23).
    pub(super) fn open_airway(&mut self, point: PlanPoint, entry: Waypoint) {
        self.choose_airway(AirwayPage {
            at: AirwayAt::Behind(point),
            entry,
            airway: None,
            exit: None,
        });
    }

    fn choose_airway(&mut self, page: AirwayPage) {
        self.open(PlanPage::Airway(page));
        self.open_airway_list(page, AirwayChoice::Airway);
    }

    fn open_airway_list(&mut self, page: AirwayPage, choice: AirwayChoice) {
        self.open(PlanPage::AirwayList(page, choice, Scroll::default()));
    }

    /// Opens the options of the airway in `row` of the plan.
    pub(super) fn open_airway_options(&mut self, row: &PlanRow) {
        let point = row.point();
        let page = row.waypoint.map(|entry| AirwayPage {
            at: AirwayAt::Instead(point),
            entry,
            airway: Text::new(row.name.as_str()).ok(),
            exit: Some(row.ident),
        });
        self.open(PlanPage::AirwayOptions(point, page));
    }

    pub(super) fn touch_airway(
        &mut self,
        shown: PlanPage,
        touch: AirwayTouch,
    ) -> Result<(), Refused> {
        match (shown, touch) {
            (PlanPage::AirwayOptions(point, page), AirwayTouch::Option(key)) => {
                self.work_airway((point, page), key)
            }
            (PlanPage::Airway(page), AirwayTouch::Choose(choice)) => {
                page.list(choice).ok_or(Refused::KeyInhibited)?;
                self.open_airway_list(page, choice);
                Ok(())
            }
            (PlanPage::Airway(page), AirwayTouch::Preview) => {
                page.request().ok_or(Refused::KeyInhibited)?;
                self.open_preview(PreviewWay::Airway(page));
                Ok(())
            }
            (
                PlanPage::Airway(page)
                | PlanPage::Preview(PreviewPage {
                    way: PreviewWay::Airway(page),
                    ..
                }),
                AirwayTouch::Load,
            ) => self.request(page.request().ok_or(Refused::KeyInhibited)?),
            (PlanPage::AirwayList(page, _, scroll), AirwayTouch::Row(line)) => {
                let row = self.airway_row(scroll, line);
                self.take_airway_row(page, row.ok_or(Refused::KeyInhibited)?);
                Ok(())
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    fn work_airway(
        &mut self,
        (point, page): (PlanPoint, Option<AirwayPage>),
        key: AirwayKey,
    ) -> Result<(), Refused> {
        if !self.airway_key_works(key) {
            return Err(Refused::KeyInhibited);
        }
        match key {
            AirwayKey::Collapse => {
                self.session.collapses_airways = !self.session.collapses_airways;
            }
            AirwayKey::Select => self.choose_airway(page.ok_or(Refused::KeyInhibited)?),
            AirwayKey::Remove => self.open(PlanPage::Asks(PlanQuestion::RemoveAirway(point))),
        }
        Ok(())
    }

    /// Puts what was chosen from a list on the page under it. The list of the exits follows that
    /// of the airways (fig. 4-24).
    fn take_airway_row(&mut self, page: AirwayPage, row: AirwayRow) {
        let chosen = match row {
            AirwayRow::Airway(name) if page.airway == Some(name) => page,
            AirwayRow::Airway(name) => AirwayPage {
                airway: Some(name),
                exit: None,
                ..page
            },
            AirwayRow::Exit(place) => AirwayPage {
                exit: Some(place.waypoint.ident),
                ..page
            },
        };
        self.session.pages.back();
        self.session.pages.shown = Page::Plan(PlanPage::Airway(chosen));
        if chosen.exit.is_none() {
            self.open_airway_list(chosen, AirwayChoice::Exit);
        }
    }
}
