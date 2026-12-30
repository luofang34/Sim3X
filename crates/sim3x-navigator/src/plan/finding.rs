//! Other ways to a waypoint than its identifier (sec. 4.1, fig. 4-1 and 4-6).

use sim3x_lines::Refused;

use crate::choices::choices;
use crate::name::NameEntry;
use crate::navigator::Navigator;
use crate::nearest::NearestList;
use crate::pages::Page;
use crate::scroll::Scroll;
use crate::text::Text;

use super::{PlanPage, Purpose, Search, WaypointKind};

/// Places of the part of a name or of a city that the crew enters. Assumed: no figure shows the
/// keypad for it.
pub const WORD_PLACES: usize = 16;

choices!(
    /// Where the crew looks for a waypoint whose identifier it does not know.
    WaypointSource {
        /// Those that were entered or flown to last.
        Recent => "Recent",
        /// Those nearest to the aircraft.
        Nearest => "Nearest",
        /// Those of the plan.
        Plan => "Flight Plan",
        /// Those of the crew.
        User => "User",
        /// Those with a part of a name.
        Name => "Search by\nName",
        /// Those with a part of the name of a city.
        City => "Search by\nCity",
    }
);

impl WaypointSource {
    /// Whether the crew enters words for it.
    const fn has_words(self) -> bool {
        matches!(self, Self::Name | Self::City)
    }
}

/// A list of waypoints that the unit wants.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sought {
    /// Where they are looked for.
    pub source: WaypointSource,
    /// What was entered for it.
    pub words: Text<WORD_PLACES>,
    /// What they have to be, if they are not to be just any.
    pub kind: Option<WaypointKind>,
}

/// A page on that way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum FindPage {
    /// The keys with the sources.
    Menu,
    /// The keypad for the words.
    Words(WaypointSource, NameEntry<WORD_PLACES>),
    /// What was found with them, and where the list was moved.
    List(WaypointSource, Text<WORD_PLACES>, Scroll),
}

impl Navigator {
    pub(super) fn open_find_waypoint(&mut self, purpose: Purpose) {
        self.open(PlanPage::Find(purpose, FindPage::Menu));
    }

    /// A key of the page with the sources.
    pub(super) fn look_in(&mut self, purpose: Purpose, source: WaypointSource) {
        let page = if source.has_words() {
            self.session.key_set = 0;
            FindPage::Words(source, NameEntry::new(Text::EMPTY))
        } else {
            FindPage::List(source, Text::EMPTY, Scroll::default())
        };
        self.open(PlanPage::Find(purpose, page));
    }

    /// 'Enter' on the keypad for the words. Blanks alone are none.
    pub(crate) fn enter_words(
        &mut self,
        purpose: Purpose,
        (source, entry): (WaypointSource, NameEntry<WORD_PLACES>),
    ) -> Result<(), Refused> {
        let words = entry.text();
        if words.as_str().trim().is_empty() {
            return Err(Refused::KeyInhibited);
        }
        let list = FindPage::List(source, words, Scroll::default());
        self.open(PlanPage::Find(purpose, list));
        Ok(())
    }

    /// What the page with a list wants to know. The guide does not tell what is nearest where any
    /// waypoint will do: that it is the airports, as beside the direct course (sec. 5.3), is assumed.
    pub(super) const fn sought(
        &self,
        purpose: Purpose,
        (source, words): (WaypointSource, Text<WORD_PLACES>),
    ) -> Search {
        let kind = purpose.kind();
        match (source, kind) {
            (WaypointSource::Nearest, None) => {
                self.search_of(NearestList::Kind(WaypointKind::Airport))
            }
            (WaypointSource::Nearest, Some(kind)) => self.search_of(NearestList::Kind(kind)),
            _ => Search::Sought(Sought {
                source,
                words,
                kind,
            }),
        }
    }

    /// What the waypoint is for that the page which is shown looks for.
    pub(super) const fn looks_for(&self) -> Option<Purpose> {
        match self.session.pages.shown {
            Page::Plan(PlanPage::Ident(page) | PlanPage::Several(page, _)) => Some(page.purpose),
            Page::Plan(PlanPage::Find(purpose, _)) => Some(purpose),
            _ => None,
        }
    }
}
