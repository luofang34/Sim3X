//! What stands on the screen, as fields and words.

mod air;
mod airspace;
mod airway;
mod angle;
mod catalog;
mod checklists;
mod columns;
mod course;
mod descent;
mod direct;
mod find;
mod frame;
mod fuel_plan;
mod guidance;
mod hazards;
mod hold;
mod info;
mod knobs;
mod map;
mod nearest;
mod page;
mod parallel;
mod plan;
mod prediction;
mod preview;
mod procedures;
mod radio;
mod reminders;
mod sought;
mod stretch;
mod system;
mod trip_plan;
mod user;
mod utilities;

pub use air::{AirResultsView, AirView};
pub use airspace::{AirspaceView, AirspacesView, NoAirspace};
pub use airway::{AirwayListView, AirwayOptionsView, AirwayView};
pub use angle::Angle;
pub use catalog::{CatalogLine, CatalogListView, CatalogView, RouteOptionsView};
pub use checklists::{ChecklistChoiceView, ChecklistMenuView, ChecklistView, ChecklistsView};
pub use columns::PlanValue;
pub use course::CourseView;
pub use descent::{DescentShown, DescentStatus, DescentView};
pub use direct::{DirectLine, DirectList, DirectView, NearestLine};
pub use find::{
    DetailsView, DialView, EntryLine, FindView, NameView, NearestFrequenciesView, OwnView,
    OwnsView, PlanView, RecentView, StationView,
};
pub use frame::{BackKey, Ink, Left, LeftKey, MessageKey, Right};
pub use fuel_plan::{FuelResultsView, FuelShown, FuelView};
pub use guidance::{
    Annunciations, BeginView, EndView, GuidanceShown, GuidanceView, LegView, NeedleView,
};
pub use hazards::{
    HazardsView, ServiceLine, ServicesPageView, TerrainPageView, TrafficPageView, WeatherPageView,
};
pub use hold::HoldView;
pub use info::{
    AirportView, BesideView, InfoView, NoticesView, PointView, RunwayView, RunwaysView,
    ServiceView, ServicesView, VrpsView, WeatherInfoView,
};
pub use knobs::KnobWords;
pub use map::{
    EditView, MapLooks, MapPageView, MapSetupLine, MapSetupView, MapView, OverlaysView, PanKey,
    PanView,
};
pub use nearest::{NearestStations, NearestView, NearestWaypoints, PlaceLine};
pub use page::{
    CapacitiesView, DatabaseLine, DatabasesView, FuelKey, HomeView, MessageLine, MessagesView,
    NumberView, PageView, SelfTestLine, SelfTestView, UpdateLine, UpdatesView,
};
pub use parallel::ParallelView;
pub use plan::{
    Branch, Head, HeadLine, IdentView, LegMark, PlanLine, PlanListView, PlanMenuView, PlanPageView,
    PointLine, QuestionView, SeveralView, WaypointView,
};
pub use prediction::{DateList, DateValue, DateView, PredictionResult, PredictionView, TimeView};
pub use preview::{PreviewLine, PreviewView};
pub use procedures::{
    ChannelView, OptionsView, OverviewView, ProcedureListView, ProceduresView, SelectionView,
    WindowView,
};
pub use radio::{RadioSign, RadioWindow};
pub use reminders::{
    DraftView, ReminderLine, ReminderList, ReminderMenu, ReminderTime, RemindersView,
};
pub use sought::{SoughtList, SoughtView, SoughtWords};
pub use stretch::{PlanChoiceLine, StretchLine, StretchList, StretchView};
pub use system::{
    AmountView, ChoiceView, FieldView, GpsStatusView, Line, SettingsView, SystemView,
};
pub use trip_plan::{TripPlanResults, TripPlanShown, TripPlanView};
pub use user::{
    UserCommentView, UserDraftView, UserListView, UserNameView, UserPlaceView, UserPointView,
    UserView,
};
pub use utilities::{TimersView, TripView, UtilitiesView};

// What is typed and moved is written by those who draw it.
pub use crate::name::{NAME_PLACES, NameEntry};
pub use crate::number::NumberEntry;
pub use crate::radios::dial::FrequencyEntry;
pub use crate::scroll::ScrollKeys;

use sim3x_lines::ComSpacing;

use crate::navigator::Navigator;
use crate::pages::Page;
use crate::position::{Loss, Navigation};
use crate::setup::Product;
use crate::text::Text;
use crate::units::Units;

/// Messages in view at once.
pub(crate) const MESSAGES_IN_VIEW: usize = 3;

/// Entries of a list of frequencies in view at once. Assumed.
pub(crate) const LINES_IN_VIEW: usize = 3;

/// What the screen shows.
#[expect(
    clippy::large_enum_variant,
    reason = "the unit is one value that is copied whole, without a heap"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Screen {
    /// The first start picture.
    Start(StartPicture),
    /// The one that is there while the crew cleans the screen (sec. 14.7).
    Cleaning,
    /// A page in its frame.
    Page(View),
}

impl Screen {
    /// What stands on the screen while it is cleaned. The words under the title are ours.
    pub const CLEANING: [&str; 2] = ["SCREEN CLEANING MODE", "The HOME key ends it."];
}

