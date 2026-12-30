//! A waypoint of the crew while it is made or changed.

use sim3x_lines::{Direction, Latitude, Longitude, Miles};

use crate::choices::choices;
use crate::navigator::Navigator;
use crate::plan::{PointName, Waypoint};
use crate::text::Text;
use crate::user::COMMENT_PLACES;

/// A place on the earth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// How far to the north it lies.
    pub latitude: Latitude,
    /// How far to the east.
    pub longitude: Longitude,
}

choices!(
    /// How the crew tells where a waypoint lies (fig. 7-26).
    PlacedBy {
        /// Where a radial of one waypoint meets one of another.
        Radials => "Radial/\nRadial",
        /// On a radial of a waypoint, so far from it.
        Distance => "Radial/\nDistance",
        /// By its latitude and its longitude.
        Spot => "LAT\nLON",
    }
);

/// What the crew has told of the place of a waypoint, in one of these ways. What it has not told
/// yet is none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaceParts {
    /// The waypoints from which it is told.
    pub from: [Option<Waypoint>; 2],
    /// The radials of those, counted as the crew wants its angles.
    pub radials: [Option<Direction>; 2],
    /// How far it is from the first of them.
    pub distance: Option<Miles>,
    /// The place itself.
    pub spot: Option<Spot>,
}

impl PlaceParts {
    /// Nothing is told.
    pub const NONE: Self = Self {
        from: [None; 2],
        radials: [None; 2],
        distance: None,
        spot: None,
    };
}

/// Where a waypoint lies that the crew is making. Whoever has the databases works out what that is
/// on the earth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DraftPlace {
    /// The way in which it is told.
    pub by: PlacedBy,
    /// Where it lay before the crew entered anything.
    pub before: Option<Spot>,
    /// What the crew has entered since. It counts instead of that then.
    pub entered: Option<PlaceParts>,
    /// How far to the east of the true north the one lies from which the crew counts the radials,
    /// degrees. None if that is the north of the compass where they begin.
    pub north_deg: Option<f64>,
}

/// It on its page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct UserDraft {
    /// The one that is changed. None if one more is made.
    pub(crate) was: Option<Waypoint>,
    /// Its name, once the crew has given it one.
    pub(crate) name: Option<PointName>,
    pub(crate) is_airport: bool,
    pub(crate) is_temporary: bool,
    pub(crate) comment: Option<Text<COMMENT_PLACES>>,
    pub(crate) elevation_ft: Option<f64>,
    pub(crate) by: PlacedBy,
    pub(crate) before: Option<Spot>,
    pub(crate) entered: Option<PlaceParts>,
}

impl UserDraft {
    /// One more, which lies at `here` until the crew tells something else. That is assumed, and
    /// that the crew finds it told by a radial and a distance is what fig. 7-24 has.
    pub(super) const fn new(here: Option<Spot>) -> Self {
        Self {
            was: None,
            name: None,
            is_airport: false,
            is_temporary: false,
            comment: None,
            elevation_ft: None,
            by: PlacedBy::Distance,
            before: here,
            entered: None,
        }
    }

    /// The one that is there as `was`.
    pub(super) const fn of(was: Waypoint) -> Self {
        Self {
            was: Some(was),
            name: Some(was.ident),
            ..Self::new(Some(Spot {
                latitude: was.latitude,
                longitude: was.longitude,
            }))
        }
    }

    /// The name of which it has to be known whether another has it. Its own is none of those.
    pub(super) fn asked_name(&self) -> Option<PointName> {
        self.name
            .filter(|name| self.was.is_none_or(|was| was.ident != *name))
    }
}

impl Navigator {
    pub(super) fn place_of(&self, draft: &UserDraft) -> DraftPlace {
        DraftPlace {
            by: draft.by,
            before: draft.before,
            entered: draft.entered,
            north_deg: self.north_elsewhere(),
        }
    }

    /// The parts of the place as they stand on the page: what was entered, or what was there
    /// before. None until somebody has told that.
    pub(crate) fn place_parts(&self) -> Option<PlaceParts> {
        let entered = self.session.own_waypoint.and_then(|draft| draft.entered);
        entered.or_else(|| self.user_answer()?.parts)
    }
}
