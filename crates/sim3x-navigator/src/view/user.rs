//! What stands on the pages with the waypoints of the crew (190-01004-03 Rev. P, sec. 7.7 and 7.8).

use sim3x_lines::{Direction, Miles};

use crate::keyboard::KeySet;
use crate::name::NameEntry;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::place::WrittenAngle;
use crate::plan::{IDENT_PLACES, PointName, Waypoint};
use crate::text::Text;
use crate::units::PositionFormat;
use crate::user::{
    COMMENT_PLACES, CoordinateEntry, PlaceParts, PlacedBy, USER_ROWS, UserAnswer, UserFilter,
    UserNumber, UserPage, UserQuestion,
};
use crate::view::LINES_IN_VIEW;
use crate::view::angle::Angle;
use crate::view::info::BesideView;
use crate::view::nearest::PlaceLine;

/// A page with the waypoints of the crew.
#[expect(
    clippy::large_enum_variant,
    reason = "the unit is one value that is copied whole, without a heap"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UserView {
    /// All of them.
    List(UserListView),
    /// What can be done with all of them, whether there is one to take out, and the active filter.
    Menu(bool, UserFilter),
    /// The question before some are taken out.
    Asks(UserQuestion),
    /// The page on which one is made or changed.
    Draft(UserDraftView),
    /// The keyboard for its name.
    Name(UserNameView),
    /// The keyboard for its comment.
    Comment(UserCommentView),
    /// A preview of the draft waypoint's computed position.
    Preview(UserDraftView),
    /// Where it lies.
    Place(UserPlaceView),
    /// The keypad for a number.
    Number(UserNumber, NumberEntry),
    /// The keypad for its latitude and its longitude.
    Coordinates(CoordinateEntry, PositionFormat),
}

impl UserView {
    /// The title of the menu.
    pub const MENU: &str = "User Waypoints Menu";
    /// The title of the page for the place.
    pub const PLACE: &str = "Set User WPT Position";
    /// The label of the field with the name.
    pub const NAME: &str = "User Waypoint Identifier";
    /// The key that chooses which of them 'Delete All' takes out, and what is chosen.
    pub const FILTER: [&str; 2] = ["Filter", "All"];
}

/// A waypoint of the crew that is there already (fig. 7-21 and 12-16).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UserPointView {
    /// It, once one was chosen.
    pub chosen: Option<Waypoint>,
    /// What stands under its name.
    pub comment: Text<24>,
    /// It is in the store, so that it can be changed and taken out.
    pub is_stored: bool,
    /// How far it is.
    pub distance: Option<Miles>,
    /// The bearing to it.
    pub bearing: Option<Angle>,
    /// Where it lies, clockwise from the way the aircraft flies.
    pub ahead: Option<Direction>,
    /// The range from which it is told, how far it is from there and on which radial.
    pub reference: Option<BesideView>,
    /// How many there are, and how many there can be. None while nobody tells.
    pub used: Option<[usize; 2]>,
}

/// The list of them (fig. 7-22).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UserListView {
    /// The names on the tab beside it, those of the first and of the last. None in an empty list.
    pub ends: Option<[PointName; 2]>,
    /// Those in view.
    pub lines: [Option<PlaceLine>; LINES_IN_VIEW],
}

impl UserListView {
    /// Its title.
    pub const TITLE: &str = "User Waypoints";
}

/// The page on which one is made or changed (fig. 7-24).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UserDraftView {
    /// One more is made. Otherwise one that is there is changed.
    pub is_new: bool,
    /// Its name.
    pub name: PointName,
    /// Aircraft land there.
    pub is_airport: bool,
    /// Whether it is temporary.
    pub is_temporary: bool,
    /// Optional crew comment.
    pub comment: Option<Text<COMMENT_PLACES>>,
    /// Where it lies.
    pub place: UserPlaceView,
    /// How high it lies, feet, if the crew has told that.
    pub elevation_ft: Option<f64>,
}

impl UserDraftView {
    /// Its title. The guide has no figure of the page on which one is changed; what stands there
    /// is assumed.
    pub const fn title(&self) -> &'static str {
        if self.is_new {
            "Create User Waypoint"
        } else {
            "Edit User Waypoint"
        }
    }
}

/// The keyboard for its name (fig. 7-25).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserNameView {
    /// The name.
    pub entry: NameEntry<IDENT_PLACES>,
    /// The keys in view.
    pub keys: KeySet,
}

/// The keyboard for its comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserCommentView {
    /// The comment text.
    pub entry: NameEntry<COMMENT_PLACES>,
    /// The keys in view.
    pub keys: KeySet,
}

/// Where it lies, as the crew tells it (fig. 7-26 to 7-30).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UserPlaceView {
    /// The way in which it is told.
    pub by: PlacedBy,
    /// The names of the waypoints from which it is told.
    pub from: [Option<PointName>; 2],
    /// The radials of those.
    pub radials: [Option<Angle>; 2],
    /// How far it is from the first.
    pub distance: Option<Miles>,
    /// Its latitude and its longitude.
    pub position: Option<[WrittenAngle; 2]>,
    /// The part of the world in which it lies.
    pub area: Text<16>,
}

