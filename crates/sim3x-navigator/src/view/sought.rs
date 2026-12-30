//! What stands on the pages that find a waypoint without its identifier (fig. 4-6).

use crate::keyboard::KeySet;
use crate::name::NameEntry;
use crate::navigator::Navigator;
use crate::plan::{FindPage, WORD_PLACES, WaypointSource};
use crate::view::LINES_IN_VIEW;
use crate::view::nearest::PlaceLine;

/// A page that finds a waypoint.
#[expect(
    clippy::large_enum_variant,
    reason = "the unit is one value that is copied whole, without a heap"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SoughtView {
    /// The keys with [where](WaypointSource) it is looked for.
    Menu,
    /// The keypad for a part of a name.
    Words(SoughtWords),
    /// What was found.
    List(SoughtList),
}

impl SoughtView {
    /// The title of the page with the keys.
    pub const MENU: &str = "Find Waypoints";
}

/// The keypad for a part of a name or of a city.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoughtWords {
    /// Where it is looked for.
    pub source: WaypointSource,
    /// What was entered.
    pub entry: NameEntry<WORD_PLACES>,
    /// The keys in view.
    pub keys: KeySet,
}

impl SoughtWords {
    /// What stands under the field. The words are ours.
    pub const fn label(&self) -> &'static str {
        match self.source {
            WaypointSource::City => "City",
            _ => "Name",
        }
    }
}

/// A list of what was found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoughtList {
    /// Where it was looked for.
    pub source: WaypointSource,
    /// Those in view.
    pub lines: [Option<PlaceLine>; LINES_IN_VIEW],
    /// It is known that there is none.
    pub is_empty: bool,
}

impl SoughtList {
    /// What stands on an empty list, as beside an identifier that nothing has.
    pub const NONE: &str = "Not found";

    /// Its title. The words are ours.
    pub const fn title(&self) -> &'static str {
        match self.source {
            WaypointSource::Recent => "Recent Waypoints",
            WaypointSource::Nearest => "Nearest Waypoints",
            WaypointSource::Plan => "Flight Plan Waypoints",
            WaypointSource::User => "User Waypoints",
            WaypointSource::Name => "Search by Name",
            WaypointSource::City => "Search by City",
        }
    }
}

impl Navigator {
    pub(super) fn sought_view(&self, page: FindPage) -> SoughtView {
        match page {
            FindPage::Menu => SoughtView::Menu,
            FindPage::Words(source, entry) => SoughtView::Words(SoughtWords {
                source,
                entry,
                keys: self.memory.settings.keyboard.keys(self.session.key_set),
            }),
            FindPage::List(source, _, scroll) => SoughtView::List(SoughtList {
                source,
                lines: self.place_lines(scroll),
                is_empty: self.places().is_some_and(|places| places.count() == 0),
            }),
        }
    }
}
