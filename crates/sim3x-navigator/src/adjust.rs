//! Working the System pages.

use sim3x_lines::{ComSpacing, Refused};

use crate::action::Touch;
use crate::field::{Field, FieldPage, FieldPlace, FieldTab};
use crate::frequency::Side;
use crate::home::{DescentPage, FuelPage, ReminderPage, TripPlanPage, UtilityPage};
use crate::info::InfoPage;
use crate::map::MapPage;
use crate::navigator::Navigator;
use crate::nearest::{NearestList, NearestPage};
use crate::number::NumberEntry;
use crate::pages::{Page, Pages};
use crate::plan::{GuidancePage, PlanPage, WaypointKind};
use crate::procedures::{ProcedureKind, ProcedurePage};
use crate::scroll::Scroll;
use crate::settings::{CourseScale, Keyboard, LocalizerCapture};
use crate::system::{Amount, Setting, SubKey, Switch, SystemKey, SystemPage};
use crate::units::{NavAngle, PositionFormat};
use crate::view::Notice;

/// The page with the guidance.
const GUIDANCE: Page = Page::Guidance(GuidancePage::Shown);
/// The page with the map.
const MAP: Page = Page::Map(MapPage::Shown);

/// A touch on an arrow, percent. Assumed (NSY-043, NSY-044).
const ARROW_STEP: i32 = 5;
/// A touch on a sidetone offset arrow, percent (sec. 15.4.4.3).
const SIDETONE_STEP: i32 = 1;
/// The offset of the light, percent (NSY-044).
const LIGHT_OFFSET: [i32; 2] = [-10, 100];
/// The offset of the COM sidetone, percent (sec. 15.4.4.3).
const SIDETONE_OFFSET: [i32; 2] = [-10, 10];

impl Navigator {
    /// A touch that belongs to the System pages.
    pub(crate) fn touch_system(&mut self, touch: Touch) -> Result<(), Refused> {
        match touch {
            Touch::System(key) => match self.session.pages.shown {
                Page::System(_) => self.open_page(SystemPage::Main(key)),
                _ => Err(Refused::KeyInhibited),
            },
            Touch::Sub(key) => {
                self.stand_on(Page::system(SystemPage::Main(key.stands_on())))?;
                self.open_page(SystemPage::Sub(key))
            }
            Touch::Setting(setting) => self.open_choice(setting),
            Touch::Tab(tab) => self.turn_tab(tab),
            Touch::Choice(place) => self.take_choice(place),
            Touch::Switch(switch) => self.switch(switch),
            Touch::Amount(amount) => self.open_amount(amount),
            Touch::OtherSide => match &mut self.session.pages.shown {
                Page::Amount(amount, _, is_minus) if amount.has_sides() => {
                    *is_minus = !*is_minus;
                    Ok(())
                }
                Page::Utilities(page) => {
                    let side = page.side_mut().ok_or(Refused::KeyInhibited)?;
                    *side = !*side;
                    Ok(())
                }
                _ => Err(Refused::KeyInhibited),
            },
            Touch::Arrow { is_up } => self.touch_arrow(is_up),
            Touch::Field => self.touch_field(),
            _ => self.touch_radio(touch),
        }
    }

    fn open_page(&mut self, page: SystemPage) -> Result<(), Refused> {
        self.session.pages.open(Page::system(page));
        Ok(())
    }

    /// Whether `page` is the one that is shown, however far its list was moved.
    fn stand_on(&self, page: Page) -> Result<(), Refused> {
        let is_shown = match (self.session.pages.shown, page) {
            (Page::Settings(shown, _), Page::Settings(page, _)) => shown == page,
            (Page::Map(MapPage::Setup(shown, _)), Page::Map(MapPage::Setup(tab, _))) => {
                shown == tab
            }
            (shown, page) => shown == page,
        };
        if is_shown {
            Ok(())
        } else {
            Err(Refused::KeyInhibited)
        }
    }

    pub(crate) fn open_choice(&mut self, setting: Setting) -> Result<(), Refused> {
        self.stand_on(setting.stands_on())?;
        let scroll = Scroll::round(setting.chosen(&self.memory.settings));
        self.session.pages.open(Page::Choice(setting, scroll));
        Ok(())
    }

