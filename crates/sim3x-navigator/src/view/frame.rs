//! What stands round a page.

use crate::fuel::FuelField;
use crate::home::{
    COLUMNS, DescentPage, FuelPage, HomeKey, ROWS_IN_VIEW, TripPlanPage, UtilityPage,
};
use crate::info::InfoPage;
use crate::map::MapPage;
use crate::navigator::Navigator;
use crate::nearest::{NearestKey, NearestPage};
use crate::pages::{Page, StartPage};
use crate::plan::{
    Beside, CatalogPage, DirectTab, FindPage, GuidancePage, PLAN_IN_VIEW, Places, PlanPage,
};
use crate::procedures::{ProcedureKind, ProcedurePage, SelectionKey};
use crate::scroll::{Scroll, ScrollKeys};
use crate::system::{SystemKey, SystemPage};
use crate::user::UserPage;
use crate::view::{LINES_IN_VIEW, MESSAGES_IN_VIEW};

/// The colour something stands in, by what it means.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ink {
    /// Names, and keys that do something (NUN-007).
    White,
    /// A value that can be changed (NUN-007).
    Cyan,
    /// What is in use.
    Green,
    /// What the aircraft flies by with its satellites (sec. 8.4).
    Magenta,
    /// What needs attention, such as a database that is out of date (NPW-010).
    Amber,
    /// What does nothing now.
    Grey,
}

/// The column at the left, from the top (NUN-004).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Left {
    /// The key of this page.
    pub key: Option<LeftKey>,
    /// 'MSG'.
    pub messages: Option<MessageKey>,
    /// The key at the bottom.
    pub back: Option<BackKey>,
}

/// A key at the left that belongs to the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LeftKey {
    /// Opens the capacities behind 'Full' and 'Tabs' (NPW-024).
    SetCapacities,
    /// Leads to the providers of corrections (NGP-013).
    Providers,
    /// Leads to the ways to find a frequency (NUN-006).
    Find,
    /// Takes an own frequency out of the list (NTN-040).
    Delete,
    /// Opens the menu of the page (sec. 4.3).
    Menu,
    /// Leads to other ways to look for a waypoint (sec. 4.1).
    FindWaypoint,
    /// Leads to the next format of a latitude and a longitude (fig. 7-28).
    Format,
    /// Ends the direct course, if one is flown (sec. 5.4).
    RemoveDirect {
        /// One is.
        works: bool,
    },
}

impl LeftKey {
    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SetCapacities => "Set Full/Tabs",
            Self::Providers => "SBAS",
            Self::Find | Self::FindWaypoint => "Find",
            Self::Menu => "Menu",
            Self::Delete => "Delete",
            Self::Format => "FRMT",
            Self::RemoveDirect { .. } => "Remove",
        }
    }
}

/// The key 'MSG'.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MessageKey {
    /// A message waits that nobody has read (NMS-001).
    pub blinks: bool,
}

impl MessageKey {
    /// Its word.
    pub const WORD: &str = "MSG";
}

/// The key that leads to the page before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackKey {
    /// Nothing was entered on this page.
    Back,
    /// Something was, and is thrown away (NUN-005).
    Cancel,
}

impl BackKey {
    /// Its word.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Back => "Back",
            Self::Cancel => "Cancel",
        }
    }
}

