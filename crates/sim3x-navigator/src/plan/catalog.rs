//! The catalogue: the plans that the unit keeps in its own memory (sec. 4.3.1 and 4.3.7).
//!
//! They are with whoever flies by the plan, as the active one is. The unit is told those that it
//! looks at ([`Navigator::catalog_from`]) and asks for what is to be done with them.

use sim3x_lines::Refused;

use crate::home::{StretchPage, UtilityPage};
use crate::navigator::Navigator;
use crate::pages::Page;
use crate::scroll::Scroll;
use crate::text::Text;

use super::{PLAN_IN_VIEW, PlanPage, PlanRequest, PreviewWay, StoredRoute, Waypoint};

/// Plans that the catalogue has room for (sec. 4.3.7).
pub const CATALOG_PLANS: usize = 99;

/// Plans of the catalogue that the unit is told at once.
pub const CATALOG_ROWS: usize = 9;

/// What the catalogue is called on the unit: where a plan begins and where it ends, and a numeral
/// behind that for all but the first between the same ends (fig. 4-45).
pub type PlanName = Text<32>;

/// The catalogue, as far as the unit shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Catalog {
    /// How many plans it has.
    pub used: usize,
    /// The place in the list of the first of the rows.
    pub from: usize,
    /// The rows, in the order of their names.
    pub rows: [Option<CatalogRow>; CATALOG_ROWS],
    /// The place in the list of the plan that came in last, while it is there.
    pub newest: Option<usize>,
    /// The active plan can be stored: there is one, there is room, and it is not there yet.
    pub can_store: bool,
    /// The number that the next new plan has.
    pub next: u32,
    /// The one of which the crew looks at the [list](Navigator::lists). One without a waypoint is
    /// not among the rows.
    pub listed: Option<StoredRoute>,
}

/// A plan of the catalogue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogRow {
    /// Which it is.
    pub plan: StoredPlan,
    /// Where it begins and where it ends. A plan of one point only ends.
    pub ends: [Option<Waypoint>; 2],
    /// It can be flown the other way.
    pub can_invert: bool,
}

/// Which plan of the catalogue one is, and what it is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoredPlan {
    /// Its number. No other plan has it, whatever becomes of this one.
    pub number: u32,
    /// Its name.
    pub name: PlanName,
}

/// What the unit asks to be done with the catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogRequest {
    /// Stores the active plan (sec. 4.3.1).
    Store,
    /// Flies a copy of the plan with this number (sec. 4.3.7.1).
    Activate(u32),
    /// Flies it the other way (sec. 4.3.7.2).
    Invert(u32),
    /// Copies it (sec. 4.3.7.5).
    Copy(u32),
    /// Takes it out (sec. 4.3.7.6).
    Delete(u32),
    /// Takes all out (sec. 4.3.8.2).
    DeleteAll,
}

/// A page of the catalogue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum CatalogPage {
    /// The list, and where it was moved. Until then the plan that came in last is in view.
    List(Option<Scroll>),
    /// What can be done with one of its plans.
    Options(CatalogRow),
    /// What can be done with all.
    Menu,
    /// The question before something is done.
    Asks(CatalogQuestion),
}

/// A question before something is done with the catalogue, which 'OK' answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogQuestion {
    /// Whether to fly a plan instead of the active one.
    Activate(StoredPlan),
    /// Whether to fly it the other way.
    Invert(StoredPlan),
    /// Whether to copy it.
    Copy(StoredPlan),
    /// Whether to take it out.
    Delete(StoredPlan),
    /// Whether to take all out.
    DeleteAll,
}

/// A touch of a page of the catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogTouch {
    /// The plan in a row, by its place in view.
    Plan(usize),
    /// 'Create New Catalog Route'.
    Create,
    /// A key of the options of a plan.
    Route(RouteKey),
    /// A key of the menu.
    Key(CatalogKey),
    /// 'OK'.
    Accept,
}

/// A key of the options of a plan (fig. 4-57).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RouteKey {
    /// Flies it.
    Activate,
    /// Flies it the other way.
    Invert,
    /// Shows it on a map.
    Preview,
    /// Changes it.
    Edit,
    /// Copies it.
    Copy,
    /// Takes it out.
    Delete,
}

/// A key of the menu of the catalogue (fig. 4-68).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CatalogKey {
    /// Takes plans from a card.
    Import,
    /// Takes all out.
    DeleteAll,
    /// Takes those out that came from elsewhere and that nobody has looked at.
    DeletePending,
}

impl RouteKey {
    /// Every key, as they stand on the page.
    pub const ALL: [Self; 6] = [
        Self::Activate,
        Self::Invert,
        Self::Preview,
        Self::Edit,
        Self::Copy,
        Self::Delete,
    ];

    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Activate => "Activate",
            Self::Invert => "Invert & Activate",
            Self::Preview => "Preview",
            Self::Edit => "Edit",
            Self::Copy => "Copy",
            Self::Delete => "Delete",
        }
    }
}