    /// Another list for a field.
    fn turn_tab(&mut self, to: FieldTab) -> Result<(), Refused> {
        let Page::Choice(Setting::Field(place, _), _) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        if !place.takes(to) {
            return Err(Refused::KeyInhibited);
        }
        let setting = Setting::Field(place, to);
        let scroll = Scroll::round(setting.chosen(&self.memory.settings));
        self.session.pages.shown = Page::Choice(setting, scroll);
        Ok(())
    }

    /// A value of the list that is shown, by its place in the whole list.
    fn take_choice(&mut self, place: usize) -> Result<(), Refused> {
        let Page::Choice(setting, _) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        let format = PositionFormat::ALL.get(place);
        if setting == Setting::Position && format.is_some_and(|format| !format.is_built()) {
            self.session.notice = Some(Notice::NotAvailable);
            return Err(Refused::KeyInhibited);
        }
        if !setting.put(&mut self.memory.settings, place) {
            return Err(Refused::KeyInhibited);
        }
        self.session.pages.back();
        Ok(())
    }

    /// The crew chooses the scale of the course indicator at another unit.
    pub fn choose_scale(&mut self, scale: CourseScale) {
        self.memory.settings.scale = scale;
    }

    /// It flies the plans that the display in the same panel shares.
    pub fn takes_plans(&self) -> bool {
        let new = self.setup.takes_plans;
        new.is_some_and(|new| self.memory.settings.takes_plans.unwrap_or(new))
    }

    fn switch(&mut self, switch: Switch) -> Result<(), Refused> {
        self.stand_on(Page::system(switch.stands_on()))?;
        let takes_plans = self.takes_plans();
        let settings = &mut self.memory.settings;
        let place = match switch {
            Switch::IncludeOwnAirports => Some(&mut settings.nearest.includes_own),
            Switch::StationNames => Some(&mut settings.names_stations),
            Switch::SidetoneLink => {
                self.setup.sidetone.ok_or(Refused::KeyInhibited)?;
                Some(&mut settings.sidetone_linked)
            }
            Switch::Arrival => Some(&mut settings.alerts.arrival),
            Switch::Airspace(airspace) => settings.alerts.airspace.get_mut(airspace as usize),
            Switch::Provider(provider) => settings.providers.get_mut(provider as usize),
            Switch::Spacing => {
                let spacing = &mut settings.spacing;
                *spacing = match spacing {
                    ComSpacing::Wide => ComSpacing::Narrow,
                    ComSpacing::Narrow => ComSpacing::Wide,
                };
                None
            }
            Switch::LocalizerCapture => {
                settings.localizer = match settings.localizer {
                    LocalizerCapture::Auto => LocalizerCapture::Manual,
                    LocalizerCapture::Manual => LocalizerCapture::Auto,
                };
                None
            }
            Switch::TakesPlans => {
                self.setup.takes_plans.ok_or(Refused::KeyInhibited)?;
                settings.takes_plans = Some(!takes_plans);
                None
            }
            Switch::UsualField => {
                settings.field = Field::default();
                None
            }
            Switch::Keyboard => {
                settings.keyboard = match settings.keyboard {
                    Keyboard::Abc => Keyboard::Qwerty,
                    Keyboard::Qwerty => Keyboard::Slider,
                    Keyboard::Slider => Keyboard::Abc,
                };
                None
            }
        };
        if let Some(is_on) = place {
            *is_on = !*is_on;
        }
        Ok(())
    }

    fn open_amount(&mut self, amount: Amount) -> Result<(), Refused> {
        self.stand_on(Page::system(amount.stands_on()))?;
        let units = &self.memory.settings.units;
        // The variation can be edited only while it is the crew's own (NSY-039).
        if amount == Amount::Variation && units.angle != NavAngle::User {
            return Err(Refused::KeyInhibited);
        }
        let value = self.amount(amount);
        let entry = amount.entry(value.abs());
        self.session
            .pages
            .open(Page::Amount(amount, entry, value < 0.0));
        Ok(())
    }

