//! The waypoints of the crew (190-01004-03 Rev. P, sec. 7.7 and 7.8).
//!
//! The unit has no store of its own for them: a name has to mean one place in the plan that the
//! display shows as well. It asks for the part of the store that a page needs, and has everything
//! that the crew enters done there.

mod coordinates;
mod draft;
mod work;

use sim3x_lines::Refused;

use crate::name::NameEntry;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::Page;
use crate::plan::{IDENT_PLACES, Place, PlanRequest, PointName};
use crate::scroll::Scroll;
use crate::text::Text;
use crate::view::LINES_IN_VIEW;

pub use coordinates::CoordinateEntry;
pub(crate) use draft::UserDraft;
pub use draft::{DraftPlace, PlaceParts, PlacedBy, Spot};

/// How many rows of the list the unit is told at a time.
pub const USER_ROWS: usize = 9;
/// Maximum length of a user waypoint comment (matches `UserPointView::comment`).
pub const COMMENT_PLACES: usize = 24;

/// Which subset of user waypoints the menu filter selects (190-01004-03 Rev. P, sec. 7.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UserFilter {
    /// Every stored user waypoint.
    #[default]
    All,
    /// User waypoints flagged as airports.
    Airports,
    /// User waypoints marked temporary.
    Temporary,
}

impl UserFilter {
    /// Advances to the next filter option.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::All => Self::Airports,
            Self::Airports => Self::Temporary,
            Self::Temporary => Self::All,
        }
    }

    /// Its label on the Filter key.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Airports => "Airports",
            Self::Temporary => "Temporary",
        }
    }
}

/// What the unit wants to know of the waypoints of the crew.
#[expect(
    clippy::large_enum_variant,
    reason = "the unit is one value that is copied whole, without a heap"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UserSearch {
    /// They in the order of their names, from the row at this place on.
    List(usize),
    /// Where one lies that the crew is making, and whether another has its name. Without a name it
    /// gets the first that is free.
    Draft(Option<PointName>, DraftPlace),
}

/// The answer to that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UserAnswer {
    /// What was asked.
    pub search: UserSearch,
    /// The name of the first and that of the last of them.
    pub ends: [PointName; 2],
    /// The rows of the list from the one that was asked for on.
    pub rows: [Option<Place>; USER_ROWS],
    /// The first name that is free.
    pub free: PointName,
    /// Another waypoint has the name that was asked for.
    pub is_taken: bool,
    /// Where the one lies that the crew is making. None if what is known of it leads nowhere.
    pub spot: Option<Spot>,
    /// The part of the world in which that is.
    pub area: Text<16>,
    /// Where it lay before the crew entered anything, told in the way that is chosen.
    pub parts: Option<PlaceParts>,
}

/// The store with the waypoints of the crew.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserStore {
    /// How many there are.
    pub count: usize,
    /// How many there can be.
    pub room: usize,
}

/// What is asked to be done with the waypoints of the crew.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UserRequest {
    /// Stores one more.
    Create(UserPoint),
    /// Makes this one of the one with that name, in the plans as well.
    Change(PointName, UserPoint),
    /// Takes the one with that name out of the store. A plan with it keeps the place.
    Delete(PointName),
    /// Takes all of them out (sec. 7.7.5).
    DeleteAll,
}

/// A waypoint of the crew.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UserPoint {
    /// Its name.
    pub name: PointName,
    /// Where it lies.
    pub place: DraftPlace,
    /// Aircraft land there.
    pub is_airport: bool,
    /// Whether it is temporary (not meant to be kept permanently).
    pub is_temporary: bool,
    /// Optional crew comment shown beneath the identifier.
    pub comment: Option<Text<COMMENT_PLACES>>,
    /// How high it lies, feet, if the crew has told that.
    pub elevation_ft: Option<f64>,
}

/// A page with the waypoints of the crew. That of one of them is
/// [`InfoPage::Point`](crate::info::InfoPage::Point).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum UserPage {
    /// All of them (fig. 7-22).
    List(Scroll),
    /// What can be done with all of them (fig. 7-23).
    Menu,
    /// The question before some are taken out.
    Asks(UserQuestion),
    /// The page on which one is made or changed (fig. 7-24).
    Draft,
    /// The keyboard for its name (fig. 7-25).
    Name(NameEntry<IDENT_PLACES>),
    /// The keyboard for its comment.
    Comment(NameEntry<COMMENT_PLACES>),
    /// A preview of the draft waypoint's computed position.
    Preview,
    /// Where it lies (fig. 7-26).
    Place,
    /// The keypad for a number.
    Number(UserNumber, NumberEntry),
    /// The keypad for its latitude and its longitude (fig. 7-28).
    Coordinates(CoordinateEntry),
}