impl CatalogKey {
    /// Every key, as they stand on the page.
    pub const ALL: [Self; 3] = [Self::Import, Self::DeleteAll, Self::DeletePending];

    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Import => "Import",
            Self::DeleteAll => "Delete All",
            Self::DeletePending => "Delete Pending",
        }
    }
}

impl Navigator {
    /// Whether the unit wants to be told of the catalogue now. It does so on the page of the plan,
    /// so that the keys of the menu are right as soon as that is opened, on all that stands on the
    /// list of the catalogue, and while the crew plans along a plan, which can be one of these
    /// (fig. 14-22).
    pub fn looks_at_catalog(&self) -> bool {
        let is_plan = matches!(
            self.session.pages.shown,
            Page::Plan(PlanPage::List(_) | PlanPage::Menu)
        );
        let is_catalog = |page| matches!(page, Page::Plan(PlanPage::Catalog(_)));
        self.is_started()
            && (is_plan || self.plans_along() || self.session.pages.down().any(is_catalog))
    }

    /// The first row of the catalogue that the unit wants to be told. A list that is moved finds
    /// rows on either side of those in view.
    pub fn catalog_from(&self) -> usize {
        const BEFORE: usize = (CATALOG_ROWS - PLAN_IN_VIEW) / 2;
        let list = |page| match page {
            Page::Plan(PlanPage::Catalog(CatalogPage::List(moved))) => {
                Some(self.catalog_first(moved))
            }
            Page::Utilities(UtilityPage::Stretch(StretchPage::Plans(scroll))) => {
                Some(self.first_stored(scroll))
            }
            _ => None,
        };
        let first = self.session.pages.down().find_map(list);
        first.unwrap_or_default().saturating_sub(BEFORE)
    }

    pub(crate) const fn catalog(&self) -> Option<&Catalog> {
        self.inputs.catalog.as_ref()
    }

    /// The rows of the list, and the key for a new plan.
    pub(crate) fn catalog_rows(&self) -> usize {
        self.catalog()
            .map_or(1, |catalog| catalog.used.saturating_add(1))
    }

    /// Where the list stands until the crew moves it: with the plan that came in last in view, and
    /// the one before it, of which it may be a copy (fig. 4-63).
    pub(crate) fn catalog_top(&self) -> Scroll {
        let newest = self.catalog().and_then(|catalog| catalog.newest);
        Scroll::at(newest.map_or(0, |newest| newest.saturating_sub(1)))
    }

    /// The first row in view of the list that the crew has `moved`.
    pub(crate) fn catalog_first(&self, moved: Option<Scroll>) -> usize {
        let scroll = moved.unwrap_or(self.catalog_top());
        scroll.first(self.catalog_rows(), PLAN_IN_VIEW)
    }

    /// The plan at `line` of the list, if the unit was told it.
    pub(crate) fn catalog_row(&self, line: usize) -> Option<CatalogRow> {
        let catalog = self.catalog()?;
        let nth = line.checked_sub(catalog.from)?;
        catalog.rows.get(nth).copied().flatten()
    }

    pub(crate) fn catalog_used(&self) -> usize {
        self.catalog().map_or(0, |catalog| catalog.used)
    }

    /// Whether there is room for one more plan.
    pub(crate) fn catalog_has_room(&self) -> bool {
        self.catalog_used() < CATALOG_PLANS
    }

    /// Whether `key` does something with the plan in `row`.
    pub(crate) fn route_key_works(&self, key: RouteKey, row: &CatalogRow) -> bool {
        match key {
            RouteKey::Invert => row.can_invert,
            RouteKey::Copy => self.catalog_has_room(),
            RouteKey::Activate | RouteKey::Preview | RouteKey::Edit | RouteKey::Delete => true,
        }
    }

    /// Whether `key` of the menu of the catalogue does something. No plan comes from elsewhere, so
    /// none waits to be looked at.
    pub(crate) fn catalog_key_works(&self, key: CatalogKey) -> bool {
        match key {
            CatalogKey::Import => true,
            CatalogKey::DeleteAll => self.catalog_used() > 0,
            CatalogKey::DeletePending => false,
        }
    }

    /// Opens the catalogue on the plan, which is where the way back leads (sec. 4.3.7.5).
    pub(super) fn open_catalog(&mut self) {
        self.show_catalog(Some(Scroll::default()));
    }

    /// 'Store' leads to the catalogue, where the plan is then (sec. 4.1).
    pub(super) fn store_plan(&mut self) -> Result<(), Refused> {
        self.ask_catalog(CatalogRequest::Store)?;
        self.show_catalog(None);
        Ok(())
    }