/// What stands at the bottom of the right side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Right {
    /// Nothing.
    Empty,
    /// 'Continue'.
    Continue,
    /// 'Enter'.
    Enter,
    /// 'Update', and whether anything is chosen for it.
    Update(bool),
    /// 'Up' and 'Down'.
    Scroll(ScrollKeys),
    /// 'Activate' with the sign of a direct course.
    ActivateDirect {
        /// There is a waypoint for it (sec. 5.1).
        works: bool,
        /// It ends in a hold (sec. 5.8).
        holds: bool,
    },
    /// 'Activate' with the sign of a course beside the plan, and whether that can be flown
    /// (sec. 4.3.5).
    ActivateParallel(bool),
    /// 'Load Hold', and whether all of it is known (fig. 4-30).
    LoadHold(bool),
    /// 'Map' (fig. 1-22).
    Map,
    /// 'Load' (fig. 4-26).
    LoadAirway,
    /// The key that puts a procedure of this kind into the plan (fig. 6-6, 6-13 and 6-20).
    LoadProcedure(ProcedureKind, SelectionKey),
    /// 'Trip / DEP Timers' (fig. 14-11).
    TripTimers,
    /// 'Generic Timer' (fig. 14-12).
    GenericTimer,
    /// 'Compute Data' (fig. 14-37).
    ComputeData,
    /// 'Edit Input Data' (fig. 14-40).
    EditData,
    /// 'Create' (fig. 7-24), or 'Save' on the page on which a waypoint is changed.
    StoreUser {
        /// One more is made.
        is_new: bool,
        /// It is known where it lies.
        works: bool,
    },
    /// 'In' and 'Out' (fig. 4-70).
    Zoom {
        /// 'In' leads to a shorter scale.
        closer: bool,
        /// 'Out' leads to a longer one.
        farther: bool,
    },
}

impl Navigator {
    pub(super) fn left(&self) -> Left {
        let page = self.shown();
        let is_changed = match page {
            Page::Fuel(_, entry) => entry.is_changed(),
            Page::Amount(_, entry, _) => entry.is_changed(),
            Page::Dial(dial) => dial.entry.is_changed(),
            Page::OwnName(_, entry) => entry.is_changed(),
            Page::Own(_, draft) => draft.is_changed,
            Page::Plan(page) => page.is_cancelled(),
            Page::Guidance(page) => matches!(page, GuidancePage::Course(_)),
            Page::Procedures(page) => page.is_cancelled(),
            Page::Utilities(page) => page.is_changed(),
            Page::User(page) => page.is_cancelled(),
            // Here it is the other way round (fig. 8-43 and 8-44).
            Page::Map(MapPage::Editing(_)) => {
                let answer = self.inputs.in_change();
                !answer.is_some_and(|answer| answer.is_changed)
            }
            _ => false,
        };
        Left {
            key: match page {
                Page::Fuel(FuelField::OnBoard, _) => Some(LeftKey::SetCapacities),
                Page::Settings(SystemPage::Main(SystemKey::GpsStatus), _) => {
                    Some(LeftKey::Providers)
                }
                Page::Dial(dial) if self.can_find(&dial) => Some(LeftKey::Find),
                Page::Own(_, draft) => draft.place.map(|_| LeftKey::Delete),
                Page::Plan(PlanPage::List(_) | PlanPage::Catalog(CatalogPage::List(_)))
                | Page::Guidance(GuidancePage::Shown)
                | Page::Map(MapPage::Shown | MapPage::Panned(_) | MapPage::Editing(_))
                | Page::User(UserPage::List(_))
                | Page::Utilities(
                    UtilityPage::Descent(DescentPage::Shown)
                    | UtilityPage::Checklist(crate::home::ChecklistPage::List(_)),
                ) => Some(LeftKey::Menu),
                Page::User(UserPage::Coordinates(_)) => Some(LeftKey::Format),
                Page::Plan(PlanPage::Ident(_)) => Some(LeftKey::FindWaypoint),
                Page::Plan(PlanPage::Direct(page)) if page.tab == DirectTab::Waypoint => {
                    Some(LeftKey::RemoveDirect {
                        works: self.flies_direct(),
                    })
                }
                _ => None,
            },
            messages: self.session.is_started.then(|| MessageKey {
                blinks: self.has_unread_message(),
            }),
            back: self.session.pages.has_way_back().then_some(if is_changed {
                BackKey::Cancel
            } else {
                BackKey::Back
            }),
        }
    }

