//! What stands on the pages of the catalogue (190-01004-03 Rev. P, sec. 4.3.7).

use crate::navigator::Navigator;
use crate::plan::{
    CATALOG_PLANS, CatalogKey, CatalogPage, CatalogQuestion, CatalogRow, PLAN_IN_VIEW, RouteKey,
    StoredPlan,
};
use crate::scroll::Scroll;

/// A page of the catalogue.
#[expect(
    clippy::large_enum_variant,
    reason = "the unit is one value that is copied whole, without a heap"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CatalogView {
    /// The list of its plans.
    List(CatalogListView),
    /// What can be done with one of them.
    Options(RouteOptionsView),
    /// What can be done with all: the keys, and whether they do anything now.
    Menu([(CatalogKey, bool); CatalogKey::ALL.len()]),
    /// The question before something is done.
    Asks(CatalogQuestion),
}

impl CatalogView {
    /// The title of the list.
    pub const TITLE: &str = "Flight Plan Catalog";
    /// The title of the menu.
    pub const MENU: &str = "Flight Plan Catalog Menu";
}

/// The list of the plans (fig. 4-56).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogListView {
    /// How many there are.
    pub used: usize,
    /// How many more there is room for.
    pub empty: usize,
    /// Those in view.
    pub lines: [Option<CatalogLine>; PLAN_IN_VIEW],
}

impl CatalogListView {
    /// The names of its two columns.
    pub const COLUMNS: [&str; 2] = ["Departure", "Destination"];
}

/// A line of the list, which is a key.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CatalogLine {
    /// A plan.
    Plan(CatalogRow),
    /// The key for a new one, and whether there is room for it.
    Create(bool),
}

impl CatalogLine {
    /// The words of that key.
    pub const CREATE: &str = "Create New Catalog Route";
}

/// The options of a plan (fig. 4-57).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteOptionsView {
    /// The plan.
    pub plan: StoredPlan,
    /// Its keys, and whether they do anything now.
    pub keys: [(RouteKey, bool); RouteKey::ALL.len()],
}

impl RouteOptionsView {
    /// What stands behind the name in the title.
    pub const TITLE: &str = "Route Options";
}

impl CatalogQuestion {
    /// Its words. Those before all plans are taken out are ours.
    pub const fn words(&self) -> &'static str {
        match self {
            Self::Activate(_) | Self::Invert(_) => "Replace current active route?",
            Self::Copy(_) => "Copy Flight Plan",
            Self::Delete(_) => "Delete Flight Plan",
            Self::DeleteAll => "Delete all flight plans?",
        }
    }

    /// The plan that stands behind them.
    pub const fn plan(&self) -> Option<StoredPlan> {
        match self {
            Self::Copy(plan) | Self::Delete(plan) => Some(*plan),
            Self::Activate(_) | Self::Invert(_) | Self::DeleteAll => None,
        }
    }
}

impl Navigator {
    pub(super) fn catalog_view(&self, page: CatalogPage) -> CatalogView {
        match page {
            CatalogPage::List(moved) => CatalogView::List(self.catalog_list(moved)),
            CatalogPage::Options(row) => CatalogView::Options(RouteOptionsView {
                plan: row.plan,
                keys: RouteKey::ALL.map(|key| (key, self.route_key_works(key, &row))),
            }),
            CatalogPage::Menu => {
                CatalogView::Menu(CatalogKey::ALL.map(|key| (key, self.catalog_key_works(key))))
            }
            CatalogPage::Asks(question) => CatalogView::Asks(question),
        }
    }

    fn catalog_list(&self, moved: Option<Scroll>) -> CatalogListView {
        let used = self.catalog().map_or(0, |catalog| catalog.used);
        let first = self.catalog_first(moved);
        let line = |nth: usize| {
            let line = first.saturating_add(nth);
            if line == used {
                return Some(CatalogLine::Create(self.catalog_has_room()));
            }
            self.catalog_row(line).map(CatalogLine::Plan)
        };
        CatalogListView {
            used,
            empty: CATALOG_PLANS.saturating_sub(used),
            lines: core::array::from_fn(line),
        }
    }
}
