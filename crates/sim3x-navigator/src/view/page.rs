//! What stands on the pages.

use sim3x_lines::{Direction, Seconds};

use crate::database::DATABASES;
use crate::day::Day;
use crate::fuel::{FuelField, FuelUnit};
use crate::home::{COLUMNS, HomeKey, REMINDER_PLACES, ROWS_IN_VIEW};
use crate::message::{Message, Told};
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::{Page, StartPage};
use crate::text::Text;
use crate::view::find::{
    DetailsView, DialView, FindView, NameView, NearestFrequenciesView, OwnView, OwnsView, PlanView,
    RecentView, StationView,
};
use crate::view::guidance::GuidanceView;
use crate::view::hazards::HazardsView;
use crate::view::info::InfoView;
use crate::view::map::MapView;
use crate::view::nearest::NearestView;
use crate::view::plan::PlanPageView;
use crate::view::procedures::ProceduresView;
use crate::view::system::{AmountView, ChoiceView, GpsStatusView, SettingsView, SystemView};
use crate::view::user::UserView;
use crate::view::utilities::UtilitiesView;
use crate::view::{Ink, MESSAGES_IN_VIEW};

/// A page, with what stands on it. Something that is not known is none, and no figure stands
/// for it.
#[expect(
    clippy::large_enum_variant,
    reason = "the unit is one value that is copied whole, without a heap"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PageView {
    /// Software and databases.
    Databases(DatabasesView),
    /// The databases that the card offers.
    Updates(UpdatesView),
    /// The test values for the instruments, and the fuel.
    SelfTest(SelfTestView),
    /// A keypad.
    Number(NumberView),
    /// The capacities behind 'Full' and 'Tabs'.
    Capacities(CapacitiesView),
    /// The Home page.
    Home(HomeView),
    /// The messages.
    Messages(MessagesView),
    /// The keypad for a frequency.
    Dial(DialView),
    /// The ways to find a frequency.
    Find(FindView),
    /// The frequencies that were tuned lately.
    Recent(RecentView),
    /// The nearest stations.
    NearestFrequencies(NearestFrequenciesView),
    /// The frequencies of a station.
    Station(StationView),
    /// All that is known of a frequency.
    Details(DetailsView),
    /// The frequencies of the flight plan.
    Plan(PlanView),
    /// The frequencies of the crew.
    Owns(OwnsView),
    /// One of them.
    Own(OwnView),
    /// The keyboard for its name.
    OwnName(NameView),
    /// The System page.
    System(SystemView),
    /// One of the pages behind it.
    Settings(SettingsView),
    /// The satellites.
    GpsStatus(GpsStatusView),
    /// The list of a setting.
    Choice(ChoiceView),
    /// The keypad of a setting.
    Amount(AmountView),
    /// One that has to do with the flight plan.
    Planning(PlanPageView),
    /// The one with the guidance along it.
    Guidance(GuidanceView),
    /// One with what is known of a waypoint.
    Info(InfoView),
    /// One with what is nearest to the aircraft.
    Nearest(NearestView),
    /// One with procedures.
    Procedures(ProceduresView),
    /// The map, or a page that belongs to it.
    Map(MapView),
    /// One of the utilities.
    Utilities(UtilitiesView),
    /// One of the Home hazard or service pages.
    Hazards(HazardsView),
    /// One with the waypoints of the crew.
    User(UserView),
}

/// The page with software and databases (NPW-007, NPW-009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatabasesView {
    /// The version of the software.
    pub software: &'static str,
    /// The version of the software of the receiver for satellites.
    pub receiver_software: &'static str,
    /// The databases.
    pub lines: [Option<DatabaseLine>; DATABASES],
}

impl DatabasesView {
    /// The titles of its two parts.
    pub const TITLES: [&str; 2] = [
        "Currently Installed Software",
        "Currently Installed Databases",
    ];
}