    pub(super) fn right(&self) -> Right {
        match self.shown() {
            Page::Start(StartPage::Copyright)
            | Page::Cleaning
            | Page::Capacities
            | Page::Find(_)
            | Page::Details(..)
            | Page::Guidance(GuidancePage::Menu | GuidancePage::Fields) => Right::Empty,
            Page::Guidance(GuidancePage::Shown) => Right::Map,
            Page::Map(page) => self.right_of_map(page),
            Page::Settings(page, scroll) => self.right_of_settings(page, scroll),
            Page::Info(page) => match page {
                InfoPage::Runways(.., scroll)
                | InfoPage::Services(_, scroll)
                | InfoPage::Vrps(_, scroll) => {
                    let [rows, in_view] = self.info_rows(page);
                    Right::Scroll(scroll.keys(rows, in_view))
                }
                _ => Right::Empty,
            },
            Page::Plan(page) => self.right_of_plan(page),
            Page::Nearest(NearestPage::Waypoints(_, scroll)) => self.keys_of_found(scroll),
            Page::Nearest(NearestPage::Airspaces(scroll)) => {
                Right::Scroll(scroll.keys(self.airspaces().count(), LINES_IN_VIEW))
            }
            Page::Nearest(NearestPage::Menu(scroll)) => {
                let rows = NearestKey::ALL.len().div_ceil(COLUMNS);
                Right::Scroll(scroll.keys(rows, ROWS_IN_VIEW))
            }
            Page::System(scroll) => {
                let rows = SystemKey::ALL.len().div_ceil(COLUMNS);
                Right::Scroll(scroll.keys(rows, ROWS_IN_VIEW))
            }
            Page::Utilities(page) => self.right_of_utilities(page),
            Page::Hazards(page) => {
                let [rows, in_view] = self.hazard_rows(page);
                let mut page = page;
                Right::Scroll(page.scroll_mut().keys(rows, in_view))
            }
            Page::Choice(setting, scroll) => {
                Right::Scroll(scroll.keys(setting.words().len(), setting.in_view()))
            }
            Page::Start(StartPage::Databases | StartPage::SelfTest) => Right::Continue,
            Page::Start(StartPage::Updates { chosen }) => {
                let offered = self.updates();
                let mut pairs = offered.iter().zip(chosen);
                Right::Update(pairs.any(|(update, is_chosen)| is_chosen && update.is_some()))
            }
            Page::Fuel(..)
            | Page::Amount(..)
            | Page::Dial(_)
            | Page::Own(..)
            | Page::OwnName(..)
            | Page::Guidance(GuidancePage::Course(_))
            | Page::Procedures(ProcedurePage::Channel(..)) => Right::Enter,
            Page::User(page) => self.right_of_user(page),
            Page::Recent(..)
            | Page::NearestFrequencies(..)
            | Page::Station(..)
            | Page::PlanFrequencies(..)
            | Page::OwnList(..)
            | Page::Nearest(NearestPage::Stations(..)) => {
                self.list().map_or(Right::Empty, |(scroll, rows)| {
                    Right::Scroll(scroll.keys(rows, LINES_IN_VIEW))
                })
            }
            Page::Procedures(ProcedurePage::List(_, scroll)) => {
                Right::Scroll(scroll.keys(self.procedure_rows(), LINES_IN_VIEW))
            }
            Page::Procedures(_) => Right::Empty,
            Page::Home(scroll) => {
                Right::Scroll(scroll.keys(HomeKey::ALL.len() / COLUMNS, ROWS_IN_VIEW))
            }
            Page::Messages(scroll) => {
                Right::Scroll(scroll.keys(self.session.messages.count(), MESSAGES_IN_VIEW))
            }
        }
    }

