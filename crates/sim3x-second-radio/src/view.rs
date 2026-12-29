//! What stands on the screen, as fields and words.

mod bar;
mod course;
mod editor;
mod lines;
mod navigation;
mod search;
mod timer;

use sim3x_lines::ComChannel;
use sim3x_tuning::Pair;

pub use bar::{Bar, Turn, Words};
pub use course::{Beyond, CourseView, Pointer};
pub use editor::EditorView;
pub use lines::{Fact, LINES, SheetView};
pub use navigation::{Bearing, IdentSign, Lower, NavView};
pub use search::{Head, SearchView, Shown};
pub use timer::TimerView;

use crate::choices::Shortcut;
use crate::elapsed::Lasting;
use crate::memory::{Function, VorInfo};
use crate::messages::{MESSAGES, Message};
use crate::place::{Band, Focus, MenuItem, Page, Tab};
use crate::power::Power;
use crate::radio::SecondRadio;
use crate::settings::{ComItem, ComSettings, Percent};
use crate::text::{LABEL, Text};
use crate::times::{BLINK_S, KEYS_LIT_S};

/// The colour something stands in, by what it means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    /// A failed radio (RSC-008).
    Red,
    /// What is active, and what a receiver has decoded (RSC-009, RSC-010).
    Green,
    /// Values, names from the database, and the standby that is not selected (RSC-011,
    /// RSC-014).
    White,
    /// What is selected (RSC-013).
    Cyan,
    /// What stands on a filled window.
    Black,
    /// What comes from a position by satellite (RSC-012).
    Magenta,
    /// What is missing or not to be had (RSC-015).
    Grey,
}

/// Something with its colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lit<T> {
    /// What stands there.
    pub value: T,
    /// Its colour.
    pub ink: Ink,
}

/// How a window stands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// Not at all.
    Plain,
    /// It has a cyan frame: the double knob works on it (RKN-023).
    Framed,
    /// It is filled with cyan: the knob was turned lately (RCM-008).
    Filled,
}

/// The window of a standby frequency.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Standby<T> {
    /// The channel.
    pub channel: Lit<T>,
    /// The station that has it, beneath it.
    pub name: Option<Lit<Text<LABEL>>>,
    /// The window.
    pub look: Look,
}

/// The name of a soft key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoftKey {
    /// Opens the search for speech.
    FindCom,
    /// Opens the search for navigation.
    FindNav,
    /// Opens the volume for navigation.
    NavVolume,
    /// Is a talk key.
    Talk,
    /// Opens the list of messages and closes it.
    Messages,
    /// Leads to the frequencies.
    Home,
    /// Leads to the page before.
    Back,
    /// Changes a frequency of the crew.
    Edit,
    /// Ends an entry as if it had not begun.
    Cancel,
    /// Selects the course straight to the station.
    DirectCourse,
    /// Clears the timer.
    Reset,
    /// Starts the timer, or lets it go on.
    Start,
    /// Stops the timer.
    Stop,
}

impl SoftKey {
    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FindCom => "Find COM",
            Self::FindNav => "Find NAV",
            Self::NavVolume => "NAV VOL",
            Self::Talk => "PTT",
            Self::Messages => "MSG",
            Self::Home => "Home",
            Self::Back => "Back",
            Self::Edit => "Edit",
            Self::Cancel => "Cancel",
            Self::DirectCourse => "Direct CRS",
            Self::Reset => "Reset",
            Self::Start => "Start",
            Self::Stop => "Stop",
        }
    }
}

/// What stands on the screen while the unit starts: a mark, for which the drawing has its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartPicture {
    /// The lights of the keys are on (RPW-002).
    pub keys_lit: bool,
}

/// What stands on the screen while the unit works.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The names beside the soft keys, the upper first.
    pub soft_keys: [Option<SoftKey>; 2],
    /// The name of the lower one blinks for a new message, and is not seen just now.
    pub is_key_dark: bool,
    /// The radio for speech.
    pub com: ComView,
    /// What stands at its right.
    pub side: Side,
    /// The bar at the foot.
    pub bar: Bar,
    /// A window over the page says that the unit is powering off in so many seconds.
    pub off_in_s: Option<u8>,
}

