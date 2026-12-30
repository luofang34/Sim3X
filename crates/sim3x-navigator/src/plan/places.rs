//! What the unit asks its databases about waypoints, and what they answer.

use sim3x_lines::{Direction, Miles};

use crate::navigator::Navigator;
use crate::nearest::{Listed, NearestPage};
use crate::pages::Page;
use crate::text::Text;

use crate::settings::NearestAirports;

use super::{
    DirectPage, DirectTab, FindPage, IDENT_PLACES, IdentPage, PlanPage, Sought, Waypoint,
    WaypointKind,
};

/// How many waypoints an answer has at most (sec. 5.3).
pub const FOUND: usize = 25;

/// How far away the nearest are looked for, nautical miles (sec. 5.3).
pub const NEAREST_NM: f64 = 200.0;

/// What the unit wants to know of waypoints.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Search {
    /// Those that are called so.
    Called {
        /// What stands on the keypad.
        ident: Text<IDENT_PLACES>,
        /// Where the nearest is wanted.
        around: Around,
        /// What it has to be, if it is not to be just any.
        kind: Option<WaypointKind>,
    },
    /// The airports nearest to the aircraft, not further than [`NEAREST_NM`], of those that the
    /// crew wants to see (sec. 15.4.3).
    NearestAirports(NearestAirports),
    /// Heliports nearest to the aircraft, not further than [`NEAREST_NM`].
    NearestHeliports(NearestAirports),
    /// Those of a list from which the crew chooses.
    Sought(Sought),
    /// The waypoints of a kind nearest to the aircraft, not further than [`NEAREST_NM`].
    Nearest(WaypointKind),
    /// The nearest airports with a frequency on which the weather is read out.
    NearestWeather,
    /// One that was chosen: all that is known of it.
    Chosen(Waypoint),
}

/// The place round which a waypoint is looked for (sec. 1.12.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Around {
    /// The aircraft.
    Aircraft,
    /// The middle between the point at a place of the plan and the one before it. Before the
    /// first that is the first, behind the last the last, and without a plan the aircraft.
    Before(usize),
}

/// The answer to a [`Search`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Places {
    /// What was asked. An answer to anything else than what the page needs is not shown.
    pub search: Search,
    /// They, the nearest first. If none is called as was asked, those of the first identifier in
    /// the alphabet that begins so.
    pub found: [Option<Place>; FOUND],
    /// The nearest whose identifier begins as was asked.
    pub predicted: Option<Place>,
}

/// A waypoint, and the way to it from the aircraft.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// It.
    pub waypoint: Waypoint,
    /// Its name.
    pub name: Text<24>,
    /// The state or country it is in.
    pub region: Text<24>,
    /// How far away it is.
    pub distance: Option<Miles>,
    /// The true bearing to it.
    pub bearing: Option<Direction>,
    /// Where it lies, clockwise from the direction of flight.
    pub ahead: Option<Direction>,
    /// What a list of the nearest tells of it besides.
    pub listed: Listed,
}

impl Navigator {
    /// The keypad for an identifier that is shown, or that lies under the list of those that
    /// are called alike.
    pub(crate) const fn ident_page(&self) -> Option<IdentPage> {
        match self.session.pages.shown {
            Page::Plan(PlanPage::Ident(page) | PlanPage::Several(page, _)) => Some(page),
            _ => None,
        }
    }

    /// What the page that is shown wants to know of waypoints.
    pub fn search(&self) -> Option<Search> {
        if !self.is_started() {
            return None;
        }
        if let Page::Plan(PlanPage::Direct(DirectPage { tab, chosen, .. })) =
            self.session.pages.shown
        {
            let nearest = self.memory.settings.nearest;
            return match tab {
                DirectTab::Waypoint => chosen.map(Search::Chosen),
                DirectTab::Plan => None,
                DirectTab::Nearest => Some(Search::NearestAirports(nearest)),
            };
        }
        if let Page::Nearest(page) = self.session.pages.shown {
            return match page {
                NearestPage::Waypoints(list, _) => Some(self.search_of(list)),
                NearestPage::Menu(_) | NearestPage::Stations(..) | NearestPage::Airspaces(_) => {
                    None
                }
            };
        }
        if let Page::Plan(PlanPage::Find(purpose, page)) = self.session.pages.shown {
            return match page {
                FindPage::List(source, words, _) => Some(self.sought(purpose, (source, words))),
                FindPage::Menu | FindPage::Words(..) => None,
            };
        }
        let page = self.ident_page()?;
        let ident = page.entry.text();
        (!ident.is_empty()).then_some(Search::Called {
            ident,
            around: page.purpose.around(self.plan_count()),
            kind: page.purpose.kind(),
        })
    }

    /// The answer to that.
    pub(crate) fn places(&self) -> Option<&Places> {
        let search = self.search()?;
        let places = self.inputs.places();
        places.filter(|places| places.search == search)
    }
}

impl Places {
    /// How many are called as the first is.
    pub(crate) fn count(&self) -> usize {
        self.found.iter().flatten().count()
    }
}
