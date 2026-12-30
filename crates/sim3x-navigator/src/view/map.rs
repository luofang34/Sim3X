//! What the unit says itself of its map, and what stands on the pages behind its menu. The ground
//! and everything that lies on it is put there by those who draw it.

use sim3x_lines::{Direction, Height, Latitude, Longitude, Miles};

use crate::map::{
    MapAirways, MapItem, MapPage, MapRange, MapShows, MapTab, MapThing, MapUp, NAMED, Offered, Zoom,
};
use crate::navigator::Navigator;
use crate::plan::PointName;
use crate::scroll::Scroll;
use crate::user::Spot;
use crate::view::LINES_IN_VIEW;

use super::angle::Angle;
use super::frame::Right;
use super::system::FieldView;

/// The page with the map, or one that belongs to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MapView {
    /// It.
    Shown(MapPageView),
    /// The same with a key in each corner (fig. 8-35).
    Corners(MapPageView),
    /// Its menu, and how much is left out: from 0 to [`MapSetup::LEAST`](crate::MapSetup::LEAST).
    Menu(u8),
    /// What lies over the ground.
    Overlays(OverlaysView),
    /// A list of what can be set.
    Setup(MapSetupView),
}

/// The page with the map (fig. 8-1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapPageView {
    /// How long its scale is.
    pub range: MapRange,
    /// The map has chosen that itself.
    pub is_auto: bool,
    /// What is up on it.
    pub up: MapUp,
    /// Where it looks. None while no position is known: then there is no map.
    pub looks: Option<MapLooks>,
    /// Dead reckoning is active after a loss of GPS position in ENR or OCN (sec. 1.10).
    pub is_dead_reckoning: bool,
    /// Which things it shows.
    pub shows: MapShows,
    /// The values in its corners, row by row. None where the crew wants none.
    pub corners: [Option<FieldView>; 4],
    /// The crew has moved the map.
    pub pan: Option<PanView>,
    /// The crew changes the plan on it.
    pub edit: Option<EditView>,
}

/// What the map has besides while the crew changes the plan on it (fig. 8-43 to 8-46).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditView {
    /// The first waypoint of the changed plan and the last ones, in their order. Fewer if it has
    /// no more, and none until somebody has told.
    pub names: [Option<PointName>; NAMED],
    /// There are more between the first of them and the others.
    pub has_more: bool,
    /// The key 'Undo' does something.
    pub has_way_back: bool,
    /// The key 'Done' does something.
    pub is_changed: bool,
    /// Where the finger is that pulls something of the plan.
    pub pulled: Option<Spot>,
    /// Several waypoints, of which the crew has to choose one.
    pub offered: Option<Offered>,
}

impl EditView {
    /// What stands over the names.
    pub const TITLE: &str = "Flight Plan";
    /// The two keys.
    pub const UNDO: &str = "Undo";
    /// The one that changes the plan that is flown.
    pub const DONE: &str = "Done";
}

/// What the map has besides while the crew has moved it (fig. 8-38 to 8-40).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanView {
    /// Where the pointer is.
    pub pointer: Spot,
    /// The bearing from the aircraft to it, counted as the crew wants it.
    pub bearing: Option<Angle>,
    /// How far it is away.
    pub distance: Option<Miles>,
    /// What the uppermost key is for. None until somebody has told what lies there.
    pub key: Option<PanKey>,
    /// More things lie there, for the key 'Next'.
    pub has_next: bool,
}

/// What the uppermost key is for while the map is moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanKey {
    /// All that is known of what lies at the pointer.
    Info(MapThing),
    /// Nothing with a name lies there, so that a waypoint can be made.
    Create,
}

impl PanView {
    /// What stands over the bearing and the distance.
    pub const TITLE: &str = "Pan Mode";
    /// The key under the one for the thing at the pointer.
    pub const NEXT: &str = "Next";
    /// And the one under that.
    pub const EDIT: &str = "Graphically\nEdit FPL";
}

impl PanKey {
    /// What the key does.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Info(MapThing::Waypoint(_)) => "Waypoint Info",
            Self::Info(MapThing::Airspace(_)) => "Airspace Info",
            Self::Info(MapThing::HotSpot(_)) => "Hot Spot Info",
            Self::Create => "Create\nWaypoint",
        }
    }
}

/// Where a map looks, and the aircraft on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapLooks {
    /// The middle of the map: the aircraft, unless the crew has moved the map.
    pub centre: Spot,
    /// Where the aircraft is.
    pub at: (Latitude, Longitude),
    /// How high.
    pub height: Option<Height>,
    /// The true direction that is up. None: north.
    pub up: Option<Direction>,
    /// The true direction in which the nose points. None while nobody can say.
    pub nose: Option<Direction>,
    /// The true track, and how far the aircraft goes on it in the time for which the crew wants
    /// to see it, nautical miles. None if it does not.
    pub ahead: Option<(Direction, f64)>,
    /// How far east of the true north the magnetic one lies, degrees.
    pub variation_deg: Option<f64>,
}

impl MapPageView {
    /// What stands in place of the map while no position is known (sec. 1.10).
    pub const NO_POSITION: &str = "No GPS Position";
    /// The word over a range that the map has chosen itself (fig. 8-35).
    pub const AUTO: &str = "Auto";
    /// The words over the map while its corners are keys (fig. 8-35).
    pub const CONFIGURE: &str = "Configure User Fields";
}

/// The page 'Map Overlays'.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlaysView {
    /// The ground has the colours of its heights.
    pub topography: bool,
    /// The airways.
    pub airways: MapAirways,
    /// Relative terrain caution/warning overlay.
    pub terrain: bool,
    /// NEXRAD precipitation radar overlay.
    pub rain: bool,
    /// Traffic symbols overlay.
    pub traffic: bool,
}

