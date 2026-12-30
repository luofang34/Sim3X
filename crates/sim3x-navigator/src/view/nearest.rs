//! What stands on the pages with what is nearest (190-01004-03 Rev. P, sec. 12).

use crate::home::{COLUMNS, ROWS_IN_VIEW};
use crate::navigator::Navigator;
use crate::nearest::{NearestKey, NearestList, NearestPage};
use crate::plan::{Place, WaypointKind};
use crate::scroll::Scroll;
use crate::stations::Filter;
use crate::view::LINES_IN_VIEW;
use crate::view::airspace::AirspacesView;
use crate::view::angle::Angle;
use crate::view::find::EntryLine;

/// A page with what is nearest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NearestView {
    /// The keys in view of the page that leads to the lists (fig. 12-1), row by row.
    Menu([[Option<NearestKey>; COLUMNS]; ROWS_IN_VIEW]),
    /// Waypoints.
    Waypoints(NearestWaypoints),
    /// Centres or flight service stations.
    Stations(NearestStations),
    /// Airspaces.
    Airspaces(AirspacesView),
}

impl NearestView {
    /// The title of the page that leads to the lists.
    pub const MENU: &str = "Nearest";
    /// What stands over the way to the entries of a list.
    pub const WAY: &str = "DIS / BRG";
    /// What stands over their frequencies.
    pub const FREQUENCY: &str = "Frequency";
}

/// A list of the nearest waypoints.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearestWaypoints {
    /// What it has.
    pub list: NearestList,
    /// Those in view. Without a position there are none.
    pub lines: [Option<PlaceLine>; LINES_IN_VIEW],
}

impl NearestWaypoints {
    /// Its title.
    pub const fn title(&self) -> &'static str {
        match self.list {
            NearestList::Kind(WaypointKind::Airport) => "Nearest Airport",
            NearestList::Kind(WaypointKind::Intersection) => "Nearest Intersection",
            NearestList::Kind(WaypointKind::Vor) => "Nearest VOR",
            NearestList::Kind(WaypointKind::Visual) => "Nearest VRP",
            NearestList::Kind(WaypointKind::Ndb) => "Nearest NDB",
            NearestList::Kind(WaypointKind::User) => "Nearest User WPT",
            NearestList::Heliports => "Nearest Heliport",
            NearestList::Weather => "Nearest Weather",
        }
    }

    /// What stands over that which it tells besides the way.
    pub const fn told(&self) -> &'static str {
        match self.list {
            NearestList::Kind(WaypointKind::Airport) | NearestList::Heliports => "APPR / RWY",
            NearestList::Kind(WaypointKind::Vor | WaypointKind::Ndb) | NearestList::Weather => {
                NearestView::FREQUENCY
            }
            NearestList::Kind(_) => "",
        }
    }
}

/// A waypoint in that list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaceLine {
    /// It.
    pub place: Place,
    /// The bearing to it, counted as the crew wants it.
    pub bearing: Option<Angle>,
}

impl PlaceLine {
    /// What stands under its identifier: where it is if it has no name of its own (fig. 12-5).
    pub fn name(&self) -> &str {
        match self.place.waypoint.kind {
            WaypointKind::Intersection => self.place.region.as_str(),
            _ => self.place.name.as_str(),
        }
    }
}

/// The list of the nearest centres or flight service stations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearestStations {
    /// Which it has.
    pub filter: Filter,
    /// Those in view. Without a position there are none.
    pub lines: [Option<EntryLine>; LINES_IN_VIEW],
}

impl NearestStations {
    /// Its title.
    pub const fn title(&self) -> &'static str {
        match self.filter {
            Filter::Centres => "Nearest ARTCC",
            Filter::FlightServices => "Nearest FSS",
            Filter::ComAirports | Filter::NavAirports => "Nearest Airport",
            Filter::Ranges => "Nearest VOR",
        }
    }
}

impl Navigator {
    /// The waypoints in view of those that were found.
    pub(super) fn place_lines(&self, scroll: Scroll) -> [Option<PlaceLine>; LINES_IN_VIEW] {
        let mut places = self.places_from(scroll);
        let mut line = |_| {
            let place = places.next()?;
            let bearing = place.bearing.and_then(|bearing| self.angle(bearing));
            Some(PlaceLine { place, bearing })
        };
        core::array::from_fn(&mut line)
    }

    pub(super) fn nearest_view(&self, page: NearestPage) -> NearestView {
        match page {
            NearestPage::Menu(scroll) => {
                let rows = NearestKey::ALL.len().div_ceil(COLUMNS);
                let first = scroll.first(rows, ROWS_IN_VIEW);
                let mut keys = NearestKey::ALL.into_iter().skip(first * COLUMNS);
                let mut row = |_| core::array::from_fn(|_| keys.next());
                NearestView::Menu(core::array::from_fn(&mut row))
            }
            NearestPage::Waypoints(list, scroll) => {
                let lines = self.place_lines(scroll);
                NearestView::Waypoints(NearestWaypoints { list, lines })
            }
            NearestPage::Stations(filter, _) => NearestView::Stations(NearestStations {
                filter,
                lines: self.entry_lines(),
            }),
            NearestPage::Airspaces(scroll) => NearestView::Airspaces(self.airspaces_view(scroll)),
        }
    }
}