/// The windows of the radio for speech, the active one above the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComView {
    /// A cross lies over both windows: the radio has failed (RSC-016).
    pub cross: Option<Ink>,
    /// The active channel.
    pub active: Lit<ComChannel>,
    /// The station that has it, beneath it in white.
    pub name: Option<Text<LABEL>>,
    /// The standby.
    pub standby: Standby<ComChannel>,
    /// 'TX' while it sends or 'RX' while it receives, in the active window.
    pub traffic: Option<Lit<&'static str>>,
    /// 'SQ' while the automatic squelch is off, in the active window.
    pub squelch: Option<Lit<&'static str>>,
    /// 'MON' while the standby is listened to, in its window.
    pub monitor: Option<Lit<&'static str>>,
    /// The volume while it is turned, with a wedge.
    pub volume: Option<VolumeView>,
}

/// A volume on the screen: its name, the number and a wedge that is filled so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VolumeView {
    /// The name.
    pub name: &'static str,
    /// The volume.
    pub percent: Percent,
}

/// What stands at the right of the radio for speech.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    /// The receiver for navigation, while no page is open.
    Nav(NavView),
    /// The open page.
    Page(PageView),
}

/// An open page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PageView {
    /// The menu.
    Menu(MenuView),
    /// The settings of the radio for speech.
    ComSettings(ComSettingsView),
    /// A page of lines.
    Sheet(SheetView),
    /// The list of messages, from the one that the knob has scrolled it to.
    Messages([Option<Message>; MESSAGES]),
    /// The search for a frequency.
    Search(SearchView),
    /// The form for a frequency of the crew, or a question about it.
    Editor(EditorView),
}

/// The menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuView {
    /// The open tab.
    pub tab: Tab,
    /// What stands on it.
    pub items: &'static [MenuItem],
    /// The one that is marked.
    pub marked: Option<MenuItem>,
    /// The choice that holds beside the active frequency.
    pub vor_info: VorInfo,
    /// The choice that holds below it.
    pub function: Function,
}

/// The settings of the radio for speech.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComSettingsView {
    /// The lines of the page.
    pub items: &'static [ComItem],
    /// The one that is marked.
    pub marked: Option<ComItem>,
    /// What the lines say. At the threshold there is a second mark, at
    /// [`ComSettings::DEFAULT_THRESHOLD`] (RCM-020).
    pub settings: ComSettings,
}

impl SecondRadio {
    /// The start picture, while it stands.
    pub fn start_picture(&self) -> Option<StartPicture> {
        match self.power {
            Power::Starting { for_s } => Some(StartPicture {
                keys_lit: for_s < KEYS_LIT_S,
            }),
            _ => None,
        }
    }

    /// What stands on the screen of a unit that works. Without this and without the start
    /// picture the screen is dark.
    pub fn view(&self) -> Option<View> {
        self.is_working().then(|| View {
            soft_keys: self.soft_keys(),
            is_key_dark: self.session.inbox.state() == Some(true)
                && self.session.blink_s >= BLINK_S / 2.0
                && self.soft_keys().contains(&Some(SoftKey::Messages)),
            com: self.com_view(),
            side: self.side(),
            bar: self.bar(),
            off_in_s: self.power.seconds_left(),
        })
    }

    /// The names of the soft keys. That the way back from the volume for navigation and from
    /// the course (RKN-032) is on the lower one is assumed.
    pub(crate) fn soft_keys(&self) -> [Option<SoftKey>; 2] {
        let page = self.session.pages.top();
        if page != Page::Home {
            return self.page_keys(page);
        }
        match (self.session.focus, self.memory.function) {
            (Focus::Com | Focus::Nav, _) => self.free_keys(),
            (Focus::NavVolume, _) => [Some(SoftKey::Home), Some(SoftKey::Back)],
            (Focus::Function, Function::Timer) => self.timer_keys(),
            // Without a bearing to the station no way leads straight to it.
            (Focus::Function, _) => {
                let direct = self.direct_course().map(|_| SoftKey::DirectCourse);
                [direct, Some(SoftKey::Back)]
            }
        }
    }

    /// Those that nothing needs do what the crew has chosen. A message has the lower one
    /// (190-02766-02, "Active Message Indication").
    fn free_keys(&self) -> [Option<SoftKey>; 2] {
        let [upper, lower] = self
            .memory
            .choices
            .soft_keys
            .map(|shortcut| match shortcut {
                Shortcut::Find if self.session.focus.band() == Band::Nav => Some(SoftKey::FindNav),
                Shortcut::Find => Some(SoftKey::FindCom),
                Shortcut::NavVolume => Some(SoftKey::NavVolume),
                Shortcut::Talk => Some(SoftKey::Talk),
                Shortcut::Blank => None,
            });
        let message = self.session.inbox.state().map(|_| SoftKey::Messages);
        [upper, message.or(lower)]
    }