    fn show_catalog(&mut self, moved: Option<Scroll>) {
        self.back_to_plan();
        self.open_catalog_page(CatalogPage::List(moved));
    }

    fn open_catalog_page(&mut self, page: CatalogPage) {
        self.open(PlanPage::Catalog(page));
    }

    fn ask_catalog(&mut self, request: CatalogRequest) -> Result<(), Refused> {
        self.ask_for(PlanRequest::Catalog(request))
    }

    pub(super) fn touch_catalog(
        &mut self,
        shown: CatalogPage,
        touch: CatalogTouch,
    ) -> Result<(), Refused> {
        match (shown, touch) {
            (CatalogPage::List(moved), CatalogTouch::Plan(line)) => {
                let row = self.catalog_row(self.catalog_first(moved).saturating_add(line));
                let row = row.filter(|_| line < PLAN_IN_VIEW);
                self.open_catalog_page(CatalogPage::Options(row.ok_or(Refused::KeyInhibited)?));
                Ok(())
            }
            (CatalogPage::List(_), CatalogTouch::Create) => {
                let next = self.catalog().map(|catalog| catalog.next);
                let next = next.filter(|_| self.catalog_has_room());
                self.open(PlanPage::Stored(next.ok_or(Refused::KeyInhibited)?, None));
                Ok(())
            }
            (CatalogPage::Options(row), CatalogTouch::Route(key)) => self.work_route(&row, key),
            (CatalogPage::Menu, CatalogTouch::Key(key)) => self.work_catalog(key),
            (CatalogPage::Asks(question), CatalogTouch::Accept) => self.accept_for(question),
            _ => Err(Refused::KeyInhibited),
        }
    }

    pub(super) fn open_catalog_menu(&mut self) {
        self.open_catalog_page(CatalogPage::Menu);
    }

    fn work_route(&mut self, row: &CatalogRow, key: RouteKey) -> Result<(), Refused> {
        if !self.route_key_works(key, row) {
            return Err(Refused::KeyInhibited);
        }
        let question = match key {
            RouteKey::Activate => CatalogQuestion::Activate(row.plan),
            RouteKey::Invert => CatalogQuestion::Invert(row.plan),
            RouteKey::Copy => CatalogQuestion::Copy(row.plan),
            RouteKey::Delete => CatalogQuestion::Delete(row.plan),
            // The way back leads to the list (sec. 4.3.9.2).
            RouteKey::Preview => {
                self.back_to_catalog();
                self.open_preview(PreviewWay::Stored(row.plan.number));
                return Ok(());
            }
            // So it does from there (sec. 4.3.7.4).
            RouteKey::Edit => {
                self.back_to_catalog();
                self.open(PlanPage::Stored(row.plan.number, None));
                return Ok(());
            }
        };
        self.open_catalog_page(CatalogPage::Asks(question));
        Ok(())
    }

    fn work_catalog(&mut self, key: CatalogKey) -> Result<(), Refused> {
        if !self.catalog_key_works(key) {
            return Err(Refused::KeyInhibited);
        }
        if key == CatalogKey::Import {
            return self.not_available();
        }
        self.open_catalog_page(CatalogPage::Asks(CatalogQuestion::DeleteAll));
        Ok(())
    }

    /// Asks for what 'OK' answers. A plan that is flown is shown then (sec. 4.3.7.1), and so is
    /// a copy (sec. 4.3.7.5).
    fn accept_for(&mut self, question: CatalogQuestion) -> Result<(), Refused> {
        self.ask_catalog(match question {
            CatalogQuestion::Activate(plan) => CatalogRequest::Activate(plan.number),
            CatalogQuestion::Invert(plan) => CatalogRequest::Invert(plan.number),
            CatalogQuestion::Copy(plan) => CatalogRequest::Copy(plan.number),
            CatalogQuestion::Delete(plan) => CatalogRequest::Delete(plan.number),
            CatalogQuestion::DeleteAll => CatalogRequest::DeleteAll,
        })?;
        match question {
            CatalogQuestion::Activate(_) | CatalogQuestion::Invert(_) => {
                self.back_to_plan();
                self.session.pages.shown = Page::Plan(PlanPage::List(None));
            }
            CatalogQuestion::Copy(_) => self.show_catalog(None),
            CatalogQuestion::Delete(_) | CatalogQuestion::DeleteAll => self.back_to_catalog(),
        }
        Ok(())
    }

    /// Goes back to the list, from whatever stands on it.
    pub(super) fn back_to_catalog(&mut self) {
        while let Page::Plan(PlanPage::Catalog(page)) = self.session.pages.shown {
            if matches!(page, CatalogPage::List(_)) || !self.session.pages.back() {
                return;
            }
        }
    }
}
