//! The map moved away from the aircraft, and what lies at the pointer on it (190-01004-03 Rev. P,
//! sec. 5.5, 8.2 and 8.3).

use sim3x_lines::{Direction, Miles, Refused};

use crate::info::InfoPage;
use crate::navigator::Navigator;
use crate::nearest::AirspaceSector;
use crate::pages::Page;
use crate::plan::{PointName, Waypoint, WaypointKind};
use crate::text::Text;
use crate::user::Spot;

use super::{Editing, MapPage, MapShows};

/// How far from the pointer something may lie to be found, as a part of the scale. Assumed: about
/// as far as the pointer itself reaches.
const FOUND_WITHIN: f64 = 0.4;
/// How far the map reaches from its middle to its sides, as so many of its scales.
const REACH: f64 = 4.5;

/// The name of a place on the ground of an airport where pilots go wrong.
pub type HotSpotName = Text<16>;

/// What the map wants to know of a database: what lies around its middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapSight {
    /// Its middle.
    pub centre: Spot,
    /// How far it reaches from there to its sides, nautical miles.
    pub reach_nm: f64,
    /// What it shows.
    pub shows: MapShows,
}

/// Where the crew has moved the map, and what it looks at there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pan {
    /// The middle of the map.
    pub(crate) centre: Spot,
    pub(crate) pointer: Spot,
    /// Which of the things at the pointer it is. Each touch of 'Next' counts on.
    nth: usize,
}

/// What the unit wants to know of the place at its pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointing {
    /// That place.
    pub at: Spot,
    /// How far from it something may lie, nautical miles.
    pub within_nm: f64,
    /// Which of the things there, the nearest first.
    pub nth: usize,
    /// What the map shows. Nothing else can be pointed at.
    pub shows: MapShows,
}

/// Something at the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MapThing {
    /// A waypoint.
    Waypoint(Waypoint),
    /// An airspace.
    Airspace(AirspaceSector),
    /// A place on the ground of an airport where pilots go wrong, by its name. What they are told
    /// of it stands on the map (fig. 8-50).
    HotSpot(HotSpotName),
}

/// The answer to that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointed {
    /// What was asked.
    pub asked: Pointing,
    /// How many things are there.
    pub count: usize,
    /// The one that was asked for. None if nothing is there that has a name.
    pub thing: Option<MapThing>,
    /// How far the place is from the aircraft.
    pub distance: Option<Miles>,
    /// The true bearing to it.
    pub bearing: Option<Direction>,
}

impl Waypoint {
    /// What a place on the map is called that has no name, once the aircraft flies direct to it
    /// (sec. 5.5).
    pub const ON_MAP: &str = "MAPWPT";
}

/// A touch of the map beneath its keys, or of a key that stands there meanwhile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanTouch {
    /// This place on the map: the pointer goes there.
    Point(Spot),
    /// The finger has moved the map, so that this is its middle now. The pointer is there too.
    Move(Spot),
    /// The key for the thing at the pointer, or 'Create Waypoint' where there is none.
    Thing,
    /// 'Next'.
    Next,
    /// 'Graphically Edit FPL'.
    EditPlan,
}

impl Navigator {
    /// Where the map looks and what it shows, while one is on the screen: someone has to know what
    /// lies there.
    pub fn map_sight(&self) -> Option<MapSight> {
        let Page::Map(
            page @ (MapPage::Shown | MapPage::Corners | MapPage::Panned(_) | MapPage::Editing(_)),
        ) = self.shown()
        else {
            return None;
        };
        self.is_on().then_some(())?;
        let range = self.session.map.range();
        Some(MapSight {
            centre: self.middle_of(page)?,
            reach_nm: range.nautical_miles() * REACH,
            shows: self.map_shows(),
        })
    }

    /// The middle of the map on `page`. None while nobody knows where the aircraft is: then there
    /// is no map, also where the crew has moved it, which is assumed.
    pub(crate) fn middle_of(&self, page: MapPage) -> Option<Spot> {
        let report = self.map_position()?;
        Some(match page {
            MapPage::Panned(pan) => pan.centre,
            MapPage::Editing(page) => page.centre,
            _ => Spot {
                latitude: report.latitude,
                longitude: report.longitude,
            },
        })
    }

    pub(crate) fn map_shows(&self) -> MapShows {
        MapShows::new(self.memory.settings.map, self.session.map.range())
    }

