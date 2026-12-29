//! What the keys of the pages with the plan do.

use sim3x_lines::Refused;

use crate::name::NameEntry;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::Page;
use crate::scroll::Scroll;
use crate::text::Text;
use crate::view::{LINES_IN_VIEW, Notice};

use super::{
    Around, DirectPage, DirectTouch, IDENT_PLACES, Place, PlanPoint, PlanRequest, RowKind,
    Waypoint, WaypointKind,
};

/// A page that has to do with the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PlanPage {
    /// The list of its points, and where it was moved.
    List(Option<Scroll>),
    /// What can be done with one of them, and the waypoint that it is.
    Options(PlanPoint, RowKind, Option<Waypoint>),
    /// What can be done with the whole.
    Menu,
    /// The question before something is done.
    Asks(PlanQuestion),
    /// The keypad for an identifier.
    Ident(IdentPage),
    /// The waypoints that have it.
    Several(IdentPage, Scroll),
    /// The page for a direct course.
    Direct(DirectPage),
    /// The keypad for that course.
    Course(NumberEntry),
}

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
}

/// A question before something is done, which 'OK' answers and 'Cancel' leaves
/// (sec. 4.2.1.1, 4.2.1.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanQuestion {
    /// Whether to fly the leg to a row.
    Activate(PlanPoint),
    /// Whether to take a row out.
    Remove(PlanPoint),
    /// Whether to take a hold out (sec. 4.2.3.2).
    RemoveHold(PlanPoint),
    /// Whether to take the plan away.
    Delete,
}

/// A key of the options of a waypoint (sec. 4.2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaypointKey {
    /// Flies the leg to it.
    Activate,
    /// Loads a procedure of it.
    LoadProcedure,
    /// Puts another before it.
    InsertBefore,
    /// Puts another behind it.
    InsertAfter,
    /// Shows what is known of it.
    Info,
    /// Puts a point before or behind it on the way.
    AlongTrack,
    /// Holds at it.
    Hold,
    /// Flies on along an airway.
    LoadAirway,
    /// Takes it out.
    Remove,
}

/// A key of the menu of the plan (sec. 4.3). Those for the descent and for the temperature are
/// missing: an installer has to enable them, and none is known to have done so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlanKey {
    /// The plans in memory.
    Catalog,
    /// Keeps this one there.
    Store,
    /// Takes it away.
    Delete,
    /// Chooses what stands beside its points.
    DataFields,
    /// Shows it on a map.
    Preview,
    /// Flies beside it.
    ParallelTrack,
    /// Turns it round.
    Invert,
}

/// A touch of a page with the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanTouch {
    /// The point in a row, by its place in view.
    Point(usize),
    /// 'Add Waypoint'.
    Add,
    /// 'Menu'.
    Menu,
    /// A key of the options of a waypoint.
    Waypoint(WaypointKey),
    /// A key of the menu.
    Key(PlanKey),
    /// 'OK'.
    Accept,
    /// The key with the waypoint that is predicted.
    Predicted,
    /// One of the waypoints that are called alike, by its place in view.
    Found(usize),
    /// 'Find', which leads to other ways to look for a waypoint.
    Find,
    /// Something on the page for a direct course.
    Direct(DirectTouch),
}

impl PlanPage {
    /// Whether its key at the bottom left throws something away (sec. 4.1, 4.2.1.1, 5.1).
    pub(crate) const fn is_cancelled(self) -> bool {
        matches!(
            self,
            Self::Asks(_) | Self::Ident(_) | Self::Direct(_) | Self::Course(_)
        )
    }
}

impl Purpose {
    pub(super) const fn around(self, count: usize) -> Around {
        match self {
            Self::Append => Around::Before(count),
            Self::Before(point) => Around::Before(point.place),
            Self::After(point) => Around::Before(point.place.saturating_add(1)),
            Self::Direct | Self::Info(_) | Self::Procedures => Around::Aircraft,
        }
    }

    /// The kind it has to be. The guide has the crew choose the kind before the identifier
    /// (sec. 7.1); that the keypad finds no other then is assumed.
    pub(super) const fn kind(self) -> Option<WaypointKind> {
        match self {
            Self::Info(kind) => Some(kind),
            Self::Procedures => Some(WaypointKind::Airport),
            Self::Append | Self::Before(_) | Self::After(_) | Self::Direct => None,
        }
    }
}

