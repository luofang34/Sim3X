//! The page with the map, and those behind its menu.

use sim3x_lines::Refused;

use crate::choices::choices;
use crate::field::{FieldPlace, FieldTab};
use crate::navigator::Navigator;
use crate::pages::Page;
use crate::scroll::Scroll;
use crate::system::Setting;
use crate::view::LINES_IN_VIEW;

use super::setup::Held;
use super::{EditTouch, Editing, MapItem, MapRange, MapSetup, MapTab, Pan, PanTouch, Zoom};

choices!(
    /// A key of the page 'Map Overlays'. No figure has the whole page: their order is that of the
    /// diagram of the pages (fig. 8-2).
    MapOverlay {
        /// The colours of the heights.
        Topography => "TOPO",
        /// Airways.
        Airways => "Airways",
        /// The ground near the aircraft's altitude.
        Terrain => "Terrain",
        /// Rain.
        Rain => "NEXRAD",
        /// Other aircraft.
        Traffic => "Traffic",
    }
);

/// The page with the map, or one that belongs to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum MapPage {
    /// It.
    Shown,
    /// It, moved by the crew (sec. 8.2).
    Panned(Pan),
    /// It, with the plan that the crew changes on it (sec. 8.3.3).
    Editing(Editing),
    /// Its menu (fig. 8-3).
    Menu,
    /// What lies over the ground.
    Overlays,
    /// The lists of what can be set (fig. 8-11).
    Setup(MapTab, Scroll),
    /// Its corners, each a key that leads to other values (fig. 8-35).
    Corners,
}

/// A touch of those pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MapTouch {
    /// 'Menu'.
    Menu,
    /// 'In' or 'Out'.
    Zoom(Zoom),
    /// 'Map Overlays'.
    Overlays,
    /// 'Map Setup'.
    Setup,
    /// 'Change User Fields'.
    Configure,
    /// 'Restore Defaults' beside that.
    UsualCorners,
    /// The slider 'Map Detail': how much is left out, from 0 to [`MapSetup::LEAST`].
    LeaveOut(u8),
    /// A key of the page 'Map Overlays'.
    Overlay(MapOverlay),
    /// Another list on the page 'Map Setup'.
    Tab(MapTab),
    /// A line of the list.
    Item(MapItem),
    /// 'Restore Defaults' at the end of the list.
    Usual,
    /// A corner of the map, by its place, row by row.
    Corner(usize),
    /// The map itself.
    Pan(PanTouch),
    /// The map with the plan that is changed on it.
    Edit(EditTouch),
}

impl Navigator {
    pub(crate) fn touch_map(&mut self, touch: MapTouch) -> Result<(), Refused> {
        let Page::Map(shown) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        match (shown, touch) {
            (_, MapTouch::Pan(touch)) => self.touch_pan(shown, touch),
            (MapPage::Editing(page), MapTouch::Edit(touch)) => self.touch_edited(page, touch),
            (MapPage::Shown | MapPage::Panned(_) | MapPage::Editing(_), MapTouch::Menu) => {
                self.open_of_map(MapPage::Menu)
            }
            (MapPage::Shown | MapPage::Panned(_) | MapPage::Editing(_), MapTouch::Zoom(zoom)) => {
                let range = self.zoomed(zoom).ok_or(Refused::KeyInhibited)?;
                self.session.map.zoom(range);
                Ok(())
            }
            (MapPage::Shown, MapTouch::Corner(place)) => {
                let field = self.memory.settings.map.corners.get(place);
                self.work_field(*field.ok_or(Refused::KeyInhibited)?)
            }
            (MapPage::Corners, MapTouch::Corner(place)) => {
                let place = FieldPlace::Corner(place);
                if !place.is_there() {
                    return Err(Refused::KeyInhibited);
                }
                self.open_choice(Setting::Field(place, FieldTab::Data))
            }
            (MapPage::Menu, touch) => self.touch_map_menu(touch),
            (MapPage::Overlays, MapTouch::Overlay(overlay)) => self.touch_overlay(overlay),
            (MapPage::Setup(tab, _), touch) => self.touch_map_setup(tab, touch),
            _ => Err(Refused::KeyInhibited),
        }
    }

    fn open_of_map(&mut self, page: MapPage) -> Result<(), Refused> {
        self.session.pages.open(Page::Map(page));
        Ok(())
    }

    fn touch_map_menu(&mut self, touch: MapTouch) -> Result<(), Refused> {
        let setup = &mut self.memory.settings.map;
        match touch {
            MapTouch::Overlays => self.open_of_map(MapPage::Overlays),
            MapTouch::Setup => {
                self.open_of_map(MapPage::Setup(MapTab::default(), Scroll::default()))
            }
            // The corners are seen on the map, so the menu goes; that is as on the page with the
            // guidance.
            MapTouch::Configure => {
                self.session.pages.back();
                self.open_of_map(MapPage::Corners)
            }
            MapTouch::UsualCorners => {
                setup.corners = MapSetup::CORNERS;
                self.session.pages.back();
                Ok(())
            }
            MapTouch::LeaveOut(level) if level <= MapSetup::LEAST => {
                setup.declutter = level;
                Ok(())
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    fn touch_overlay(&mut self, overlay: MapOverlay) -> Result<(), Refused> {
        let setup = &mut self.memory.settings.map;
        match overlay {
            MapOverlay::Topography => setup.topography = !setup.topography,
            // That each touch leads to the next is assumed.
            MapOverlay::Airways => setup.airways = setup.airways.next(),
            MapOverlay::Terrain | MapOverlay::Rain | MapOverlay::Traffic => {
                return self.not_available();
            }
        }
        Ok(())
    }

    fn touch_map_setup(&mut self, tab: MapTab, touch: MapTouch) -> Result<(), Refused> {
        let setup = &mut self.memory.settings.map;
        match touch {
            MapTouch::Tab(MapTab::Traffic | MapTab::Weather) => self.not_available(),
            MapTouch::Tab(tab) => {
                self.session.pages.shown = Page::Map(MapPage::Setup(tab, Scroll::default()));
                Ok(())
            }
            MapTouch::Item(item) if item.tab() == tab => {
                if !item.is_built() {
                    return self.not_available();
                }
                if let Held::Switch(is_on) = item.held(setup) {
                    *is_on = !*is_on;
                    return Ok(());
                }
                self.open_choice(Setting::Map(item))
            }
            MapTouch::Usual => {
                setup.restore(tab);
                Ok(())
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// How many lines the list 'Map Setup' has, and how many are in view.
    pub(crate) fn map_rows(tab: MapTab) -> [usize; 2] {
        // 'Restore Defaults' follows them.
        [MapItem::of(tab).count().saturating_add(1), LINES_IN_VIEW]
    }

    /// The range to which a key of the map leads.
    pub(crate) fn zoomed(&self, zoom: Zoom) -> Option<MapRange> {
        self.session.map.range().turned(zoom)
    }
}