/// A database in a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatabaseLine {
    /// Its name.
    pub name: Text<12>,
    /// Its cycle.
    pub cycle: Text<8>,
    /// The last day on which it is current, if it has one.
    pub until: Option<Day>,
    /// The colour of the line.
    pub ink: Ink,
}

/// The page with the databases on the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdatesView {
    /// They, each at its place.
    pub lines: [Option<UpdateLine>; DATABASES],
}

/// A database on the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateLine {
    /// It.
    pub database: DatabaseLine,
    /// It is to be taken.
    pub is_chosen: bool,
}

/// The page of the self-test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelfTestView {
    /// The test values, the left column first, four in each (NPW-018).
    pub lines: [SelfTestLine; 8],
    /// The key for the fuel on board.
    pub on_board: FuelKey,
    /// The key for the flow.
    pub flow: FuelKey,
}

impl SelfTestView {
    /// Its title.
    pub const TITLE: &str = "Instrument Panel Self-Test";
}

/// A line of the self-test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SelfTestLine {
    /// A name with a word.
    Word(&'static str, &'static str),
    /// A name with a direction, or dashes for one that is missing (NPW-019).
    Degrees(&'static str, Option<Direction>),
}

/// A key that holds a value of the fuel, in cyan (NUN-007).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FuelKey {
    /// Which.
    pub field: FuelField,
    /// The value, if it was entered.
    pub value: Option<f64>,
    /// Its unit. That of a flow is this in an hour.
    pub unit: FuelUnit,
}

/// A keypad with the number that is being entered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberView {
    /// What it is.
    pub field: FuelField,
    /// The number.
    pub entry: NumberEntry,
    /// Its unit.
    pub unit: FuelUnit,
    /// The keys 'Full' and 'Tabs' are there.
    pub has_capacities: bool,
}

/// The window with the capacities.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CapacitiesView {
    /// With full tanks.
    pub full: FuelKey,
    /// With the tanks filled to their tabs.
    pub tabs: FuelKey,
}

impl CapacitiesView {
    /// Its title.
    pub const TITLE: &str = "Fuel Capacity Setup";
}

/// The Home page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HomeView {
    /// The keys in view, row by row.
    pub rows: [[Option<HomeKey>; COLUMNS]; ROWS_IN_VIEW],
}

impl HomeView {
    /// Its title.
    pub const TITLE: &str = "Home";
}

/// A line in the list of messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageLine {
    /// The unit tells it.
    Unit(Message),
    /// The crew has written these words for itself.
    Crew(Text<REMINDER_PLACES>),
}

/// The list of messages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MessagesView {
    /// What they call the unit.
    pub name: &'static str,
    /// The messages in view.
    pub lines: [Option<MessageLine>; MESSAGES_IN_VIEW],
    /// How long the course beside the plan goes on, once it is close to its end.
    pub parallel_ends: Option<Seconds>,
}

impl MessagesView {
    /// Its title.
    pub const TITLE: &str = "Messages";
    /// The title of a message that the crew has written (190-02327-03 Rev. H, "Pilot-specified
    /// Advisories").
    pub const OF_THE_CREW: &str = "SCHEDULED MESSAGE";
}

