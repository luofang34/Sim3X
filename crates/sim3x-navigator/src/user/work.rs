//! What the keys of these pages do.

use sim3x_lines::{Miles, Refused};

use crate::info::InfoPage;
use crate::name::NameEntry;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::Page;
use crate::plan::{PointName, Purpose, Waypoint, WaypointKind};
use crate::scroll::Scroll;
use crate::text::Text;
use crate::units::{DistanceUnit, PositionFormat};
use crate::view::{LINES_IN_VIEW, Notice};

use super::{
    CoordinateEntry, PlaceParts, PlacedBy, Spot, UserDraft, UserNumber, UserPage, UserPoint,
    UserQuestion, UserRequest, UserTouch,
};

/// How far from another a waypoint can be told, nautical miles, and how high it can lie, feet.
/// Both are assumed: their keys have room for so many figures.
const FARTHEST_NM: f64 = 1_000.0;
const HIGHEST_FT: f64 = 30_000.0;

impl Navigator {
    /// Opens the page for one more waypoint (sec. 7.8).
    pub(crate) fn make_user(&mut self) {
        let here = self.position().map(|report| Spot {
            latitude: report.latitude,
            longitude: report.longitude,
        });
        self.make_user_at(here);
    }

    /// The same for one that lies `there`.
    pub(crate) fn make_user_at(&mut self, there: Option<Spot>) {
        self.open_draft(UserDraft::new(there));
    }

    fn open_draft(&mut self, draft: UserDraft) {
        self.session.own_waypoint = Some(draft);
        self.open_user(UserPage::Draft);
    }

