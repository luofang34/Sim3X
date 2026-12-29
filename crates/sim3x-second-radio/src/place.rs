//! Where the crew is: what the double knob works on, and which page is open.

use crate::lines::Sheet;
use crate::memory::{Function, VorInfo};
use crate::setup::Setup;

/// What the double knob works on while no page is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Focus {
    /// The standby for speech, at first and whenever nothing else is (RKN-026).
    #[default]
    Com,
    /// The needle's course or the timer, whichever was chosen for the screen.
    Function,
    /// The standby for navigation.
    Nav,
    /// The volume of the receiver for navigation.
    NavVolume,
}

impl Focus {
    /// The band of the radio that is in use with it: the transfer key, the monitor key and
    /// the search are for that one.
    pub const fn band(self) -> Band {
        match self {
            Self::Com | Self::Function => Band::Com,
            Self::Nav | Self::NavVolume => Band::Nav,
        }
    }
}

/// One of the two radios in the unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    /// Speech.
    Com,
    /// Navigation.
    Nav,
}

/// A tab of the menu, from above.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    /// What the screen shows.
    #[default]
    Display,
    /// How the unit works.
    Setup,
    /// What the unit tells of itself.
    System,
}

impl Tab {
    const ALL: [Self; 3] = [Self::Display, Self::Setup, Self::System];

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Display => "Display",
            Self::Setup => "Setup",
            Self::System => "System",
        }
    }

    /// The things to select on it, in the order the inner knob goes through them. What hangs on
    /// something that is not in the unit or not joined to it is not offered.
    pub const fn items(self, setup: &Setup) -> &'static [MenuItem] {
        const STANDBY: MenuItem = MenuItem::Function(Function::Standby);
        const CDI: MenuItem = MenuItem::Function(Function::Cdi);
        const TIMER: MenuItem = MenuItem::Function(Function::Timer);
        const OFF: MenuItem = MenuItem::VorInfo(VorInfo::Off);
        const TO: MenuItem = MenuItem::VorInfo(VorInfo::To);
        const FROM: MenuItem = MenuItem::VorInfo(VorInfo::From);
        match self {
            Self::Display if setup.has_cdi => &[OFF, TO, FROM, STANDBY, CDI, TIMER],
            Self::Display => &[OFF, TO, FROM, STANDBY, TIMER],
            Self::Setup if setup.has_shortcuts => &[
                MenuItem::ComSettings,
                MenuItem::Sheet(Sheet::SoftKeys),
                MenuItem::Sheet(Sheet::Units),
            ],
            Self::Setup => &[MenuItem::ComSettings, MenuItem::Sheet(Sheet::Units)],
            Self::System => &[
                MenuItem::Messages,
                MenuItem::Sheet(Sheet::Backlight),
                MenuItem::Sheet(Sheet::Database),
                MenuItem::Sheet(Sheet::SystemInfo),
                MenuItem::Sheet(Sheet::ComStatus),
            ],
        }
    }
}

/// Something to select in the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    /// What stands beside the active frequency for navigation.
    VorInfo(VorInfo),
    /// What stands below it.
    Function(Function),
    /// Opens the settings of the radio for speech.
    ComSettings,
    /// Opens the list of messages.
    Messages,
    /// Opens a page of lines.
    Sheet(Sheet),
}

impl MenuItem {
    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VorInfo(VorInfo::Off) => "Off",
            Self::VorInfo(VorInfo::To) => "To",
            Self::VorInfo(VorInfo::From) => "From",
            Self::Function(Function::Standby) => "Freq",
            Self::Function(Function::Cdi) => "CDI",
            Self::Function(Function::Timer) => "TMR",
            Self::ComSettings => "COM Settings",
            Self::Messages => "Messages",
            Self::Sheet(sheet) => sheet.as_str(),
        }
    }
}

