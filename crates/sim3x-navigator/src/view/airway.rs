//! What stands on the pages for an airway (190-01004-03 Rev. P, sec. 4.2.2).

use crate::navigator::Navigator;
use crate::plan::{AirwayChoice, AirwayKey, AirwayName, AirwayPage, AirwayRow, PointName};
use crate::scroll::Scroll;
use crate::view::LINES_IN_VIEW;

/// From the top down (fig. 4-28).
const OPTIONS: [AirwayKey; 3] = [AirwayKey::Collapse, AirwayKey::Select, AirwayKey::Remove];

/// The options of an airway (fig. 4-28).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AirwayOptionsView {
    /// Its keys, and whether they do anything now.
    pub keys: [(AirwayKey, bool); 3],
    /// Only the rows of the airways are shown, which the first key tells.
    pub is_collapsed: bool,
}

impl AirwayOptionsView {
    /// Its title.
    pub const TITLE: &str = "Airway Options";
}

/// The page on which an airway is put together (fig. 4-25).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AirwayView {
    /// Where it is joined.
    pub entry: PointName,
    /// It, once it is chosen.
    pub airway: Option<AirwayName>,
    /// Where it is left.
    pub exit: Option<PointName>,
}

impl AirwayView {
    /// Its title.
    pub const TITLE: &str = "Load Airway";
    /// What stands over the waypoint where the airway is joined.
    pub const ENTRY: &str = "Entry Waypoint";

    /// The words of the key that opens the list for `choice`.
    pub const fn words(choice: AirwayChoice) -> &'static str {
        match choice {
            AirwayChoice::Airway => "Airway",
            AirwayChoice::Exit => "Exit Waypoint",
        }
    }

    /// Whether that key does something: without an airway there are no points to leave it.
    pub const fn works(&self, choice: AirwayChoice) -> bool {
        matches!(choice, AirwayChoice::Airway) || self.airway.is_some()
    }

    /// Whether all is chosen, so that it can be loaded.
    pub const fn is_whole(&self) -> bool {
        self.airway.is_some() && self.exit.is_some()
    }
}

/// A list to choose an airway from, or the point where it is left (fig. 4-23 and 4-24).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirwayListView {
    /// The airway whose points they are.
    pub of: Option<AirwayName>,
    /// The rows in view.
    pub lines: [Option<AirwayRow>; LINES_IN_VIEW],
}

impl AirwayListView {
    /// The first words of its title. Behind those for a point stands the airway.
    pub const fn title(&self) -> &'static str {
        match self.of {
            None => "Select Airway",
            Some(_) => "Select Exit",
        }
    }
}

impl Navigator {
    pub(super) fn airway_options(&self) -> AirwayOptionsView {
        AirwayOptionsView {
            keys: OPTIONS.map(|key| (key, self.airway_key_works(key))),
            is_collapsed: self.session.collapses_airways,
        }
    }

    pub(super) const fn airway_view(page: AirwayPage) -> AirwayView {
        AirwayView {
            entry: page.entry.ident,
            airway: page.airway,
            exit: page.exit,
        }
    }

    pub(super) fn airway_list_view(
        &self,
        page: AirwayPage,
        choice: AirwayChoice,
        scroll: Scroll,
    ) -> AirwayListView {
        AirwayListView {
            of: page.airway.filter(|_| choice == AirwayChoice::Exit),
            lines: core::array::from_fn(|line| self.airway_row(scroll, line)),
        }
    }
}
