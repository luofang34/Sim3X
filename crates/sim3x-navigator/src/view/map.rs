//! What the unit says itself of its map, and what stands on the pages behind its menu. The ground
//! and everything that lies on it is put there by those who draw it.

use sim3x_lines::{Direction, Height, Latitude, Longitude};

use crate::map::{MapAirways, MapItem, MapPage, MapRange, MapShows, MapTab, MapUp, Zoom};
use crate::navigator::Navigator;
use crate::scroll::Scroll;
use crate::view::LINES_IN_VIEW;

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
    /// Which things it shows.
    pub shows: MapShows,
    /// The values in its corners, row by row. None where the crew wants none.
    pub corners: [Option<FieldView>; 4],
}

/// Where a map looks, and the aircraft in its middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapLooks {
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
            MapPage::Shown => MapView::Shown(self.map_shown()),
            MapPage::Corners => MapView::Corners(self.map_shown()),
            MapPage::Menu => MapView::Menu(setup.declutter),
            MapPage::Overlays => MapView::Overlays(OverlaysView {
                topography: setup.topography,
                airways: setup.airways,
            }),
            MapPage::Setup(tab, scroll) => MapView::Setup(self.map_setup(tab, scroll)),
        }
    }

    fn map_shown(&self) -> MapPageView {
        let setup = self.memory.settings.map;
        let look = &self.session.map;
        MapPageView {
            range: look.range(),
            is_auto: look.has_zoomed_itself(),
            up: look.up(&setup.own),
            looks: self.map_looks(),
            shows: MapShows::new(setup, look.range()),
            corners: setup
                .corners
                .map(|field| (!field.is_off()).then(|| self.view_of(field))),
        }
    }

    fn map_looks(&self) -> Option<MapLooks> {
        let position = self.position()?;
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
            MapPage::Shown => {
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