    /// Those of an open page. That the one which changes a frequency of the crew stands above
    /// is assumed.
    fn page_keys(&self, page: Page) -> [Option<SoftKey>; 2] {
        let (is_entering, is_own) = match page {
            Page::Search(band) => {
                let search = self.search(band);
                let is_entering = search.typing.is_some() || search.editor.is_some();
                (is_entering, self.own_place(band).is_some())
            }
            _ => (false, false),
        };
        if page == Page::Messages && self.session.inbox.state().is_some() {
            return [Some(SoftKey::Home), Some(SoftKey::Messages)];
        }
        match (is_entering, is_own) {
            (true, _) => [Some(SoftKey::Home), Some(SoftKey::Cancel)],
            (false, true) => [Some(SoftKey::Edit), Some(SoftKey::Back)],
            (false, false) => [Some(SoftKey::Home), Some(SoftKey::Back)],
        }
    }

    /// Those of the timer (190-02766-02, "Timer Controls"). That nothing stands above the one
    /// that ends an entry is assumed.
    const fn timer_keys(&self) -> [Option<SoftKey>; 2] {
        let timer = &self.session.timer;
        if timer.setting.is_some() {
            return [None, Some(SoftKey::Cancel)];
        }
        let lower = match (timer.is_running, self.starts_timer()) {
            (true, _) => Some(SoftKey::Stop),
            (false, true) => Some(SoftKey::Start),
            (false, false) => None,
        };
        [Some(SoftKey::Reset), lower]
    }

    /// Whether the double knob works on `focus` now.
    fn has_knob(&self, focus: Focus) -> bool {
        self.session.pages.top() == Page::Home && self.session.focus == focus
    }

    fn com_view(&self) -> ComView {
        let Pair { active, standby } = self.memory.com.channels;
        ComView {
            cross: self.inputs.com_failed.then_some(Ink::Red),
            active: green(active),
            name: self.com_label(active),
            standby: waiting(
                standby,
                self.com_label(standby),
                self.has_knob(Focus::Com),
                self.session.com_turned,
            ),
            traffic: if self.is_sending() {
                Some(green("TX"))
            } else {
                self.is_receiving().then_some(green("RX"))
            },
            squelch: self.session.squelch_open.then_some(green("SQ")),
            monitor: self.session.com_monitoring.then(|| Lit {
                value: "MON",
                ink: if self.hears_standby() {
                    Ink::Green
                } else {
                    Ink::White
                },
            }),
            volume: self.session.volume_turned.is_on().then(|| VolumeView {
                name: "COM VOL",
                percent: Percent::of(self.memory.com.volume),
            }),
        }
    }

    fn side(&self) -> Side {
        match self.session.pages.top() {
            Page::Home => Side::Nav(self.nav_view()),
            Page::Menu { tab, place } => {
                let items = tab.items(&self.setup);
                Side::Page(PageView::Menu(MenuView {
                    tab,
                    items,
                    marked: items.get(place).copied(),
                    vor_info: self.memory.vor_info,
                    function: self.memory.function,
                }))
            }
            Page::ComSettings { place } => Side::Page(PageView::ComSettings(ComSettingsView {
                items: ComItem::all(self.setup.has_intercom),
                marked: self.com_item(place),
                settings: self.memory.com.settings,
            })),
            Page::Messages => Side::Page(PageView::Messages(self.scrolled_messages())),
            Page::Sheet { sheet, place } => {
                Side::Page(PageView::Sheet(self.sheet_view(sheet, place)))
            }
            Page::Search(band) => Side::Page(match self.editor_view() {
                Some(editor) if band == Band::Com => PageView::Editor(editor),
                _ => PageView::Search(self.search_view(band)),
            }),
        }
    }
}

const fn green<T: Copy>(value: T) -> Lit<T> {
    Lit {
        value,
        ink: Ink::Green,
    }
}

/// The window of a standby, with or without the knob, that was turned lately or not.
fn waiting<T: Copy>(
    value: T,
    name: Option<Text<LABEL>>,
    has_knob: bool,
    turned: Lasting,
) -> Standby<T> {
    let (ink, look) = match (has_knob, turned.is_on()) {
        (true, true) => (Ink::Black, Look::Filled),
        (true, false) => (Ink::Cyan, Look::Framed),
        (false, _) => (Ink::White, Look::Plain),
    };
    Standby {
        channel: Lit { value, ink },
        name: name.map(|value| Lit {
            value,
            // It is read on the filled window as the figures are.
            ink: if ink == Ink::Black { ink } else { Ink::White },
        }),
        look,
    }
}