impl UserPage {
    /// Whether 'Cancel' leads away from it, since something that was entered is lost then.
    pub(crate) const fn is_cancelled(self) -> bool {
        match self {
            Self::Asks(_) | Self::Draft => true,
            Self::Name(entry) => entry.is_changed(),
            Self::Comment(entry) => entry.is_changed(),
            Self::Number(_, entry) => entry.is_changed(),
            // Fig. 7-28 has 'Back' there.
            Self::List(_) | Self::Menu | Self::Place | Self::Preview | Self::Coordinates(_) => {
                false
            }
        }
    }
}

/// A question before waypoints are taken out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserQuestion {
    /// The one with that name (sec. 7.7.4).
    Delete(PointName),
    /// All of them. That it is asked is assumed.
    DeleteAll,
}

/// A number that the crew enters for one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserNumber {
    /// The radial of the first or of the second waypoint on which it lies.
    Radial(usize),
    /// How far it is from the first.
    Distance,
    /// How high it lies.
    Elevation,
}

impl UserNumber {
    /// The name of its key, and the title of its keypad.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Radial(_) => "Radial",
            Self::Distance => "Distance",
            Self::Elevation => "Elevation",
        }
    }
}

/// A touch of a page with the waypoints of the crew.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserTouch {
    /// 'Edit' on the page of one.
    Edit,
    /// 'Delete' there.
    Delete,
    /// 'View All' there.
    ViewAll,
    /// One in the list, by its place in view.
    Row(usize),
    /// 'Menu' of the list.
    Menu,
    /// 'Filter' in it.
    Filter,
    /// 'Delete All' in it.
    DeleteAll,
    /// 'OK' under a question.
    Accept,
    /// 'User Identifier'.
    Name,
    /// 'Airport'.
    Airport,
    /// 'Comment'.
    Comment,
    /// 'Temporary'.
    Temporary,
    /// 'Preview'.
    Preview,
    /// 'Position'.
    Place,
    /// A way to tell where it lies.
    By(PlacedBy),
    /// The first or the second waypoint from which that is told.
    From(usize),
    /// A number.
    Number(UserNumber),
    /// 'Latitude/Longitude'.
    Coordinates,
    /// The hemisphere on the keypad for them.
    Hemisphere,
    /// An arrow there.
    Cursor {
        /// It leads to the longitude.
        is_right: bool,
    },
    /// 'FRMT' there.
    Format,
    /// 'Create', or 'Save' in its place.
    Store,
}

impl Navigator {
    /// What the page that is shown wants to know of the waypoints of the crew.
    pub fn asks_user(&self) -> Option<UserSearch> {
        const BEFORE: usize = (USER_ROWS - LINES_IN_VIEW) / 2;
        if !self.is_started() {
            return None;
        }
        match self.session.pages.shown {
            Page::User(UserPage::List(scroll)) => {
                let first = scroll.first(self.user_count(), LINES_IN_VIEW);
                Some(UserSearch::List(first.saturating_sub(BEFORE)))
            }
            _ if self.makes_user() => {
                let draft = self.session.own_waypoint?;
                Some(UserSearch::Draft(draft.asked_name(), self.place_of(&draft)))
            }
            _ => None,
        }
    }

    /// Whether the crew makes or changes a waypoint of its own on the page that is shown.
    fn makes_user(&self) -> bool {
        match self.session.pages.shown {
            Page::User(page) => matches!(
                page,
                UserPage::Draft
                    | UserPage::Name(_)
                    | UserPage::Comment(_)
                    | UserPage::Preview
                    | UserPage::Place
                    | UserPage::Number(..)
                    | UserPage::Coordinates(_)
            ),
            _ => false,
        }
    }

    /// How many waypoints the crew has. None while nobody tells.
    pub(crate) fn user_count(&self) -> usize {
        self.inputs.user_store.map_or(0, |store| store.count)
    }

    /// The answer about the one that the crew makes.
    pub(crate) fn user_answer(&self) -> Option<&UserAnswer> {
        let search = self.asks_user()?;
        let answer = self.inputs.user();
        answer.filter(|answer| answer.search == search)
    }

    /// The waypoint at `line` of the list, if the unit was told it.
    pub(crate) fn user_row(&self, line: usize) -> Option<Place> {
        let answer = self.inputs.user()?;
        let UserSearch::List(from) = answer.search else {
            return None;
        };
        let nth = line.checked_sub(from)?;
        answer.rows.get(nth).copied().flatten()
    }

    fn ask_for_user(&mut self, request: UserRequest) -> Result<(), Refused> {
        self.ask_for(PlanRequest::User(request))
    }

    fn open_user(&mut self, page: UserPage) {
        self.session.pages.open(Page::User(page));
    }
}
