//! What a key or a touch does.

use sim3x_lines::Refused;

use crate::action::{Action, Key, Knob, Touch};
use crate::database::{DATABASES, Databases, install, updates};
use crate::day::Day;
use crate::fuel::FuelField;
use crate::home::{COLUMNS, HomeKey, ROWS_IN_VIEW, UtilityPage};
use crate::map::MapPage;
use crate::navigator::Navigator;
use crate::nearest::{NearestKey, NearestPage};
use crate::pages::{Page, Pages, Pending, StartPage};
use crate::plan::{CatalogPage, DirectTab, FindPage, GuidancePage, PLAN_IN_VIEW, Places, PlanPage};
use crate::procedures::ProcedurePage;
use crate::scroll::Scroll;
use crate::system::SystemKey;
use crate::user::UserPage;
use crate::view::{LINES_IN_VIEW, MESSAGES_IN_VIEW};

impl Navigator {
    /// Does `action`, whole or not at all.
    ///
    /// A key that has a second meaning when it is held does its first one when it is let go;
    /// that is assumed.
    ///
    /// # Errors
    ///
    /// [`Refused::UnitSilent`] without power, [`Refused::KeyInhibited`] if this does nothing
    /// now, and [`Refused::ValueOutOfRange`] for a number that cannot be set.
    pub fn act(&mut self, action: Action) -> Result<(), Refused> {
        let is_on = self.is_on();
        self.session.notice = None;
        match action {
            Action::Down(key) => self.session.keys.press(key, is_on),
            Action::Up(key) => {
                if self.session.keys.let_go(key) && is_on {
                    return self.press(key);
                }
            }
            Action::Touch(_) | Action::Turn(Knob::Large | Knob::Small, _)
                if is_on && self.is_cleaned() =>
            {
                return Err(Refused::KeyInhibited);
            }
            Action::Touch(touch) if is_on => {
                self.touch(touch)?;
                self.leave_failed_radio();
                self.follow_messages();
            }
            Action::Turn(knob, clicks) if is_on => self.turn(knob, clicks)?,
            Action::Ask(request) if is_on => self.ask(request)?,
            Action::Touch(_) | Action::Turn(..) | Action::Ask(_) => {}
        }
        if is_on {
            Ok(())
        } else {
            Err(Refused::UnitSilent)
        }
    }

    /// The crew cleans the screen, and only the key 'HOME' ends that (190-01004-03 Rev. P,
    /// sec. 14.7). The section speaks of touches; that the keys and knobs whose work nobody sees
    /// wait too, and the volume does not, is assumed.
    pub(crate) fn is_cleaned(&self) -> bool {
        self.session.pages.shown == Page::Cleaning
    }

    /// A key was pressed briefly.
    fn press(&mut self, key: Key) -> Result<(), Refused> {
        match key {
            Key::Home if self.session.is_started => {
                self.session.pages = Pages::first(Page::Home(Scroll::default()));
                Ok(())
            }
            Key::DirectTo | Key::SmallKnob if self.is_cleaned() => Err(Refused::KeyInhibited),
            // It needs the databases, as every way to a waypoint does.
            Key::DirectTo if self.session.is_started => {
                self.open_direct();
                Ok(())
            }
            // The same as 'Enter', where there is one (NUN-010), and nothing beneath a window.
            Key::SmallKnob if self.window().is_some() => Err(Refused::KeyInhibited),
            Key::SmallKnob if self.has_enter() => self.enter(),
            Key::SmallKnob if let Some(page) = self.direct_waypoint() => self.activate_direct(page),
            Key::SmallKnob => {
                let side = self.session.tuner.side.other();
                self.session.tuner.select(side);
                Ok(())
            }
            Key::VolumeKnob => self.press_volume_knob(),
            Key::Home | Key::DirectTo => Err(Refused::KeyInhibited),
        }
    }