impl WaypointKey {
    /// Every key, as they stand on the page.
    pub const ALL: [Self; 9] = [
        Self::Activate,
        Self::LoadProcedure,
        Self::InsertBefore,
        Self::InsertAfter,
        Self::Info,
        Self::AlongTrack,
        Self::Hold,
        Self::LoadAirway,
        Self::Remove,
    ];

    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Activate => "Activate Leg",
            Self::LoadProcedure => "Load PROC",
            Self::InsertBefore => "Insert Before",
            Self::InsertAfter => "Insert After",
            Self::Info => "Waypoint Info",
            Self::AlongTrack => "Along Track",
            Self::Hold => "Hold at WPT",
            Self::LoadAirway => "Load Airway",
            Self::Remove => "Remove",
        }
    }

    /// Whether the key is there for a row of `kind`, and then whether it does something. The
    /// options of a hold are only to take it out (sec. 4.2.3.2). Procedures are those of
    /// airports, and airways lead over other points (fig. 4-1). The first point of a plan has no
    /// leg that leads to it (fig. 4-4).
    pub const fn at(self, point: PlanPoint, kind: RowKind) -> Option<bool> {
        let is_airport = matches!(kind, RowKind::Waypoint(WaypointKind::Airport));
        let is_point = matches!(kind, RowKind::Waypoint(_));
        match (self, kind) {
            (Self::Remove, _) => Some(true),
            (_, RowKind::Hold) => None,
            (Self::LoadProcedure, _) if !is_airport => None,
            (Self::LoadAirway, _) if is_airport => None,
            (Self::Activate | Self::AlongTrack, _) if point.place == 0 => Some(false),
            (Self::LoadAirway | Self::Info | Self::AlongTrack | Self::Hold, _) => Some(is_point),
            _ => Some(true),
        }
    }
}

impl PlanKey {
    /// Every key, as they stand on the page.
    pub const ALL: [Self; 7] = [
        Self::Catalog,
        Self::Store,
        Self::Delete,
        Self::Preview,
        Self::ParallelTrack,
        Self::Invert,
        Self::DataFields,
    ];

    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Catalog => "Catalog",
            Self::Store => "Store",
            Self::Delete => "Delete",
            Self::DataFields => "Edit Data Fields",
            Self::Preview => "Preview",
            Self::ParallelTrack => "Parallel Track",
            Self::Invert => "Invert",
        }
    }
}

impl Navigator {
    /// Opens the page of the plan.
    pub(crate) fn open_plan(&mut self) {
        self.session.pages.open(Page::Plan(PlanPage::List(None)));
    }

    pub(crate) fn touch_plan(&mut self, touch: PlanTouch) -> Result<(), Refused> {
        let Page::Plan(shown) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        match (shown, touch) {
            (PlanPage::List(moved), PlanTouch::Point(line)) => self.open_point(moved, line),
            (PlanPage::List(_), PlanTouch::Add) => self.open_ident(Purpose::Append),
            (PlanPage::List(_), PlanTouch::Menu) => {
                self.open(PlanPage::Menu);
                Ok(())
            }
            (PlanPage::Options(point, kind, waypoint), PlanTouch::Waypoint(key)) => {
                self.work_point(point, (kind, waypoint), key)
            }
            (PlanPage::Menu, PlanTouch::Key(key)) => self.work_plan(key),
            (PlanPage::Asks(question), PlanTouch::Accept) => self.accept(question),
            (PlanPage::Ident(page), PlanTouch::Predicted) => {
                let predicted = self.places().and_then(|places| places.predicted);
                self.take_place(page.purpose, predicted)
            }
            (PlanPage::Several(page, scroll), PlanTouch::Found(line)) => {
                let place = self.several_from(scroll).nth(line);
                self.take_place(page.purpose, place.filter(|_| line < LINES_IN_VIEW))
            }
            (PlanPage::Ident(_), PlanTouch::Find) => self.not_available(),
            (PlanPage::Direct(page), PlanTouch::Direct(touch)) => self.touch_direct(page, touch),
            _ => Err(Refused::KeyInhibited),
        }
    }

    pub(super) fn open(&mut self, page: PlanPage) {
        self.session.pages.open(Page::Plan(page));
    }

    /// What is not built yet says so (NHM-006).
    pub(crate) fn not_available(&mut self) -> Result<(), Refused> {
        self.session.notice = Some(Notice::NotAvailable);
        Err(Refused::KeyInhibited)
    }

    fn open_point(&mut self, moved: Option<Scroll>, line: usize) -> Result<(), Refused> {
        let scroll = self.list_scroll(moved);
        let first = scroll.first(self.plan_rows(), super::PLAN_IN_VIEW);
        let place = first.saturating_add(line);
        let row = self.plan().and_then(|plan| plan.row(place));
        let row = row.filter(|_| line < super::PLAN_IN_VIEW);
        let row = row.ok_or(Refused::KeyInhibited)?;
        let point = PlanPoint {
            place,
            ident: row.ident,
        };
        self.open(PlanPage::Options(point, row.kind, row.waypoint));
        Ok(())
    }

    pub(crate) fn open_ident(&mut self, purpose: Purpose) -> Result<(), Refused> {
        self.session.key_set = 0;
        let entry = NameEntry::new(Text::EMPTY);
        self.open(PlanPage::Ident(IdentPage { entry, purpose }));
        Ok(())
    }

