//! What the unit asks its databases about waypoints, and what they answer.

use sim3x_lines::{Direction, Miles};

use crate::navigator::Navigator;
use crate::pages::Page;
use crate::text::Text;

use super::{IDENT_PLACES, IdentPage, PlanPage, Waypoint};

/// How many waypoints an answer has at most.
pub const FOUND: usize = 9;

/// What the unit wants to know of waypoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Search {
    /// What stands on the keypad.
    pub ident: Text<IDENT_PLACES>,
    /// Where the nearest is wanted.
    pub around: Around,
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
    /// Those that are called so, the nearest first. If there are none, those of the first
    /// identifier in the alphabet that begins so.
    pub found: [Option<Place>; FOUND],
    /// The nearest whose identifier begins so.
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
        let page = self.ident_page().filter(|_| self.is_started())?;
        let ident = page.entry.text();
        (!ident.is_empty()).then_some(Search {
            ident,
            around: page.purpose.around(self.plan_count()),
        })
    }

    /// The answer to that.
    pub(crate) fn places(&self) -> Option<&Places> {
        let search = self.search()?;
        let places = self.inputs.places.as_ref();
        places.filter(|places| places.search == search)
    }
}

impl Places {
    /// How many are called as the first is.
    pub(crate) fn count(&self) -> usize {
        self.found.iter().flatten().count()
    }
}