    /// What stands under a window waits until that is answered, but for the radio; the latter is
    /// assumed.
    fn touch(&mut self, touch: Touch) -> Result<(), Refused> {
        match touch {
            Touch::Window(key) => self.answer_window(key),
            Touch::ActiveWindow => self.touch_system(touch),
            _ if self.window().is_some() => Err(Refused::KeyInhibited),
            Touch::Anywhere => self.leave_copyright(),
            Touch::Continue => self.go_on(),
            Touch::Back => self.go_back(),
            Touch::Messages => self.touch_messages(),
            Touch::Up => self.scroll(|scroll, rows, in_view| scroll.step(-1, rows, in_view)),
            Touch::Down => self.scroll(|scroll, rows, in_view| scroll.step(1, rows, in_view)),
            Touch::Drag(by) => self.scroll(|scroll, rows, in_view| {
                scroll.drag(by, rows, in_view);
                Ok(())
            }),
            Touch::Home(key) if matches!(self.session.pages.shown, Page::Home(_)) => {
                if self.open_from_home(key) {
                    Ok(())
                } else {
                    Err(Refused::KeyInhibited)
                }
            }
            Touch::Digit(digit) => self.type_digit(digit),
            Touch::Point => self.type_point(),
            Touch::Erase => self.erase(),
            Touch::Enter => self.enter(),
            Touch::Update => self.update(),
            Touch::Choose(place) => self.choose(place),
            Touch::FuelOnBoard => self.open_fuel(FuelField::OnBoard),
            Touch::FuelFlow => self.open_fuel(FuelField::Flow),
            Touch::FullCapacity => self.open_fuel(FuelField::Full),
            Touch::TabCapacity => self.open_fuel(FuelField::Tabs),
            Touch::Full => self.fill_with(FuelField::Full),
            Touch::Tabs => self.fill_with(FuelField::Tabs),
            Touch::SetCapacities => self.open_capacities(),
            Touch::Home(_) => Err(Refused::KeyInhibited),
            Touch::Plan(touch) => self.touch_plan(touch),
            Touch::Guidance(touch) => self.touch_guidance(touch),
            Touch::Info(touch) => self.touch_info(touch),
            Touch::Nearest(touch) => self.touch_nearest(touch),
            Touch::Procedures(touch) => self.touch_procedures(touch),
            Touch::Map(touch) => self.touch_map(touch),
            Touch::Utility(touch) => self.touch_utility(touch),
            Touch::User(touch) => self.touch_user(touch),
            _ => self.touch_system(touch),
        }
    }

    /// Opens what `key` of the Home page leads to. Whether there is such a page: those that
    /// are not built yet say so (NHM-006).
    pub(crate) fn open_from_home(&mut self, key: HomeKey) -> bool {
        match key {
            HomeKey::System => {
                self.session.pages.open(Page::System(Scroll::default()));
                true
            }
            HomeKey::FlightPlan => {
                self.open_plan();
                true
            }
            HomeKey::DefaultNavigation => {
                self.session.pages.open(Page::Guidance(GuidancePage::Shown));
                true
            }
            HomeKey::WaypointInfo => {
                self.open_info();
                true
            }
            HomeKey::Nearest => {
                self.open_nearest();
                true
            }
            HomeKey::Procedures => {
                self.open_procedures();
                true
            }
            HomeKey::Utilities => {
                let page = UtilityPage::Menu(Scroll::default());
                self.session.pages.open(Page::Utilities(page));
                true
            }
            HomeKey::Map => {
                self.session.pages.open(Page::Map(MapPage::Shown));
                true
            }
            HomeKey::Traffic => {
                let page = crate::hazards::HazardPage::Traffic(Scroll::default());
                self.session.pages.open(Page::Hazards(page));
                true
            }
            HomeKey::Terrain => {
                let page = crate::hazards::HazardPage::Terrain(Scroll::default());
                self.session.pages.open(Page::Hazards(page));
                true
            }
            HomeKey::Weather => {
                let page = crate::hazards::HazardPage::Weather(Scroll::default());
                self.session.pages.open(Page::Hazards(page));
                true
            }
            HomeKey::Services => {
                let page = crate::hazards::HazardPage::Services(Scroll::default());
                self.session.pages.open(Page::Hazards(page));
                true
            }
        }
    }