impl Navigator {
    /// The page that is shown, unless it is the start picture.
    pub(super) fn page_view(&self) -> Option<PageView> {
        Some(match self.shown() {
            Page::Start(StartPage::Copyright) | Page::Cleaning => return None,
            Page::Start(StartPage::Databases) => PageView::Databases(DatabasesView {
                software: self.setup.product.software,
                receiver_software: self.setup.product.receiver_software,
                lines: self.database_lines(),
            }),
            Page::Start(StartPage::Updates { chosen }) => {
                let mut lines = [None; DATABASES];
                let offered = self.updates().into_iter().zip(chosen);
                for (line, (database, is_chosen)) in lines.iter_mut().zip(offered) {
                    *line = database.map(|database| UpdateLine {
                        database: self.line(&database),
                        is_chosen,
                    });
                }
                PageView::Updates(UpdatesView { lines })
            }
            Page::Start(StartPage::SelfTest) => PageView::SelfTest(self.self_test()),
            Page::Fuel(field, entry) => PageView::Number(NumberView {
                field,
                entry,
                unit: self.memory.settings.units.fuel,
                has_capacities: field == FuelField::OnBoard,
            }),
            Page::Capacities => PageView::Capacities(CapacitiesView {
                full: self.fuel_key(FuelField::Full),
                tabs: self.fuel_key(FuelField::Tabs),
            }),
            Page::Home(scroll) => {
                let first = scroll.first(HomeKey::ALL.len() / COLUMNS, ROWS_IN_VIEW);
                let mut keys = HomeKey::ALL.into_iter().skip(first * COLUMNS);
                PageView::Home(HomeView {
                    rows: core::array::from_fn(|_| core::array::from_fn(|_| keys.next())),
                })
            }
            Page::Messages(scroll) => {
                let messages = &self.session.messages;
                let first = scroll.first(messages.count(), MESSAGES_IN_VIEW);
                let mut shown = messages.from(first).map(|told| match told {
                    Told::Unit(message) => MessageLine::Unit(message),
                    Told::Crew(place) => MessageLine::Crew(self.words_of(usize::from(place))),
                });
                PageView::Messages(MessagesView {
                    name: self.setup.product.short_name,
                    lines: core::array::from_fn(|_| shown.next()),
                    parallel_ends: self.parallel_end().map(|end| end.left),
                })
            }
            Page::Plan(page) => PageView::Planning(self.plan_page(page)),
            Page::Guidance(page) => PageView::Guidance(self.guidance_view(page)),
            Page::Info(page) => PageView::Info(self.info_view(page)),
            Page::Nearest(page) => PageView::Nearest(self.nearest_view(page)),
            Page::Procedures(page) => PageView::Procedures(self.procedures_view(page)),
            Page::Map(page) => PageView::Map(self.map_view(page)),
            Page::Utilities(page) => PageView::Utilities(self.utilities_view(page)),
            Page::Hazards(page) => PageView::Hazards(self.hazards_view(page)),
            Page::User(page) => PageView::User(self.user_view(page)),
            page => return self.radio_page(page).or_else(|| self.system_page(page)),
        })
    }

    fn database_lines(&self) -> [Option<DatabaseLine>; DATABASES] {
        self.installed()
            .map(|place| place.map(|database| self.line(&database)))
    }

    pub(super) fn line(&self, database: &crate::database::Database) -> DatabaseLine {
        DatabaseLine {
            name: database.name,
            cycle: database.cycle,
            until: database.until,
            ink: if database.is_out_of_date(self.today()) {
                Ink::Amber
            } else {
                Ink::White
            },
        }
    }

    fn self_test(&self) -> SelfTestView {
        let track = self.course_output().and_then(|test| test.desired_track);
        SelfTestView {
            lines: [
                SelfTestLine::Word("LCDI", "Half Left"),
                SelfTestLine::Word("LFLG", "Out of View"),
                SelfTestLine::Word("VCDI", "Half Up"),
                SelfTestLine::Word("VFLG", "Out of View"),
                SelfTestLine::Word("TO/FROM", "To"),
                SelfTestLine::Word("ANNUN", "On"),
                SelfTestLine::Degrees("OBS", self.inputs.selected_course),
                SelfTestLine::Degrees("DTK", track),
            ],
            on_board: self.fuel_key(FuelField::OnBoard),
            flow: self.fuel_key(FuelField::Flow),
        }
    }

    fn fuel_key(&self, field: FuelField) -> FuelKey {
        FuelKey {
            field,
            value: self.fuel(field),
            unit: self.memory.settings.units.fuel,
        }
    }
}