impl UserPlaceView {
    /// The names of the keys with the waypoints from which it is told.
    pub const FROM: [&str; 2] = ["REF WPT", "REF WPT2"];
    /// The name of the key with its latitude and its longitude.
    pub const POSITION: &str = "Latitude/Longitude";
}

impl UserQuestion {
    /// Its words. The guide only tells that it is asked (sec. 7.7.4), so they are ours.
    pub const fn words(&self) -> &'static str {
        match self {
            Self::Delete(_) => "Delete User Waypoint",
            Self::DeleteAll => "Delete all user waypoints?",
        }
    }
}

impl Navigator {
    pub(super) fn user_point_view(&self, chosen: Option<Waypoint>) -> UserPointView {
        let facts = self.facts();
        let way = facts.map(|facts| &facts.place);
        let stored = facts.and_then(|facts| facts.user);
        let reference = stored.and_then(|stored| stored.reference);
        let store = self.inputs.user_store;
        UserPointView {
            chosen,
            comment: way.map_or(Text::EMPTY, |way| way.name),
            is_stored: chosen.is_some() && stored.is_some(),
            distance: way.and_then(|way| way.distance),
            bearing: way.and_then(|way| self.angle(way.bearing?)),
            ahead: way.and_then(|way| way.ahead),
            reference: reference.map(|from| BesideView {
                ident: from.waypoint.ident,
                kind: from.waypoint.kind,
                distance: Some(from.distance),
                bearing: self.angle_there(from.bearing, from.variation_deg),
            }),
            used: store.map(|store| [store.count, store.room]),
        }
    }

    pub(super) fn user_view(&self, page: UserPage) -> UserView {
        match page {
            UserPage::List(scroll) => {
                let first = scroll.first(self.user_count(), LINES_IN_VIEW);
                UserView::List(UserListView {
                    ends: self.user_ends(),
                    lines: core::array::from_fn(|nth| {
                        let place = self.user_row(first.saturating_add(nth))?;
                        let bearing = place.bearing.and_then(|bearing| self.angle(bearing));
                        Some(PlaceLine { place, bearing })
                    }),
                })
            }
            UserPage::Menu => UserView::Menu(self.user_count() > 0, self.session.user_filter),
            UserPage::Asks(question) => UserView::Asks(question),
            UserPage::Draft => UserView::Draft(self.user_draft_view()),
            UserPage::Name(entry) => UserView::Name(UserNameView {
                entry,
                keys: self.memory.settings.keyboard.keys(self.session.key_set),
            }),
            UserPage::Comment(entry) => UserView::Comment(UserCommentView {
                entry,
                keys: self.memory.settings.keyboard.keys(self.session.key_set),
            }),
            UserPage::Preview => UserView::Preview(self.user_draft_view()),
            UserPage::Place => UserView::Place(self.user_place_view()),
            UserPage::Number(number, entry) => UserView::Number(number, entry),
            UserPage::Coordinates(entry) => {
                UserView::Coordinates(entry, self.memory.settings.units.position)
            }
        }
    }

    fn user_ends(&self) -> Option<[PointName; 2]> {
        let answer = self.inputs.user()?;
        (self.user_count() > 0).then_some(answer.ends)
    }

    fn user_draft_view(&self) -> UserDraftView {
        let draft = self.session.own_waypoint;
        let free = || self.user_answer().map(|answer| answer.free);
        UserDraftView {
            is_new: draft.is_none_or(|draft| draft.was.is_none()),
            name: draft
                .and_then(|draft| draft.name)
                .or_else(free)
                .unwrap_or(PointName::EMPTY),
            is_airport: draft.is_some_and(|draft| draft.is_airport),
            is_temporary: draft.is_some_and(|draft| draft.is_temporary),
            comment: draft.and_then(|draft| draft.comment),
            place: self.user_place_view(),
            elevation_ft: draft.and_then(|draft| draft.elevation_ft),
        }
    }

    fn user_place_view(&self) -> UserPlaceView {
        let parts = self.place_parts().unwrap_or(PlaceParts::NONE);
        let from = self.memory.settings.units.angle;
        let spot = self
            .user_answer()
            .and_then(|answer: &UserAnswer| answer.spot);
        let by = self.session.own_waypoint.map(|draft| draft.by);
        let position = parts.spot.or(spot);
        UserPlaceView {
            by: by.unwrap_or(PlacedBy::Distance),
            from: parts.from.map(|from| from.map(|from| from.ident)),
            radials: parts
                .radials
                .map(|radial| radial.map(|direction| Angle { direction, from })),
            distance: parts.distance,
            position: position.map(|spot| self.written(spot.latitude, spot.longitude)),
            area: self.user_answer().map_or(Text::EMPTY, |answer| answer.area),
        }
    }

    /// Whether the crew can have what it has entered stored now.
    pub(super) fn can_store_user(&self) -> bool {
        self.user_answer()
            .is_some_and(|answer| answer.spot.is_some())
    }
}

const _: () = assert!(
    USER_ROWS >= LINES_IN_VIEW,
    "a page of the list is told at once"
);