    /// The value of a typed setting as it is shown.
    pub(crate) fn amount(&self, amount: Amount) -> f64 {
        let settings = &self.memory.settings;
        match amount {
            Amount::LocalOffset => {
                let minutes = settings.offset_min;
                f64::from(minutes / 60 * 100 + minutes % 60)
            }
            Amount::RunwayLength => {
                f64::from(settings.nearest.length_ft) * settings.units.altitude.of_a_foot()
            }
            Amount::Proximity => f64::from(settings.alerts.proximity_tenths) / 10.0,
            Amount::AltitudeBuffer => f64::from(settings.alerts.buffer_ft),
            Amount::Variation => f64::from(settings.units.variation),
        }
    }

    /// A foot in the unit for heights and lengths.
    pub(crate) const fn foot(&self) -> f64 {
        self.memory.settings.units.altitude.of_a_foot()
    }

    /// A nautical mile in the unit for distances.
    pub(crate) const fn mile(&self) -> f64 {
        self.memory.settings.units.distance.of_a_mile()
    }

    /// 'Enter' on the keypad of a typed setting.
    pub(crate) fn enter_amount(
        &mut self,
        amount: Amount,
        entry: &NumberEntry,
        is_minus: bool,
    ) -> Result<(), Refused> {
        let value = entry.value().ok_or(Refused::KeyInhibited)?;
        self.put_amount(amount, value, if is_minus { -1 } else { 1 })?;
        self.session.pages.back();
        Ok(())
    }

    fn put_amount(&mut self, amount: Amount, value: f64, sign: i16) -> Result<(), Refused> {
        let settings = &mut self.memory.settings;
        let foot = settings.units.altitude.of_a_foot();
        let whole = (value + 0.5) as u32;
        match amount {
            Amount::LocalOffset => {
                let [hours, minutes] = [whole / 100, whole % 100];
                // The earth has no zone further away than 14 hours.
                if minutes > 59 || hours * 60 + minutes > 14 * 60 {
                    return Err(Refused::ValueOutOfRange);
                }
                settings.offset_min = sign * (hours * 60 + minutes) as i16;
            }
            Amount::RunwayLength => settings.nearest.length_ft = (value / foot + 0.5) as u32,
            Amount::Proximity => settings.alerts.proximity_tenths = (value * 10.0 + 0.5) as u32,
            Amount::AltitudeBuffer => settings.alerts.buffer_ft = whole,
            Amount::Variation => {
                if whole > 179 {
                    return Err(Refused::ValueOutOfRange);
                }
                settings.units.variation = sign * whole as i16;
            }
        }
        Ok(())
    }

    /// The two arrows of the pages 'Audio', 'Backlight' and 'COM / NAV'.
    fn touch_arrow(&mut self, is_up: bool) -> Result<(), Refused> {
        let shown = self.session.pages.shown;
        let has_dimmer = self.inputs.light.dimmer.is_some();
        let has_sidetone = self.setup.sidetone.is_some();
        let settings = &mut self.memory.settings;
        let (before, [least, most], step) = match shown {
            Page::Settings(SystemPage::Main(SystemKey::Audio), _) => {
                (i32::from(settings.click), [0, 100], ARROW_STEP)
            }
            // With a dimmer on the panel the crew cannot change it (NSY-045).
            Page::Settings(SystemPage::Main(SystemKey::Backlight), _) if !has_dimmer => {
                (i32::from(settings.light_offset), LIGHT_OFFSET, ARROW_STEP)
            }
            Page::Settings(SystemPage::Sub(SubKey::Radios), _) if has_sidetone => (
                i32::from(settings.sidetone_offset),
                SIDETONE_OFFSET,
                SIDETONE_STEP,
            ),
            _ => return Err(Refused::KeyInhibited),
        };
        let after = (before + if is_up { step } else { -step }).clamp(least, most);
        if after == before {
            return Err(Refused::KeyInhibited);
        }
        match shown {
            Page::Settings(SystemPage::Main(SystemKey::Audio), _) => {
                settings.click = u8::try_from(after).unwrap_or(settings.click);
            }
            Page::Settings(SystemPage::Sub(SubKey::Radios), _) => {
                settings.sidetone_offset = i8::try_from(after).unwrap_or(settings.sidetone_offset);
            }
            _ => settings.light_offset = i8::try_from(after).unwrap_or(settings.light_offset),
        }
        Ok(())
    }

