//! What the keys of the pages with the plan do.

use sim3x_lines::Refused;

use crate::home::StretchSide;
use crate::name::NameEntry;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::Page;
use crate::scroll::Scroll;
use crate::text::Text;
use crate::view::{LINES_IN_VIEW, Notice};

use super::{
    AirwayChoice, AirwayPage, AirwayTouch, AlongTrack, Around, ColumnTouch, DirectPage,
    DirectTouch, HoldAt, HoldNumber, HoldPage, HoldTouch, IDENT_PLACES, ParallelTouch,
    ParallelTrack, Place, PlanKey, PlanPoint, PlanRequest, PreviewPage, PreviewTouch, RowKind,
    Waypoint, WaypointKey, WaypointKind,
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
    /// A hold (fig. 4-30).
    Hold(HoldAt, HoldPage),
    /// What can be done with an airway, and the page for another in its place, if one can be
    /// joined there.
    AirwayOptions(PlanPoint, Option<AirwayPage>),
    /// The page on which an airway is put together (fig. 4-25).
    Airway(AirwayPage),
    /// A list on that page to choose from.
    AirwayList(AirwayPage, AirwayChoice, Scroll),
    /// What stands beside the points (fig. 4-54).
    Columns,
    /// The picture of the plan or of an airway.
    Preview(PreviewPage),
    /// A course beside the plan, before it is flown.
    Parallel(ParallelTrack),
    /// The keypad for a number on one of these pages.
    Number(PlanNumber, NumberEntry),
}

/// A number that the crew enters on a page with the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanNumber {
    /// The direct course (fig. 5-2).
    Course,
    /// How far a course lies beside the plan (sec. 4.3.5).
    Offset,
    /// How far a point lies from another along the plan (fig. 4-16).
    AlongTrack(AlongTrack),
    /// One of a hold (fig. 4-30).
    Hold(HoldAt, HoldNumber),
}

impl PlanNumber {
    /// Whether its keypad has a point.
    pub const fn has_point(self) -> bool {
        matches!(self, Self::Hold(_, HoldNumber::Distance))
    }
}

impl PlanNumber {
    /// The name of its key, and the title of its keypad.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Course => "Course To",
            Self::Offset => "Offset",
            Self::AlongTrack(_) => "Along Track Offset",
            Self::Hold(_, number) => number.as_str(),
        }
    }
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
    /// An end of the stretch that the crew plans.
    Stretch(StretchSide),
    /// Where satellites are wanted.
    Prediction,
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
    /// Whether to take an airway out.
    RemoveAirway(PlanPoint),
    /// Whether to take the plan away.
    Delete,
}

/// A touch of a page with the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanTouch {
    /// The point in a row, by its place in view.
    Point(usize),
    /// 'Add Waypoint'.
    Add,
    /// 'Mode', which has the point lie on the other side of the waypoint.
    Mode,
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
    /// Something on the page for a course beside the plan.
    Parallel(ParallelTouch),
    /// Something on the page for a hold.
    Hold(HoldTouch),
    /// Something on a page for an airway.
    Airway(AirwayTouch),
    /// Something on the page for what stands beside the points.
    Column(ColumnTouch),
    /// Something on the picture of the plan.
    Preview(PreviewTouch),
}