    fn right_of_utilities(&self, mut page: UtilityPage) -> Right {
        if page.has_enter() {
            return Right::Enter;
        }
        match page {
            UtilityPage::Timers => return Right::TripTimers,
            UtilityPage::Trip => return Right::GenericTimer,
            UtilityPage::Air
            | UtilityPage::Fuel(FuelPage::Shown)
            | UtilityPage::TripPlan(TripPlanPage::Shown) => return Right::ComputeData,
            UtilityPage::AirResults
            | UtilityPage::Fuel(FuelPage::Results)
            | UtilityPage::TripPlan(TripPlanPage::Results) => return Right::EditData,
            _ => {}
        }
        let [rows, in_view] = self.utility_rows(page);
        page.scroll_mut().map_or(Right::Empty, |scroll| {
            Right::Scroll(scroll.keys(rows, in_view))
        })
    }

    fn right_of_settings(&self, page: SystemPage, scroll: Scroll) -> Right {
        match self.settings_rows(page) {
            [0, 0] => Right::Empty,
            [rows, in_view] => Right::Scroll(scroll.keys(rows, in_view)),
        }
    }

    fn right_of_user(&self, page: UserPage) -> Right {
        match page {
            UserPage::Menu | UserPage::Asks(_) | UserPage::Place | UserPage::Preview => {
                Right::Empty
            }
            UserPage::List(scroll) => Right::Scroll(scroll.keys(self.user_count(), LINES_IN_VIEW)),
            UserPage::Draft => Right::StoreUser {
                is_new: self
                    .session
                    .own_waypoint
                    .is_none_or(|draft| draft.was.is_none()),
                works: self.can_store_user(),
            },
            UserPage::Name(_)
            | UserPage::Comment(_)
            | UserPage::Number(..)
            | UserPage::Coordinates(_) => Right::Enter,
        }
    }

    fn right_of_plan(&self, page: PlanPage) -> Right {
        match page {
            PlanPage::Options(..)
            | PlanPage::Menu
            | PlanPage::Asks(_)
            | PlanPage::Columns
            | PlanPage::AirwayOptions(..)
            | PlanPage::Airway(_)
            | PlanPage::Find(_, FindPage::Menu)
            | PlanPage::Catalog(
                CatalogPage::Options(_) | CatalogPage::Menu | CatalogPage::Asks(_),
            ) => Right::Empty,
            PlanPage::Ident(_) | PlanPage::Find(_, FindPage::Words(..)) | PlanPage::Number(..) => {
                Right::Enter
            }
            PlanPage::List(moved) | PlanPage::Stored(_, moved) => {
                let scroll = self.list_scroll(moved);
                Right::Scroll(scroll.keys(self.plan_rows(), PLAN_IN_VIEW))
            }
            PlanPage::Catalog(CatalogPage::List(moved)) => {
                let scroll = moved.unwrap_or(self.catalog_top());
                Right::Scroll(scroll.keys(self.catalog_rows(), PLAN_IN_VIEW))
            }
            PlanPage::Several(_, scroll) | PlanPage::Find(_, FindPage::List(.., scroll)) => {
                self.keys_of_found(scroll)
            }
            PlanPage::AirwayList(.., scroll) => {
                Right::Scroll(scroll.keys(self.airway_count(), LINES_IN_VIEW))
            }
            PlanPage::Direct(page) => match page.tab {
                DirectTab::Waypoint => Right::ActivateDirect {
                    works: page.chosen.is_some(),
                    holds: page.hold.is_some(),
                },
                DirectTab::Plan | DirectTab::Nearest => {
                    let rows = self.direct_rows(page.tab);
                    Right::Scroll(page.scroll.keys(rows, LINES_IN_VIEW))
                }
            },
            PlanPage::Parallel(_) => {
                Right::ActivateParallel(self.beside_the_plan() == Beside::Possible)
            }
            PlanPage::Preview(page) => self.right_of_preview(page),
            PlanPage::Hold(_, page) => Right::LoadHold(page.is_whole()),
        }
    }

    /// 'Up' and 'Down' beside the waypoints that were found.
    fn keys_of_found(&self, scroll: Scroll) -> Right {
        let found = self.places().map_or(0, Places::count);
        Right::Scroll(scroll.keys(found, LINES_IN_VIEW))
    }
}
