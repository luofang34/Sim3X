//! The keypad for the identifier of a waypoint, and what the waypoint is looked for (sec. 1.12).

use sim3x_lines::Refused;

use crate::home::StretchSide;
use crate::name::NameEntry;
use crate::navigator::Navigator;
use crate::scroll::Scroll;
use crate::text::Text;
use crate::view::LINES_IN_VIEW;

use super::{Around, FOUND, IDENT_PLACES, Place, PlanPage, PlanPoint, PlanRequest, WaypointKind};

/// The keypad for an identifier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IdentPage {
    pub(crate) entry: NameEntry<IDENT_PLACES>,
    pub(crate) purpose: Purpose,
}

/// What a waypoint is looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// The end of the plan.
    Append,
    /// The place before a point.
    Before(PlanPoint),
    /// The place behind a point.
    After(PlanPoint),
    /// A direct course.
    Direct,
    /// What is known of one of that kind.
    Info(WaypointKind),
    /// The procedures of an airport.
    Procedures,
    /// An end of the stretch that the crew plans.
    Stretch(StretchSide),
    /// Where satellites are wanted.
    Prediction,
    /// The place of a waypoint that the crew makes, told from the first or the second one.
    Reference(usize),
}

impl Purpose {
    pub(super) const fn around(self, count: usize) -> Around {
        match self {
            Self::Append => Around::Before(count),
            Self::Before(point) => Around::Before(point.place),
            Self::After(point) => Around::Before(point.place.saturating_add(1)),
            Self::Direct
            | Self::Info(_)
            | Self::Procedures
            | Self::Stretch(_)
            | Self::Prediction
            | Self::Reference(_) => Around::Aircraft,
        }
    }

    /// The kind it has to be. The guide has the crew choose the kind before the identifier
    /// (sec. 7.1); that the keypad finds no other then is assumed.
    pub(super) const fn kind(self) -> Option<WaypointKind> {
        match self {
            Self::Info(kind) => Some(kind),
            Self::Procedures => Some(WaypointKind::Airport),
            Self::Append
            | Self::Before(_)
            | Self::After(_)
            | Self::Direct
            | Self::Stretch(_)
            | Self::Prediction
            | Self::Reference(_) => None,
        }
    }
}

impl Navigator {
    pub(crate) fn open_ident(&mut self, purpose: Purpose) -> Result<(), Refused> {
        self.session.key_set = 0;
        let entry = NameEntry::new(Text::EMPTY);
        self.open(PlanPage::Ident(IdentPage { entry, purpose }));
        Ok(())
    }

    /// 'Enter' on the keypad takes the waypoint in the field. If several are called so the crew
    /// chooses; the figures only tell that there are several (sec. 1.12.1).
    pub(crate) fn enter_ident(&mut self, page: IdentPage) -> Result<(), Refused> {
        let places = self.places().ok_or(Refused::KeyInhibited)?;
        let [first, ..] = places.found;
        if places.count() > 1 {
            self.open(PlanPage::Several(page, Scroll::default()));
            return Ok(());
        }
        self.take_place(page.purpose, first)
    }

    pub(super) fn take_place(
        &mut self,
        purpose: Purpose,
        place: Option<Place>,
    ) -> Result<(), Refused> {
        let waypoint = place.ok_or(Refused::KeyInhibited)?.waypoint;
        let request = match purpose {
            Purpose::Append => PlanRequest::Append(waypoint),
            Purpose::Before(point) => PlanRequest::InsertBefore(point, waypoint),
            Purpose::After(point) => PlanRequest::InsertAfter(point, waypoint),
            Purpose::Direct => return self.choose_direct(waypoint),
            Purpose::Info(_) => return self.choose_info(waypoint),
            Purpose::Procedures => return self.choose_airport(waypoint),
            Purpose::Stretch(side) => return self.choose_stretch_end(side, waypoint),
            Purpose::Prediction => return self.choose_arrival(waypoint),
            Purpose::Reference(nth) => return self.choose_reference(nth, waypoint),
        };
        self.request(request)
    }

    /// Those that are called alike, from the first in view on.
    pub(crate) fn several_from(&self, scroll: Scroll) -> impl Iterator<Item = Place> + use<> {
        let found = self.places().map(|places| (places.found, places.count()));
        let (found, count) = found.unwrap_or(([None; FOUND], 0));
        let first = scroll.first(count, LINES_IN_VIEW);
        found.into_iter().flatten().skip(first)
    }
}