impl PlanPage {
    /// Whether its key at the bottom left throws something away (sec. 4.1, 4.2.1.1, 4.3.5,
    /// 5.1 and 5.8).
    pub(crate) const fn is_cancelled(self) -> bool {
        match self {
            // Fig. 4-16.
            Self::Number(PlanNumber::AlongTrack(_), _) => false,
            Self::Asks(_)
            | Self::Ident(_)
            | Self::Direct(_)
            | Self::Parallel(_)
            | Self::Hold(..)
            | Self::Airway(_)
            | Self::Number(..) => true,
            _ => false,
        }
    }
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
            | Self::Prediction => Around::Aircraft,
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
            | Self::Prediction => None,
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
            (PlanPage::Number(PlanNumber::AlongTrack(along), entry), PlanTouch::Mode) => {
                self.turn_along(along, entry)
            }
            (PlanPage::Ident(_), PlanTouch::Find) => self.not_available(),
            (PlanPage::Direct(page), PlanTouch::Direct(touch)) => self.touch_direct(page, touch),
            (PlanPage::Parallel(track), PlanTouch::Parallel(touch)) => {
                self.touch_parallel(track, touch)
            }
            (PlanPage::Hold(at, page), PlanTouch::Hold(touch)) => {
                self.touch_hold((at, page), touch)
            }
            (_, PlanTouch::Airway(touch)) => self.touch_airway(shown, touch),
            (PlanPage::Columns, PlanTouch::Column(touch)) => self.touch_columns(touch),
            (PlanPage::Preview(page), PlanTouch::Preview(touch)) => self.touch_preview(page, touch),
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
        let row = self
            .plan()
            .and_then(|plan| plan.row(first.saturating_add(line)));
        let row = row.filter(|_| line < super::PLAN_IN_VIEW);
        let row = row.ok_or(Refused::KeyInhibited)?;
        match row.kind {
            RowKind::Airway { .. } => {
                self.open_airway_options(&row);
                return Ok(());
            }
            RowKind::Procedure(kind) => {
                self.open_procedure_options(kind);
                return Ok(());
            }
            RowKind::Waypoint(_) | RowKind::AlongTrack | RowKind::Hold | RowKind::Leg => {}
        }
        self.open(PlanPage::Options(row.point(), row.kind, row.waypoint));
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
        if self.waypoint_key(key, point, kind) != Some(true) {
            return Err(Refused::KeyInhibited);
        }
        match key {
            WaypointKey::Activate => self.open(PlanPage::Asks(PlanQuestion::Activate(point))),
            WaypointKey::Remove => self.open(PlanPage::Asks(match kind {
                RowKind::Hold => PlanQuestion::RemoveHold(point),
                RowKind::Airway { .. } => PlanQuestion::RemoveAirway(point),
                RowKind::Waypoint(_)
                | RowKind::AlongTrack
                | RowKind::Leg
                | RowKind::Procedure(_) => PlanQuestion::Remove(point),
            })),
            WaypointKey::InsertBefore => self.open_ident(Purpose::Before(point))?,
            WaypointKey::InsertAfter => self.open_ident(Purpose::After(point))?,
            WaypointKey::Info => self.show_info(waypoint.ok_or(Refused::KeyInhibited)?)?,
            WaypointKey::AlongTrack => self.open_along(point),
            WaypointKey::Hold => self.open_hold(point),
            WaypointKey::LoadProcedure => {
                self.open_procedures_at(waypoint.ok_or(Refused::KeyInhibited)?)?;
            }
            WaypointKey::LoadAirway => {
                self.open_airway(point, waypoint.ok_or(Refused::KeyInhibited)?);
            }
        }
        Ok(())
    }

    /// Whether `key` is there for a row of `kind`, and then whether it does something. Without an
    /// airway that leads over the waypoint there is none to load.
    pub(crate) fn waypoint_key(
        &self,
        key: WaypointKey,
        point: PlanPoint,
        kind: RowKind,
    ) -> Option<bool> {
        let works = key.at(point, kind)?;
        Some(works && (key != WaypointKey::LoadAirway || self.airway_count() > 0))
    }

    /// Whether `key` of the menu does something with the plan that is there (fig. 4-3).
    pub(crate) fn plan_key_works(&self, key: PlanKey) -> bool {
        match key {
            PlanKey::Delete => self.plan_count() > 0,
            PlanKey::Invert | PlanKey::Preview | PlanKey::ParallelTrack => self.plan_count() > 1,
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
            PlanKey::ParallelTrack => self.open_parallel(),
            PlanKey::Preview => {
                // From the picture the crew goes back to the plan (sec. 4.3.9.1).
                self.back_to_plan();
                self.open_preview(None);
                Ok(())
            }
            PlanKey::DataFields => {
                self.open(PlanPage::Columns);
                Ok(())
            }
            PlanKey::Catalog | PlanKey::Store => self.not_available(),
        }
    }

    fn accept(&mut self, question: PlanQuestion) -> Result<(), Refused> {
        self.request(match question {
            PlanQuestion::Activate(point) => PlanRequest::Activate(point),
            PlanQuestion::Remove(point) | PlanQuestion::RemoveHold(point) => {
                PlanRequest::Remove(point)
            }
            PlanQuestion::RemoveAirway(point) => PlanRequest::RemoveAirway(point),
            PlanQuestion::Delete => PlanRequest::Delete,
        })
    }

    /// Asks for `request` and shows the plan again.
    pub(super) fn request(&mut self, request: PlanRequest) -> Result<(), Refused> {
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

    /// Opens the keypad for `number`, which `is` there until another is entered.
    pub(super) fn open_number(&mut self, number: PlanNumber, is: Option<f64>) {
        self.open(PlanPage::Number(number, NumberEntry::new(is)));
    }

    /// 'Enter' on the keypad for a number.
    pub(crate) fn enter_plan_number(
        &mut self,
        number: PlanNumber,
        entry: &NumberEntry,
    ) -> Result<(), Refused> {
        match number {
            PlanNumber::Course => self.enter_course(entry),
            PlanNumber::Offset => self.enter_offset(entry),
            PlanNumber::AlongTrack(along) => self.enter_along(along, entry),
            PlanNumber::Hold(_, number) => self.enter_hold(number, entry),
        }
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
            Purpose::Stretch(side) => return self.choose_stretch_end(side, waypoint),
            Purpose::Prediction => return self.choose_arrival(waypoint),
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