/// The page 'Map Setup' (fig. 8-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapSetupView {
    /// The tab whose list is shown.
    pub tab: MapTab,
    /// Its lines in view.
    pub lines: [Option<MapSetupLine>; LINES_IN_VIEW],
}

/// A line of such a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapSetupLine {
    /// Something that can be set, with the words of what holds.
    Item(MapItem, &'static str),
    /// 'Restore Defaults'.
    Usual,
}

impl Navigator {
    pub(super) fn map_view(&self, page: MapPage) -> MapView {
        let setup = &self.memory.settings.map;
        match page {
            MapPage::Shown | MapPage::Panned(_) | MapPage::Editing(_) => {
                MapView::Shown(self.map_shown(page))
            }
            MapPage::Corners => MapView::Corners(self.map_shown(page)),
            MapPage::Menu => MapView::Menu(setup.declutter),
            MapPage::Overlays => MapView::Overlays(OverlaysView {
                topography: setup.topography,
                airways: setup.airways,
                terrain: setup.terrain,
                rain: setup.rain,
                traffic: setup.traffic,
            }),
            MapPage::Setup(tab, scroll) => MapView::Setup(self.map_setup(tab, scroll)),
        }
    }

    fn map_shown(&self, page: MapPage) -> MapPageView {
        let setup = self.memory.settings.map;
        let (pan, edit) = (self.pan_view(), self.edit_view());
        let is_plain = pan.is_none() && edit.is_none();
        let look = &self.session.map;
        MapPageView {
            range: look.range(),
            is_auto: look.has_zoomed_itself(),
            up: look.up(&setup.own),
            looks: self.map_looks(page),
            is_dead_reckoning: self.is_dead_reckoning(),
            shows: self.map_shows(),
            // The values would lie under the keys that are there while the map is moved.
            corners: setup
                .corners
                .map(|field| (!field.is_off() && is_plain).then(|| self.view_of(field))),
            pan,
            edit,
        }
    }

    fn pan_view(&self) -> Option<PanView> {
        let pan = self.pan()?;
        let pointed = self.pointed();
        Some(PanView {
            pointer: pan.pointer,
            bearing: pointed.and_then(|it| self.angle(it.bearing?)),
            distance: pointed.and_then(|it| it.distance),
            key: pointed.map(|it| it.thing.map_or(PanKey::Create, PanKey::Info)),
            has_next: pointed.is_some_and(|it| it.count > 1),
        })
    }

    fn edit_view(&self) -> Option<EditView> {
        let page = self.editing()?;
        let answer = self.inputs.in_change();
        let pulled = page.pulled().filter(|_| self.has_hold() == Some(true));
        let count = answer.map_or(0, |answer| answer.count);
        let mut names = answer
            .into_iter()
            .flat_map(|answer| answer.names)
            .take(count);
        Some(EditView {
            names: core::array::from_fn(|_| names.next()),
            has_more: count > NAMED,
            has_way_back: answer.is_some_and(|answer| answer.has_way_back),
            is_changed: answer.is_some_and(|answer| answer.is_changed),
            pulled: pulled.map(|(_, to)| to),
            offered: answer.and_then(|answer| answer.offered),
        })
    }

    fn map_looks(&self, page: MapPage) -> Option<MapLooks> {
        let position = self.map_position()?;
        let own = &self.memory.settings.map.own;
        let look = &self.session.map;
        let heading = self.true_heading();
        // The nose tells more than the track, which the wind turns: that is assumed. An aircraft
        // that has not moved yet has no track, and of some nobody tells the heading.
        let nose = heading.or(look.track());
        let hour_s = 3_600.0;
        let speed_kt = position.ground_speed.map(|speed| speed.get());
        let goes_nm = own
            .vector
            .seconds()
            .zip(speed_kt)
            .map(|(s, kt)| kt * s / hour_s);
        Some(MapLooks {
            centre: self.middle_of(page)?,
            at: (position.latitude, position.longitude),
            height: position.height,
            up: match look.up(own) {
                MapUp::North => None,
                MapUp::Track => look.track().or(nose),
                MapUp::Heading => nose,
            },
            nose,
            ahead: position
                .track
                .zip(goes_nm)
                .filter(|(_, miles)| *miles > 0.0),
            variation_deg: self.inputs.variation.deg,
        })
    }

    fn map_setup(&self, tab: MapTab, scroll: Scroll) -> MapSetupView {
        let setup = self.memory.settings.map;
        let [rows, in_view] = Self::map_rows(tab);
        let items = MapItem::of(tab).map(|item| {
            let held = item.place(setup).and_then(|place| item.words().get(place));
            MapSetupLine::Item(item, held.copied().unwrap_or_default())
        });
        let all = items.chain(core::iter::once(MapSetupLine::Usual));
        let mut lines = all.skip(scroll.first(rows, in_view));
        MapSetupView {
            tab,
            lines: core::array::from_fn(|_| lines.next()),
        }
    }

    pub(super) fn right_of_map(&self, page: MapPage) -> Right {
        match page {
            MapPage::Shown | MapPage::Panned(_) | MapPage::Editing(_) => {
                let [closer, farther] =
                    [Zoom::In, Zoom::Out].map(|zoom| self.zoomed(zoom).is_some());
                Right::Zoom { closer, farther }
            }
            MapPage::Setup(tab, scroll) => {
                let [rows, in_view] = Self::map_rows(tab);
                Right::Scroll(scroll.keys(rows, in_view))
            }
            MapPage::Menu | MapPage::Overlays | MapPage::Corners => Right::Empty,
        }
    }
}