    /// The copyright page waits for a touch; that it does not go on by itself is assumed
    /// (NPW-005, NPW-006).
    fn leave_copyright(&mut self) -> Result<(), Refused> {
        if self.session.pages.shown != Page::Start(StartPage::Copyright) {
            return Err(Refused::KeyInhibited);
        }
        self.session.pages = Pages::first(Page::Start(StartPage::Databases));
        // The crew is asked before it sees the list; that everything is chosen at first is
        // assumed (NPW-012).
        let chosen = self.updates().map(|update| update.is_some());
        if chosen.contains(&true) {
            self.session
                .pages
                .open(Page::Start(StartPage::Updates { chosen }));
        }
        Ok(())
    }

    /// 'Continue' (NPW-011, NPW-026).
    fn go_on(&mut self) -> Result<(), Refused> {
        let next = match self.session.pages.shown {
            Page::Start(StartPage::Databases) => Page::Start(StartPage::SelfTest),
            Page::Start(StartPage::SelfTest) => {
                self.session.is_started = true;
                Page::Home(Scroll::default())
            }
            _ => return Err(Refused::KeyInhibited),
        };
        self.session.pages = Pages::first(next);
        Ok(())
    }

    pub(crate) fn go_back(&mut self) -> Result<(), Refused> {
        if self.leave_question() || self.session.pages.back() {
            Ok(())
        } else {
            Err(Refused::KeyInhibited)
        }
    }

    /// 'MSG' opens the list, and leaves it again (NMS-002, NMS-004). The start pages have no
    /// such key.
    fn touch_messages(&mut self) -> Result<(), Refused> {
        if !self.session.is_started {
            return Err(Refused::KeyInhibited);
        }
        if matches!(self.session.pages.shown, Page::Messages(_)) {
            return self.go_back();
        }
        self.session.pages.open(Page::Messages(Scroll::default()));
        Ok(())
    }

    /// Total rows and visible rows for sub-pages with dynamic row counts.
    fn paged_rows(&self) -> [usize; 2] {
        match self.session.pages.shown {
            Page::Utilities(page) => self.utility_rows(page),
            Page::Hazards(page) => self.hazard_rows(page),
            Page::Info(page) => self.info_rows(page),
            Page::Settings(page, _) => self.settings_rows(page),
            Page::Map(MapPage::Setup(tab, _)) => Self::map_rows(tab),
            _ => [0; 2],
        }
    }