    /// The field at the right: on the page 'User Fields' it opens its lists, and elsewhere it does
    /// what it holds (NSY-033).
    fn touch_field(&mut self) -> Result<(), Refused> {
        let setting = Setting::Field(FieldPlace::Side, FieldTab::Data);
        if self.stand_on(setting.stands_on()).is_ok() {
            return self.open_choice(setting);
        }
        if !self.session.is_started {
            return Err(Refused::KeyInhibited);
        }
        self.work_field(self.memory.settings.field)
    }

    /// Opens the page that a field leads to (NSY-036).
    pub(crate) fn open_field_page(&mut self, page: FieldPage) -> Result<(), Refused> {
        let opened = match page {
            FieldPage::Backlight => Page::system(SystemPage::Main(SystemKey::Backlight)),
            FieldPage::OwnFrequencies => Page::OwnList(Side::Com, Scroll::default()),
            FieldPage::FlightPlan => Page::Plan(PlanPage::List(None)),
            FieldPage::DefaultNavigation => GUIDANCE,
            FieldPage::Map => MAP,
            FieldPage::Utilities => Page::Utilities(UtilityPage::Menu(Scroll::default())),
            FieldPage::VerticalPlan => Page::Utilities(UtilityPage::Descent(DescentPage::Shown)),
            FieldPage::FuelPlan => Page::Utilities(UtilityPage::Fuel(FuelPage::Shown)),
            FieldPage::TripPlan => Page::Utilities(UtilityPage::TripPlan(TripPlanPage::Shown)),
            FieldPage::ScheduledMessages => {
                let list = ReminderPage::List(Scroll::default());
                Page::Utilities(UtilityPage::Reminders(list))
            }
            FieldPage::Nearest => Page::Nearest(NearestPage::Menu(Scroll::default())),
            FieldPage::NearestAirport => {
                let airports = NearestList::Kind(WaypointKind::Airport);
                Page::Nearest(NearestPage::Waypoints(airports, Scroll::default()))
            }
            FieldPage::Procedures => Page::Procedures(ProcedurePage::Overview(None)),
            FieldPage::Approach => return self.open_field_kind(ProcedureKind::Approach),
            FieldPage::Arrival => return self.open_field_kind(ProcedureKind::Arrival),
            FieldPage::Departure => return self.open_field_kind(ProcedureKind::Departure),
            FieldPage::WaypointInfo => Page::Info(InfoPage::Menu),
            FieldPage::Traffic => {
                Page::Hazards(crate::hazards::HazardPage::Traffic(Scroll::default()))
            }
            FieldPage::Terrain => {
                Page::Hazards(crate::hazards::HazardPage::Terrain(Scroll::default()))
            }
            FieldPage::Weather => {
                Page::Hazards(crate::hazards::HazardPage::Weather(Scroll::default()))
            }
            FieldPage::Services => {
                Page::Hazards(crate::hazards::HazardPage::Services(Scroll::default()))
            }
            FieldPage::Off => return Err(Refused::KeyInhibited),
            _ => {
                self.session.notice = Some(Notice::NotAvailable);
                return Err(Refused::KeyInhibited);
            }
        };
        self.leave_for_field_page();
        if self.session.pages.shown != opened {
            self.session.pages.open(opened);
        }
        Ok(())
    }

    /// The page for the procedures of `kind` depends on what is in the plan.
    fn open_field_kind(&mut self, kind: ProcedureKind) -> Result<(), Refused> {
        self.leave_for_field_page();
        self.open_kind(kind, None)
    }

    /// The way back leads Home, or over the page with the guidance or the map if the crew comes from
    /// there: another touch of the field cannot make it longer.
    fn leave_for_field_page(&mut self) {
        let shown = self.session.pages.shown;
        self.session.pages = Pages::first(Page::Home(Scroll::default()));
        if matches!(shown, GUIDANCE | MAP) {
            self.session.pages.open(shown);
        }
    }
}