    /// How the crew has moved the map that is shown.
    pub(crate) const fn pan(&self) -> Option<Pan> {
        match self.session.pages.shown {
            Page::Map(MapPage::Panned(pan)) => Some(pan),
            _ => None,
        }
    }

    /// What the unit wants to know of the place at its pointer, while it has one.
    pub fn asks_pointed(&self) -> Option<Pointing> {
        let pan = self.pan().filter(|_| self.is_started())?;
        Some(self.pointing(pan.pointer, pan.nth))
    }

    /// A question for what lies at that place on the map.
    pub(super) fn pointing(&self, at: Spot, nth: usize) -> Pointing {
        Pointing {
            at,
            within_nm: self.session.map.range().nautical_miles() * FOUND_WITHIN,
            nth,
            shows: self.map_shows(),
        }
    }

    pub(crate) fn pointed(&self) -> Option<&Pointed> {
        let asked = self.asks_pointed()?;
        let answer = self.inputs.pointed();
        answer.filter(|answer| answer.asked == asked)
    }

    /// The waypoint at the pointer. A place without one gets a name of its own.
    pub(crate) fn pointed_waypoint(&self) -> Option<Waypoint> {
        let pan = self.pan()?;
        match self.pointed()?.thing {
            Some(MapThing::Waypoint(waypoint)) => Some(waypoint),
            // A name of an area is none of a place.
            Some(MapThing::Airspace(_) | MapThing::HotSpot(_)) | None => Some(Waypoint {
                ident: PointName::new(Waypoint::ON_MAP).ok()?,
                kind: WaypointKind::User,
                latitude: pan.pointer.latitude,
                longitude: pan.pointer.longitude,
            }),
        }
    }

    pub(super) fn touch_pan(&mut self, page: MapPage, touch: PanTouch) -> Result<(), Refused> {
        match (page, touch) {
            // On this page the first touch begins it.
            (MapPage::Shown, PanTouch::Point(_) | PanTouch::Move(_)) => {
                let centre = self.middle_of(page).ok_or(Refused::KeyInhibited)?;
                let pan = moved(centre, touch).ok_or(Refused::KeyInhibited)?;
                self.session.pages.open(Page::Map(MapPage::Panned(pan)));
                Ok(())
            }
            (MapPage::Panned(pan), PanTouch::Point(_) | PanTouch::Move(_)) => {
                let pan = moved(pan.centre, touch).ok_or(Refused::KeyInhibited)?;
                self.session.pages.shown = Page::Map(MapPage::Panned(pan));
                Ok(())
            }
            (MapPage::Panned(pan), PanTouch::Next) => {
                let count = self.pointed().map_or(0, |pointed| pointed.count);
                if count < 2 {
                    return Err(Refused::KeyInhibited);
                }
                let nth = pan.nth.saturating_add(1) % count;
                self.session.pages.shown = Page::Map(MapPage::Panned(Pan { nth, ..pan }));
                Ok(())
            }
            (MapPage::Panned(pan), PanTouch::Thing) => {
                match self.pointed().ok_or(Refused::KeyInhibited)?.thing {
                    Some(MapThing::Waypoint(waypoint)) => self.show_info(waypoint),
                    Some(MapThing::Airspace(sector)) => {
                        let page = Page::Info(InfoPage::Airspace(sector));
                        self.session.pages.open(page);
                        Ok(())
                    }
                    // All that is known of it is on the map already.
                    Some(MapThing::HotSpot(_)) => Err(Refused::KeyInhibited),
                    None => {
                        self.make_user_at(Some(pan.pointer));
                        Ok(())
                    }
                }
            }
            (MapPage::Panned(pan), PanTouch::EditPlan) => {
                self.session.pages.shown = Page::Map(MapPage::Editing(Editing::after(pan)));
                Ok(())
            }
            _ => Err(Refused::KeyInhibited),
        }
    }
}

/// The map after that `touch`, whose middle is `centre`.
const fn moved(centre: Spot, touch: PanTouch) -> Option<Pan> {
    let (centre, pointer) = match touch {
        PanTouch::Point(at) => (centre, at),
        PanTouch::Move(to) => (to, to),
        _ => return None,
    };
    Some(Pan {
        centre,
        pointer,
        nth: 0,
    })
}