    pub(crate) fn touch_user(&mut self, touch: UserTouch) -> Result<(), Refused> {
        match self.session.pages.shown {
            Page::Info(InfoPage::Point(WaypointKind::User, _)) => self.work_one(touch),
            Page::User(UserPage::List(scroll)) => self.work_all(scroll, touch),
            Page::User(UserPage::Menu) => match touch {
                UserTouch::Filter => {
                    self.session.user_filter = self.session.user_filter.next();
                    Ok(())
                }
                UserTouch::DeleteAll if self.user_count() > 0 => {
                    self.open_user(UserPage::Asks(UserQuestion::DeleteAll));
                    Ok(())
                }
                _ => Err(Refused::KeyInhibited),
            },
            Page::User(UserPage::Asks(question)) if touch == UserTouch::Accept => {
                self.take_out(question)
            }
            Page::User(UserPage::Draft) => self.work_draft(touch),
            Page::User(UserPage::Place) => self.work_place(touch),
            Page::User(UserPage::Coordinates(entry)) => self.work_coordinates(entry, touch),
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// The keys of the page of a waypoint that is in the store. The display can have taken it out
    /// meanwhile.
    fn work_one(&mut self, touch: UserTouch) -> Result<(), Refused> {
        if touch == UserTouch::ViewAll {
            self.open_user(UserPage::List(Scroll::default()));
            return Ok(());
        }
        let facts = self.facts().ok_or(Refused::KeyInhibited)?;
        let (one, stored) = (facts.place.waypoint, facts.user);
        let stored = stored.ok_or(Refused::KeyInhibited)?;
        match touch {
            UserTouch::Edit => {
                self.open_draft(UserDraft {
                    is_airport: stored.is_airport,
                    elevation_ft: stored.elevation_ft,
                    ..UserDraft::of(one)
                });
                Ok(())
            }
            UserTouch::Delete => {
                self.open_user(UserPage::Asks(UserQuestion::Delete(one.ident)));
                Ok(())
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    fn work_all(&mut self, scroll: Scroll, touch: UserTouch) -> Result<(), Refused> {
        match touch {
            UserTouch::Menu => {
                self.open_user(UserPage::Menu);
                Ok(())
            }
            UserTouch::Row(line) => {
                let first = scroll.first(self.user_count(), LINES_IN_VIEW);
                let row = self.user_row(first.saturating_add(line));
                let row = row.filter(|_| line < LINES_IN_VIEW);
                self.choose_info(row.ok_or(Refused::KeyInhibited)?.waypoint)
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// Shows the page of one without one, or the list without any.
    fn take_out(&mut self, question: UserQuestion) -> Result<(), Refused> {
        self.ask_for_user(match question {
            UserQuestion::Delete(name) => UserRequest::Delete(name),
            UserQuestion::DeleteAll => UserRequest::DeleteAll,
        })?;
        self.session.pages.back();
        if question == UserQuestion::DeleteAll {
            self.session.pages.back();
        } else if let Page::Info(InfoPage::Point(_, chosen)) = &mut self.session.pages.shown {
            *chosen = None;
        }
        Ok(())
    }

    fn draft_mut(&mut self) -> Result<&mut UserDraft, Refused> {
        self.session
            .own_waypoint
            .as_mut()
            .ok_or(Refused::KeyInhibited)
    }

    fn work_draft(&mut self, touch: UserTouch) -> Result<(), Refused> {
        match touch {
            UserTouch::Name => {
                let name = self.draft_mut()?.name;
                let name = name.or(self.user_answer().map(|answer| answer.free));
                // One from the display can be longer than the keyboard has places.
                let name = name.and_then(|name| Text::new(name.as_str()).ok());
                self.session.key_set = 0;
                let entry = NameEntry::new(name.unwrap_or(Text::EMPTY));
                self.open_user(UserPage::Name(entry));
                Ok(())
            }
            UserTouch::Airport => {
                let draft = self.draft_mut()?;
                draft.is_airport = !draft.is_airport;
                Ok(())
            }
            UserTouch::Comment => {
                let current = self.draft_mut()?.comment.unwrap_or(Text::EMPTY);
                self.session.key_set = 0;
                self.open_user(UserPage::Comment(NameEntry::new(current)));
                Ok(())
            }
            UserTouch::Temporary => {
                let draft = self.draft_mut()?;
                draft.is_temporary = !draft.is_temporary;
                Ok(())
            }
            UserTouch::Preview => {
                if self
                    .user_answer()
                    .is_some_and(|answer| answer.spot.is_some())
                {
                    self.open_user(UserPage::Preview);
                    Ok(())
                } else {
                    Err(Refused::KeyInhibited)
                }
            }
            UserTouch::Place => {
                self.open_user(UserPage::Place);
                Ok(())
            }
            UserTouch::Number(UserNumber::Elevation) => {
                let draft = *self.draft_mut()?;
                if !draft.is_airport {
                    return Err(Refused::KeyInhibited);
                }
                let height = draft.elevation_ft.map(|feet| feet * self.foot());
                self.open_number_of_user(UserNumber::Elevation, height);
                Ok(())
            }
            UserTouch::Store => self.store_user(),
            _ => Err(Refused::KeyInhibited),
        }
    }

    fn open_number_of_user(&mut self, number: UserNumber, is: Option<f64>) {
        let entry = NumberEntry::new(is, self.figures_of_user(number));
        self.open_user(UserPage::Number(number, entry));
    }

    /// How many figures it has at most, before the point and after it (fig. 7-26). Those of a
    /// height, and of the farthest distance in units that are shorter than a nautical mile, are
    /// assumed.
    const fn figures_of_user(&self, number: UserNumber) -> [u32; 2] {
        match (number, self.memory.settings.units.distance) {
            (UserNumber::Radial(_), _) | (UserNumber::Distance, DistanceUnit::Nautical) => [3, 1],
            (UserNumber::Distance, _) => [4, 1],
            (UserNumber::Elevation, _) => [5, 0],
        }
    }

    /// 'Create' or 'Save'. The page of the waypoint is shown then; that is assumed.
    fn store_user(&mut self) -> Result<(), Refused> {
        let draft = *self.draft_mut()?;
        let answer = self.user_answer().ok_or(Refused::KeyInhibited)?;
        let is_taken = answer.is_taken;
        let name = draft.name.unwrap_or(answer.free);
        let spot = answer.spot.ok_or(Refused::KeyInhibited)?;
        if is_taken {
            return self.say(Notice::NameTaken);
        }
        let store = self.inputs.user_store;
        let is_full = store.is_some_and(|store| store.count >= store.room);
        if draft.was.is_none() && is_full {
            return self.say(Notice::UserListFull);
        }
        let point = UserPoint {
            name,
            place: self.place_of(&draft),
            is_airport: draft.is_airport,
            is_temporary: draft.is_temporary,
            comment: draft.comment,
            elevation_ft: draft.elevation_ft,
        };
        self.ask_for_user(match draft.was {
            Some(was) => UserRequest::Change(was.ident, point),
            None => UserRequest::Create(point),
        })?;
        self.session.pages.back();
        let made = Some(Waypoint {
            ident: name,
            kind: WaypointKind::User,
            latitude: spot.latitude,
            longitude: spot.longitude,
        });
        match &mut self.session.pages.shown {
            Page::Info(InfoPage::Point(WaypointKind::User, chosen)) => *chosen = made,
            _ => {
                let page = InfoPage::Point(WaypointKind::User, made);
                self.session.pages.open(Page::Info(page));
            }
        }
        Ok(())
    }

    /// Says why a key does nothing.
    fn say(&mut self, notice: Notice) -> Result<(), Refused> {
        self.session.notice = Some(notice);
        Err(Refused::KeyInhibited)
    }

    fn work_place(&mut self, touch: UserTouch) -> Result<(), Refused> {
        let draft = *self.draft_mut()?;
        if let UserTouch::By(by) = touch {
            return self.tell_by(draft, by);
        }
        let parts = self.place_parts().ok_or(Refused::KeyInhibited)?;
        let nth_of = |nth: usize| match draft.by {
            PlacedBy::Radials => nth < 2,
            PlacedBy::Distance => nth == 0,
            PlacedBy::Spot => false,
        };
        match touch {
            UserTouch::From(nth) if nth_of(nth) => {
                // On the page of the keypad nobody tells what is not entered.
                self.draft_mut()?.entered = Some(parts);
                self.open_ident(Purpose::Reference(nth))
            }
            UserTouch::Number(number @ UserNumber::Radial(nth)) if nth_of(nth) => {
                let radial = parts.radials.get(nth).copied().flatten();
                self.open_number_of_user(number, radial.map(sim3x_lines::Direction::get));
                Ok(())
            }
            UserTouch::Number(UserNumber::Distance) if draft.by == PlacedBy::Distance => {
                let distance = parts.distance.map(|miles| miles.get() * self.mile());
                self.open_number_of_user(UserNumber::Distance, distance);
                Ok(())
            }
            UserTouch::Coordinates if draft.by == PlacedBy::Spot => {
                let format = self.memory.settings.units.position;
                let entry = CoordinateEntry::new(parts.spot, format);
                self.open_user(UserPage::Coordinates(entry));
                Ok(())
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// The same place told in another way. What was entered and leads nowhere is lost with that;
    /// it is assumed.
    fn tell_by(&mut self, draft: UserDraft, by: PlacedBy) -> Result<(), Refused> {
        if by == draft.by {
            return Ok(());
        }
        let spot = self.user_answer().ok_or(Refused::KeyInhibited)?.spot;
        self.session.own_waypoint = Some(UserDraft {
            by,
            before: spot.or(draft.before),
            entered: None,
            ..draft
        });
        Ok(())
    }

    fn work_coordinates(
        &mut self,
        mut entry: CoordinateEntry,
        touch: UserTouch,
    ) -> Result<(), Refused> {
        match touch {
            UserTouch::Hemisphere => entry.turn(),
            UserTouch::Cursor { is_right } => entry.go_to(is_right),
            UserTouch::Format => {
                // That the key leads from one format to the next is assumed, and that it is the
                // setting of the whole unit.
                let position = &mut self.memory.settings.units.position;
                *position = match position {
                    PositionFormat::Minutes => PositionFormat::Seconds,
                    PositionFormat::Seconds => PositionFormat::Degrees,
                    _ => PositionFormat::Minutes,
                };
                entry = entry.written_as(*position);
            }
            _ => return Err(Refused::KeyInhibited),
        }
        self.session.pages.shown = Page::User(UserPage::Coordinates(entry));
        Ok(())
    }

    /// 'Enter' on a keypad for one of its values.
    pub(crate) fn enter_user(&mut self, page: UserPage) -> Result<(), Refused> {
        match page {
            UserPage::Name(entry) => {
                let name = PointName::new(entry.text().as_str()).ok();
                let name = name.filter(|name| !name.is_empty());
                self.draft_mut()?.name = Some(name.ok_or(Refused::KeyInhibited)?);
            }
            UserPage::Comment(entry) => {
                let text = entry.text();
                self.draft_mut()?.comment = (!text.as_str().trim().is_empty()).then_some(text);
            }
            UserPage::Number(number, entry) => self.take_number(number, &entry)?,
            UserPage::Coordinates(entry) => {
                let Some(spot) = entry.spot() else {
                    self.refuse_request();
                    return Err(Refused::ValueOutOfRange);
                };
                self.set_part(|parts| parts.spot = Some(spot))?;
            }
            _ => return Err(Refused::KeyInhibited),
        }
        self.session.pages.back();
        Ok(())
    }

    fn take_number(&mut self, number: UserNumber, entry: &NumberEntry) -> Result<(), Refused> {
        let value = entry.value().ok_or(Refused::KeyInhibited)?;
        match number {
            UserNumber::Radial(nth) => {
                let radial = self.entered_course(entry)?;
                self.set_part(|parts| {
                    if let Some(kept) = parts.radials.get_mut(nth) {
                        *kept = Some(radial);
                    }
                })
            }
            UserNumber::Distance if value / self.mile() < FARTHEST_NM => {
                let distance = Miles::new(value / self.mile())?;
                self.set_part(|parts| parts.distance = Some(distance))
            }
            UserNumber::Elevation if value / self.foot() < HIGHEST_FT => {
                let feet = value / self.foot();
                self.draft_mut()?.elevation_ft = Some(feet);
                Ok(())
            }
            UserNumber::Distance | UserNumber::Elevation => Err(Refused::ValueOutOfRange),
        }
    }

    fn set_part(&mut self, change: impl FnOnce(&mut PlaceParts)) -> Result<(), Refused> {
        let mut parts = self.place_parts().ok_or(Refused::KeyInhibited)?;
        change(&mut parts);
        let draft = self.draft_mut()?;
        draft.entered = Some(parts);
        // A height is that of the place where it was told.
        draft.elevation_ft = None;
        Ok(())
    }

    /// `waypoint` is the one from which the place is told.
    pub(crate) fn choose_reference(
        &mut self,
        nth: usize,
        waypoint: Waypoint,
    ) -> Result<(), Refused> {
        while self.session.pages.back() {
            if self.session.pages.shown == Page::User(UserPage::Place) {
                return self.set_part(|parts| {
                    if let Some(from) = parts.from.get_mut(nth) {
                        *from = Some(waypoint);
                    }
                });
            }
        }
        Err(Refused::KeyInhibited)
    }
}