    /// Moves the list that is shown, if there is one.
    fn scroll(
        &mut self,
        how: impl Fn(&mut Scroll, usize, usize) -> Result<(), Refused>,
    ) -> Result<(), Refused> {
        let messages = self.session.messages.count();
        let list = self.list().map_or(0, |(_, rows)| rows);
        let (plan, top) = (self.plan_rows(), self.plan_top());
        let found = self.places().map_or(0, Places::count);
        let direct = match self.session.pages.shown {
            Page::Plan(PlanPage::Direct(page)) => self.direct_rows(page.tab),
            _ => 0,
        };
        let (procedures, airways) = (self.procedure_rows(), self.airway_count());
        let [rows, in_view] = self.paged_rows();
        let (preview, (stored, stored_top)) = (
            self.preview_count(),
            (self.catalog_rows(), self.catalog_top()),
        );
        let (airspaces, own) = (self.airspaces().count(), self.user_count());
        match &mut self.session.pages.shown {
            Page::Home(scroll) => how(scroll, HomeKey::ALL.len() / COLUMNS, ROWS_IN_VIEW),
            Page::System(scroll) => {
                how(scroll, SystemKey::ALL.len().div_ceil(COLUMNS), ROWS_IN_VIEW)
            }
            Page::Utilities(page) => {
                let scroll = page.scroll_mut().ok_or(Refused::KeyInhibited)?;
                how(scroll, rows, in_view)
            }
            Page::Hazards(page) => how(page.scroll_mut(), rows, in_view),
            Page::Choice(setting, scroll) => how(scroll, setting.words().len(), setting.in_view()),
            Page::Messages(scroll) => how(scroll, messages, MESSAGES_IN_VIEW),
            Page::Recent(_, scroll)
            | Page::NearestFrequencies(_, scroll)
            | Page::Station(_, _, scroll)
            | Page::PlanFrequencies(_, scroll)
            | Page::OwnList(_, scroll)
            | Page::Nearest(NearestPage::Stations(_, scroll)) => how(scroll, list, LINES_IN_VIEW),
            Page::Plan(PlanPage::List(moved) | PlanPage::Stored(_, moved)) => {
                how(moved.get_or_insert(top), plan, PLAN_IN_VIEW)
            }
            Page::Plan(PlanPage::Direct(page)) if page.tab != DirectTab::Waypoint => {
                how(&mut page.scroll, direct, LINES_IN_VIEW)
            }
            Page::Plan(
                PlanPage::Several(_, scroll) | PlanPage::Find(_, FindPage::List(.., scroll)),
            )
            | Page::Nearest(NearestPage::Waypoints(_, scroll)) => how(scroll, found, LINES_IN_VIEW),
            Page::Plan(PlanPage::AirwayList(.., scroll)) => how(scroll, airways, LINES_IN_VIEW),
            Page::Plan(PlanPage::Preview(page)) => {
                let in_view = page.rows_in_view();
                how(&mut page.scroll, preview, in_view)
            }
            Page::Plan(PlanPage::Catalog(CatalogPage::List(moved))) => {
                how(moved.get_or_insert(stored_top), stored, PLAN_IN_VIEW)
            }
            Page::Nearest(NearestPage::Airspaces(scroll)) => how(scroll, airspaces, LINES_IN_VIEW),
            Page::Nearest(NearestPage::Menu(scroll)) => {
                let menu_rows = NearestKey::ALL.len().div_ceil(COLUMNS);
                how(scroll, menu_rows, ROWS_IN_VIEW)
            }
            Page::Info(info) if in_view > 0 => how(
                info.scroll_mut().ok_or(Refused::KeyInhibited)?,
                rows,
                in_view,
            ),
            Page::Settings(_, scroll) | Page::Map(MapPage::Setup(_, scroll)) if in_view > 0 => {
                how(scroll, rows, in_view)
            }
            Page::Procedures(ProcedurePage::List(_, scroll)) => {
                how(scroll, procedures, LINES_IN_VIEW)
            }
            Page::User(UserPage::List(scroll)) => how(scroll, own, LINES_IN_VIEW),
            _ => Err(Refused::KeyInhibited),
        }
    }

    fn type_digit(&mut self, digit: u8) -> Result<(), Refused> {
        match &mut self.session.pages.shown {
            Page::Fuel(_, entry) | Page::Amount(_, entry, _) => entry.digit(digit),
            Page::Plan(PlanPage::Number(_, entry))
            | Page::Guidance(GuidancePage::Course(entry))
            | Page::User(UserPage::Number(_, entry))
            | Page::Procedures(ProcedurePage::Channel(_, entry)) => entry.digit(digit),
            Page::Utilities(page) => page.entry_mut().ok_or(Refused::KeyInhibited)?.digit(digit),
            Page::User(UserPage::Coordinates(entry)) => entry.digit(digit),
            Page::Dial(dial) if dial.asks.is_none() => dial.entry.digit(digit),
            _ => Err(Refused::KeyInhibited),
        }
    }