    fn work_point(
        &mut self,
        point: PlanPoint,
        (kind, waypoint): (RowKind, Option<Waypoint>),
        key: WaypointKey,
    ) -> Result<(), Refused> {
        if key.at(point, kind) != Some(true) {
            return Err(Refused::KeyInhibited);
        }
        match key {
            WaypointKey::Activate => self.open(PlanPage::Asks(PlanQuestion::Activate(point))),
            WaypointKey::Remove => self.open(PlanPage::Asks(match kind {
                RowKind::Hold => PlanQuestion::RemoveHold(point),
                RowKind::Waypoint(_) | RowKind::Leg => PlanQuestion::Remove(point),
            })),
            WaypointKey::InsertBefore => self.open_ident(Purpose::Before(point))?,
            WaypointKey::InsertAfter => self.open_ident(Purpose::After(point))?,
            WaypointKey::Info => self.show_info(waypoint.ok_or(Refused::KeyInhibited)?)?,
            WaypointKey::LoadProcedure
            | WaypointKey::AlongTrack
            | WaypointKey::Hold
            | WaypointKey::LoadAirway => return self.not_available(),
        }
        Ok(())
    }

    /// Whether `key` of the menu does something with the plan that is there (fig. 4-3).
    pub(crate) fn plan_key_works(&self, key: PlanKey) -> bool {
        match key {
            PlanKey::Delete => self.plan_count() > 0,
            PlanKey::Invert | PlanKey::Preview => self.plan_count() > 1,
            _ => true,
        }
    }

    fn work_plan(&mut self, key: PlanKey) -> Result<(), Refused> {
        if !self.plan_key_works(key) {
            return Err(Refused::KeyInhibited);
        }
        match key {
            PlanKey::Delete => {
                self.open(PlanPage::Asks(PlanQuestion::Delete));
                Ok(())
            }
            // The guide has no question before it (sec. 4.3.2).
            PlanKey::Invert => self.request(PlanRequest::Invert),
            PlanKey::Catalog
            | PlanKey::Store
            | PlanKey::DataFields
            | PlanKey::Preview
            | PlanKey::ParallelTrack => self.not_available(),
        }
    }

    fn accept(&mut self, question: PlanQuestion) -> Result<(), Refused> {
        self.request(match question {
            PlanQuestion::Activate(point) => PlanRequest::Activate(point),
            PlanQuestion::Remove(point) | PlanQuestion::RemoveHold(point) => {
                PlanRequest::Remove(point)
            }
            PlanQuestion::Delete => PlanRequest::Delete,
        })
    }

    /// Asks for `request` and shows the plan again.
    fn request(&mut self, request: PlanRequest) -> Result<(), Refused> {
        self.ask_for(request)?;
        self.back_to_plan();
        // The end of the plan stays in view while it grows.
        if let (PlanRequest::Append(_), Page::Plan(PlanPage::List(scroll))) =
            (request, &mut self.session.pages.shown)
        {
            *scroll = Some(Scroll::at(usize::MAX));
        }
        Ok(())
    }

    /// Asks for `request`. One that nobody has taken yet is not lost to the next.
    pub(crate) const fn ask_for(&mut self, request: PlanRequest) -> Result<(), Refused> {
        if self.session.request.is_some() {
            return Err(Refused::KeyInhibited);
        }
        self.session.request = Some(request);
        Ok(())
    }

    /// Goes back to the list of the plan, from whatever stands on it.
    pub(crate) fn back_to_plan(&mut self) {
        while let Page::Plan(page) = self.session.pages.shown {
            if matches!(page, PlanPage::List(_)) || !self.session.pages.back() {
                return;
            }
        }
    }

    /// 'Cancel' under a question leads back to the plan and not to the page before
    /// (sec. 4.2.1.1).
    pub(crate) fn leave_question(&mut self) -> bool {
        let asks = matches!(self.session.pages.shown, Page::Plan(PlanPage::Asks(_)));
        if asks {
            self.back_to_plan();
        }
        asks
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

    fn take_place(&mut self, purpose: Purpose, place: Option<Place>) -> Result<(), Refused> {
        let waypoint = place.ok_or(Refused::KeyInhibited)?.waypoint;
        let request = match purpose {
            Purpose::Append => PlanRequest::Append(waypoint),
            Purpose::Before(point) => PlanRequest::InsertBefore(point, waypoint),
            Purpose::After(point) => PlanRequest::InsertAfter(point, waypoint),
            Purpose::Direct => return self.choose_direct(waypoint),
            Purpose::Info(_) => return self.choose_info(waypoint),
            Purpose::Procedures => return self.choose_airport(waypoint),
        };
        self.request(request)
    }

    /// Those that are called alike, from the first in view on.
    pub(crate) fn several_from(&self, scroll: Scroll) -> impl Iterator<Item = Place> + use<> {
        let found = self.places().map(|places| (places.found, places.count()));
        let (found, count) = found.unwrap_or(([None; super::FOUND], 0));
        let first = scroll.first(count, LINES_IN_VIEW);
        found.into_iter().flatten().skip(first)
    }
}