/// The page that is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// None: the frequencies of both radios stand on the screen.
    Home,
    /// The menu.
    Menu {
        /// Its tab.
        tab: Tab,
        /// The marked place on that tab, counted from zero.
        place: usize,
    },
    /// The settings of the radio for speech.
    ComSettings {
        /// The marked line, counted from zero.
        place: usize,
    },
    /// The list of messages.
    Messages,
    /// A page of lines.
    Sheet {
        /// Which.
        sheet: Sheet,
        /// The marked one of the lines that can be changed, counted from zero.
        place: usize,
    },
    /// The search for a frequency.
    Search(Band),
}

/// The pages that lie over each other.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Pages {
    menu: Option<(Tab, usize)>,
    /// Opened from the menu.
    opened: Option<Opened>,
    /// Opened from anywhere, so it lies over all others.
    search: Option<Band>,
}

/// A page that is opened from the menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Opened {
    ComSettings(usize),
    Messages,
    Sheet(Sheet, usize),
}

impl Pages {
    /// The uppermost one.
    pub(crate) fn top(&self) -> Page {
        if let Some(band) = self.search {
            return Page::Search(band);
        }
        match (self.opened, self.menu) {
            (Some(Opened::ComSettings(place)), _) => Page::ComSettings { place },
            (Some(Opened::Messages), _) => Page::Messages,
            (Some(Opened::Sheet(sheet, place)), _) => Page::Sheet { sheet, place },
            (None, Some((tab, place))) => Page::Menu { tab, place },
            (None, None) => Page::Home,
        }
    }

    /// The menu alone, at its first tab.
    pub(crate) fn open_menu(&mut self) {
        *self = Self {
            menu: Some((Tab::Display, 0)),
            ..Self::default()
        };
    }

    pub(crate) const fn open(&mut self, page: Opened) {
        self.opened = Some(page);
    }

    pub(crate) const fn open_search(&mut self, band: Band) {
        self.search = Some(band);
    }

    /// Whether the list of messages is open, though the search may lie over it.
    pub(crate) const fn has_messages(&self) -> bool {
        matches!(self.opened, Some(Opened::Messages))
    }

    /// The radio whose search is open.
    pub(crate) const fn searches(&self) -> Option<Band> {
        self.search
    }

    /// Takes the uppermost page away: the one before is seen again (RKN-008).
    pub(crate) const fn back(&mut self) {
        if self.search.is_some() {
            self.search = None;
        } else if self.opened.is_some() {
            self.opened = None;
        } else {
            self.menu = None;
        }
    }

    /// The menu's tabs go by `clicks`. That they stop at both ends is assumed.
    pub(crate) fn turn_tab(&mut self, clicks: i32) {
        if let Some((tab, place)) = &mut self.menu {
            let at = Tab::ALL.iter().position(|one| one == tab).unwrap_or(0);
            let to = Tab::ALL.get(moved(at, clicks, Tab::ALL.len()));
            if let Some(to) = to.filter(|to| *to != tab) {
                (*tab, *place) = (*to, 0);
            }
        }
    }

    /// The mark on the page opened from the menu goes by `clicks` through `count` lines.
    pub(crate) fn turn_line(&mut self, clicks: i32, count: usize) {
        if let Some(opened) = &mut self.opened {
            opened.turn_line(clicks, count);
        }
    }

    /// The mark in the menu goes by `clicks`. That it stops at both ends is assumed.
    pub(crate) fn turn_item(&mut self, clicks: i32, setup: &Setup) {
        if let Some((tab, place)) = &mut self.menu {
            *place = moved(*place, clicks, tab.items(setup).len());
        }
    }
}

impl Opened {
    /// The mark goes by `clicks` through `count` lines, if this page has any.
    pub(crate) fn turn_line(&mut self, clicks: i32, count: usize) {
        if let Self::ComSettings(place) = self {
            *place = moved(*place, clicks, count);
        }
    }
}

/// The place `clicks` further among `count`, no further than the first and the last.
pub(crate) fn moved(place: usize, clicks: i32, count: usize) -> usize {
    let by = usize::try_from(clicks.unsigned_abs()).unwrap_or(usize::MAX);
    if clicks < 0 {
        place.saturating_sub(by)
    } else {
        place.saturating_add(by).min(count.saturating_sub(1))
    }
}