    fn erase(&mut self) -> Result<(), Refused> {
        match &mut self.session.pages.shown {
            Page::Fuel(_, entry)
            | Page::Amount(_, entry, _)
            | Page::Procedures(ProcedurePage::Channel(_, entry)) => entry.erase(),
            Page::Dial(dial) if dial.asks.is_none() => dial.entry.erase(),
            Page::OwnName(_, entry) => entry.erase(),
            Page::Plan(PlanPage::Ident(page)) => page.entry.erase(),
            Page::Plan(PlanPage::Find(_, FindPage::Words(_, entry))) => entry.erase(),
            Page::User(UserPage::Name(entry)) => entry.erase(),
            Page::User(UserPage::Comment(entry)) => entry.erase(),
            Page::Plan(PlanPage::Number(_, entry))
            | Page::Guidance(GuidancePage::Course(entry))
            | Page::User(UserPage::Number(_, entry)) => {
                entry.erase();
            }
            Page::Utilities(page) => return page.erase(),
            _ => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    /// Not every keypad has a point.
    fn type_point(&mut self) -> Result<(), Refused> {
        match &mut self.session.pages.shown {
            Page::Fuel(_, entry)
            | Page::Amount(_, entry, _)
            | Page::Plan(PlanPage::Number(_, entry))
            | Page::User(UserPage::Number(_, entry)) => entry.point(),
            Page::Utilities(page) => page.entry_mut().ok_or(Refused::KeyInhibited)?.point(),
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// Whether the page that is shown has 'Enter'.
    pub(crate) const fn has_enter(&self) -> bool {
        matches!(
            self.session.pages.shown,
            Page::Fuel(..)
                | Page::Amount(..)
                | Page::Dial(_)
                | Page::OwnName(..)
                | Page::Own(..)
                | Page::Plan(
                    PlanPage::Ident(_)
                        | PlanPage::Number(..)
                        | PlanPage::Find(_, FindPage::Words(..))
                )
                | Page::Guidance(GuidancePage::Course(_))
                | Page::Procedures(ProcedurePage::Channel(..))
                | Page::User(
                    UserPage::Name(_)
                        | UserPage::Comment(_)
                        | UserPage::Number(..)
                        | UserPage::Coordinates(_),
                )
        ) || matches!(self.session.pages.shown, Page::Utilities(page) if page.has_enter())
    }

    /// 'Enter': takes what was entered and goes back.
    fn enter(&mut self) -> Result<(), Refused> {
        match self.session.pages.shown {
            Page::Fuel(field, entry) => self.enter_fuel(field, &entry),
            Page::Amount(amount, entry, is_minus) => self.enter_amount(amount, &entry, is_minus),
            Page::Dial(_) => self.confirm_or(Pending::Enter),
            Page::OwnName(_, entry) => self.take_own_name(entry.text()),
            Page::Own(side, draft) => self.store_own(side, draft),
            Page::Plan(PlanPage::Ident(page)) => self.enter_ident(page),
            Page::Plan(PlanPage::Find(purpose, FindPage::Words(source, entry))) => {
                self.enter_words(purpose, (source, entry))
            }
            Page::Plan(PlanPage::Number(number, entry)) => self.enter_plan_number(number, &entry),
            Page::Guidance(GuidancePage::Course(entry)) => self.hold_entered(&entry),
            Page::Procedures(ProcedurePage::Channel(..)) => self.enter_channel(),
            Page::Utilities(page) => self.enter_utility(page),
            Page::User(page) => self.enter_user(page),
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// The day as the clock of the receiver has it.
    pub(crate) fn today(&self) -> Option<Day> {
        self.inputs.satellites.clock.map(Day::of)
    }

    /// The databases that the page for updates offers.
    pub(crate) fn updates(&self) -> Databases {
        updates(
            &self.memory.databases,
            self.inputs.card,
            self.today(),
            self.session.offers_every_update,
        )
    }

    fn choose(&mut self, place: usize) -> Result<(), Refused> {
        let is_offered = self.updates().get(place).is_some_and(Option::is_some);
        match &mut self.session.pages.shown {
            Page::Start(StartPage::Updates { chosen }) if is_offered => {
                let choice = chosen.get_mut(place).ok_or(Refused::KeyInhibited)?;
                *choice = !*choice;
                Ok(())
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// 'Update' takes what is chosen from the card. That it takes no time is assumed.
    fn update(&mut self) -> Result<(), Refused> {
        let Page::Start(StartPage::Updates { chosen }) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        let offered = self.updates();
        let taken: [_; DATABASES] = core::array::from_fn(|place| {
            let is_chosen = chosen.get(place) == Some(&true);
            offered.get(place).copied().flatten().filter(|_| is_chosen)
        });
        if taken.iter().all(Option::is_none) {
            return Err(Refused::KeyInhibited);
        }
        for database in taken.into_iter().flatten() {
            install(&mut self.memory.databases, database);
        }
        self.go_back()
    }
}