/// The first start picture. The mark in it is not part of the unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartPicture {
    /// The name and the copyright are in it.
    pub product: Product,
    /// The tests of the start are not over yet (NPW-002).
    pub is_testing: bool,
}

impl StartPicture {
    /// What the picture asks for. The words are ours.
    pub const PROMPT: &str = "Touch to go on";
}

/// A page in its frame (NUN-003).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The column of keys at the left.
    pub left: Left,
    /// The page.
    pub page: PageView,
    /// What is asked over the page, before anything else can be done there.
    pub window: Option<WindowView>,
    /// The windows of the radio that is selected, at the top of the right side (NTN-001).
    pub radio: RadioWindow,
    /// What the knobs do now.
    pub knobs: KnobWords,
    /// The field under them (NUN-025). None if it is set to 'OFF'.
    pub field: Option<FieldView>,
    /// What stands at the right under the windows of the radios.
    pub right: Right,
    /// The line along the bottom.
    pub bar: Bar,
    /// What is told over the page for now.
    pub notice: Option<Notice>,
    /// The units in which the values on it are written.
    pub units: Units,
    /// The channels of the radio for speech, with which its frequencies are written.
    pub spacing: ComSpacing,
}

/// The line along the bottom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    /// What stands at its left.
    pub state: Option<BarState>,
    /// The state of the navigation.
    pub navigation: Annunciations,
    /// The tests of the start are not over yet (NPW-002).
    pub is_testing: bool,
}

/// What stands at the left in the line along the bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarState {
    /// The phase of flight (sec. 6.1).
    Phase(Text<8>),
    /// The integrity is not sure (NGP-017).
    WithoutIntegrity,
    /// Dead reckoning replaces ENR or OCN after GPS loss on an active flight plan (sec. 1.10).
    DeadReckoning,
}

impl BarState {
    /// Its letters.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Phase(phase) => phase.as_str(),
            Self::WithoutIntegrity => "LOI",
            Self::DeadReckoning => "DR",
        }
    }

    /// Their colour.
    pub const fn ink(self) -> Ink {
        match self {
            Self::Phase(_) => Ink::Green,
            Self::WithoutIntegrity | Self::DeadReckoning => Ink::Amber,
        }
    }
}

/// Something that is told over the page until the next key or touch. That it stays so long is
/// assumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Notice {
    /// The page that was asked for is not built yet (NHM-006).
    NotAvailable,
    /// The list of own frequencies is full (NTN-039).
    OwnListFull,
    /// The store of the crew's waypoints is full. The guide has a message only for those that come
    /// from elsewhere (sec. 7.9).
    UserListFull,
    /// Another of these waypoints has the name.
    NameTaken,
    /// The plan does not allow what was asked. That it is told so is assumed.
    NotPossible,
}

impl Notice {
    /// Its words, which are ours.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotAvailable => "Not available",
            Self::OwnListFull | Self::UserListFull => "The list is full",
            Self::NameTaken => "Name in use",
            Self::NotPossible => "Not possible",
        }
    }
}

impl Navigator {
    /// What its screen shows. Nothing without power, and nothing when the picture has failed.
    pub fn screen(&self) -> Option<Screen> {
        if !self.is_on() || self.inputs.faults.picture {
            return None;
        }
        if self.is_cleaned() {
            return Some(Screen::Cleaning);
        }
        let is_testing = self.is_testing();
        Some(match self.page_view() {
            None => Screen::Start(StartPicture {
                product: self.setup.product,
                is_testing,
            }),
            Some(page) => Screen::Page(View {
                left: self.left(),
                page,
                window: self.window(),
                radio: self.radio_window(),
                knobs: self.knob_words(),
                field: self.field_view(),
                right: self.right(),
                bar: Bar {
                    state: self.bar_state(),
                    navigation: self.annunciations(),
                    is_testing,
                },
                notice: self.session.notice,
                units: self.memory.settings.units,
                spacing: self.memory.settings.spacing,
            }),
        })
    }

    /// That the integrity is not sure stands in the place of the phase; that is assumed.
    /// Dead reckoning replaces ENR or OCN on the lower left (sec. 1.10).
    fn bar_state(&self) -> Option<BarState> {
        if self.is_dead_reckoning() {
            return Some(BarState::DeadReckoning);
        }
        match self.session.fix.navigation {
            Navigation::WithoutIntegrity => Some(BarState::WithoutIntegrity),
            Navigation::Working if self.session.is_started => self.phase().map(BarState::Phase),
            Navigation::Working
            | Navigation::Acquiring
            | Navigation::Lost(Loss::TooFewSatellites | Loss::Erroneous | Loss::Receiver) => None,
        }
    }

    /// The phase of flight in the letters of table 6-1, while there is guidance.
    fn phase(&self) -> Option<Text<8>> {
        let phase = self.guidance().map(|guidance| guidance.phase);
        phase.filter(|phase| !phase.is_empty())
    }

    pub(crate) const fn shown(&self) -> Page {
        self.session.pages.shown
    }
}
