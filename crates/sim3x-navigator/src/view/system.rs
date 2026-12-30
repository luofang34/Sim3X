//! What stands on the System pages.

use sim3x_lines::ComSpacing;

use crate::clock::Clock;
use crate::database::{Databases, waiting};
use crate::field::{Field, FieldValue};
use crate::home::{COLUMNS, ROWS_IN_VIEW};
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::Page;
use crate::place::WrittenAngle;
use crate::satellites::{Provider, Quality, SATELLITES, Satellite, Solution};
use crate::settings::Airspace;
use crate::system::{Amount, Setting, SubKey, Switch, SystemKey, SystemPage};
use crate::text::Text;
use crate::units::{AltitudeUnit, NavAngle};
use crate::view::LINES_IN_VIEW;
use crate::view::page::{DatabaseLine, PageView};

/// Values of a list in view at once: as many as other rows (fig. 4-55, 15-22 and 15-43), and all
/// four of the list of the surfaces, whose rows are lower (fig. 15-26).
const CHOICES_IN_VIEW: usize = 4;
/// Lines that a page has at most.
const LINES: usize = 8;

/// The System page (NSY-001).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemView {
    /// The keys in view, row by row.
    pub rows: [[Option<SystemKey>; COLUMNS]; ROWS_IN_VIEW],
}

/// One of the pages behind it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettingsView {
    /// Which. Its title is the name of its key.
    pub page: SystemPage,
    /// What stands on it. Of a list that is [longer](SystemPage::in_view) those in view.
    pub lines: [Option<Line>; LINES],
}

/// Something on a System page. What is a key holds the touch that it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Line {
    /// A key that leads to a page.
    Page(SubKey),
    /// A key with the value that holds, which opens a list.
    Choice(Setting, &'static str, &'static str),
    /// A key that switches something on, with its bar (NUN-020).
    Switch(Switch, &'static str, bool),
    /// A key that goes on to the next value.
    Next(Switch, &'static str, &'static str),
    /// 'Restore Defaults', under words that tell the crew to touch the field at the right
    /// (fig. 15-39).
    Restore,
    /// A key with a number, which opens a keypad. The last tells whether it can be edited.
    Amount(Amount, &'static str, f64, bool),
    /// A level in percent between two arrows, and whether each of them does anything.
    Level(&'static str, i16, [bool; 2]),
    /// A light in percent that nobody can set. None if it is not known.
    Light(Option<u8>),
    /// Date and time, or dashes (NSY-020).
    Clock(Option<Clock>),
    /// A name with words. On the page about the unit the first two are its own, and the others
    /// the versions of what works in it (fig. 15-5).
    Words(&'static str, &'static str),
    /// A connected unit, with a green check mark while it answers and a red cross while it does
    /// not (NSY-005).
    Unit(&'static str, bool),
    /// A database.
    Database(DatabaseLine),
}

/// The list of values of a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChoiceView {
    /// The setting.
    pub setting: Setting,
    /// Those in view: the place in the whole list, the words, and whether it is the one that
    /// holds.
    pub lines: [Option<(usize, &'static str, bool)>; CHOICES_IN_VIEW],
}

impl Setting {
    /// How many values of its list are in view at once.
    pub const fn in_view(self) -> usize {
        match self {
            Self::Surface => CHOICES_IN_VIEW,
            _ => LINES_IN_VIEW,
        }
    }
}

/// The keypad for a setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmountView {
    /// The setting.
    pub amount: Amount,
    /// The number.
    pub entry: NumberEntry,
    /// It lies behind UTC, or west. None where it has no sides.
    pub is_minus: Option<bool>,
}

/// The page with the satellites (NGP-001).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpsStatusView {
    /// The state of the solution.
    pub solution: Solution,
    /// Latitude and longitude.
    pub position: Option<[WrittenAngle; 2]>,
    /// How good it is.
    pub quality: Option<Quality>,
    /// The phase of flight, while there is guidance.
    pub phase: Option<Text<8>>,
    /// The satellites, for the sky view and the bars.
    pub satellites: [Option<Satellite>; SATELLITES],
}

/// The field at the right, or one on the page with the guidance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldView {
    /// What it holds.
    pub field: Field,
    /// The value. None stands for dashes.
    pub value: Option<FieldValue>,
}

impl Navigator {
    /// What stands on `page` if it is one of the System pages.
    pub(super) fn system_page(&self, page: Page) -> Option<PageView> {
        Some(match page {
            Page::System(scroll) => {
                let rows = SystemKey::ALL.len().div_ceil(COLUMNS);
                let first = scroll.first(rows, ROWS_IN_VIEW);
                let mut keys = SystemKey::ALL.iter().copied().skip(first * COLUMNS);
                PageView::System(SystemView {
                    rows: core::array::from_fn(|_| core::array::from_fn(|_| keys.next())),
                })
            }
            Page::Settings(SystemPage::Main(SystemKey::GpsStatus), _) => {
                PageView::GpsStatus(self.gps_status())
            }
            Page::Settings(page, scroll) => {
                let lines = self.settings_lines(page).into_iter().flatten();
                let in_view = page.in_view().unwrap_or(LINES);
                let first = scroll.first(lines.clone().count(), in_view);
                PageView::Settings(SettingsView {
                    page,
                    lines: filled(lines.skip(first).take(in_view)),
                })
            }
            Page::Choice(setting, scroll) => {
                let words = setting.words();
                let chosen = setting.chosen(&self.memory.settings);
                let in_view = setting.in_view();
                let first = scroll.first(words.len(), in_view);
                let mut shown = words.iter().enumerate().skip(first).take(in_view);
                PageView::Choice(ChoiceView {
                    setting,
                    lines: core::array::from_fn(|_| {
                        let (place, words) = shown.next()?;
                        Some((place, *words, chosen == Some(place)))
                    }),
                })
            }
            Page::Amount(amount, entry, is_minus) => PageView::Amount(AmountView {
                amount,
                entry,
                is_minus: amount.has_sides().then_some(is_minus),
            }),
            _ => return None,
        })
    }

    fn settings_lines(&self, page: SystemPage) -> [Option<Line>; LINES] {
        match page {
            SystemPage::Main(key) => self.main_lines(key),
            SystemPage::Sub(key) => self.sub_lines(key),
        }
    }

    /// How many lines `page` has and how many are in view, if they are a list that moves. None of
    /// either if they are not.
    pub(crate) fn settings_rows(&self, page: SystemPage) -> [usize; 2] {
        page.in_view().map_or([0; 2], |in_view| {
            [self.settings_lines(page).iter().flatten().count(), in_view]
        })
    }

    fn gps_status(&self) -> GpsStatusView {
        let report = self.position();
        let satellites = &self.inputs.satellites;
        let is_silent = self.inputs.faults.satellites.is_silent;
        GpsStatusView {
            solution: self.solution(),
            position: report.map(|report| self.written(report.latitude, report.longitude)),
            quality: satellites.quality.filter(|_| report.is_some()),
            phase: self.phase(),
            satellites: if is_silent {
                [None; SATELLITES]
            } else {
                satellites.seen
            },
        }
    }

    fn main_lines(&self, key: SystemKey) -> [Option<Line>; LINES] {
        let settings = &self.memory.settings;
        match key {
            SystemKey::SystemStatus => filled([
                Line::Page(SubKey::SystemInfo),
                Line::Page(SubKey::ActiveDatabases),
                Line::Page(SubKey::StandbyDatabases),
                Line::Page(SubKey::Conflicts),
            ]),
            // It has a view of its own.
            SystemKey::GpsStatus => [None; LINES],
            SystemKey::ExternalUnits => {
                let units = self.setup.connected.iter().zip(self.inputs.answers);
                filled(
                    units.filter_map(|(name, answers)| name.map(|name| Line::Unit(name, answers))),
                )
            }
            SystemKey::Setup => self.setup_lines(),
            SystemKey::Alerts => filled([
                Line::Switch(Switch::Arrival, "Arrival", settings.alerts.arrival),
                self.amount_line(Amount::Proximity, "Proximity"),
                Line::Page(SubKey::AirspaceOptions),
            ]),
            SystemKey::UserFields => filled([Line::Restore]),
            SystemKey::Units => self.unit_lines(),
            SystemKey::Audio => {
                let click = settings.click;
                let arrows = [click > 0, click < 100];
                filled([Line::Level("Click Volume", i16::from(click), arrows)])
            }
            SystemKey::Backlight => {
                let (offset, light) = (settings.light_offset, self.light());
                let can_set = self.inputs.light.dimmer.is_none();
                let arrows = [can_set && offset > -10, can_set && offset < 100];
                filled([
                    Line::Light(light.map(|light| (light * 100.0 + 0.5) as u8)),
                    Line::Level("Manual Offset", i16::from(offset), arrows),
                ])
            }
        }
    }

    fn amount_line(&self, amount: Amount, name: &'static str) -> Line {
        let is_own = self.memory.settings.units.angle == NavAngle::User;
        let can_edit = amount != Amount::Variation || is_own;
        Line::Amount(amount, name, self.amount(amount), can_edit)
    }

    fn choice_line(&self, setting: Setting, name: &'static str) -> Line {
        let chosen = setting.chosen(&self.memory.settings);
        let words = chosen.and_then(|place| setting.words().get(place));
        Line::Choice(setting, name, words.copied().unwrap_or_default())
    }

    /// The figures have no unit with a display. That the key for its plans stands where fig. 15-20
    /// has the one for a second navigator is assumed.
    fn setup_lines(&self) -> [Option<Line>; LINES] {
        let keyboard = self.memory.settings.keyboard.as_str();
        let plans = Line::Switch(Switch::TakesPlans, "External FPL XFILL", self.takes_plans());
        let lines = [
            Some(Line::Page(SubKey::Course)),
            Some(Line::Page(SubKey::DateTime)),
            Some(Line::Page(SubKey::NearestAirport)),
            Some(Line::Page(SubKey::Radios)),
            self.setup.takes_plans.map(|_| plans),
            Some(Line::Next(Switch::Keyboard, "Keyboard", keyboard)),
        ];
        filled(lines.into_iter().flatten())
    }

    /// In the order of fig. 15-41 and 15-44. That the pressure and the temperature follow is
    /// assumed: they do in the table of the guide.
    fn unit_lines(&self) -> [Option<Line>; LINES] {
        filled([
            self.choice_line(Setting::Altitude, "Altitude/Vertical Speed"),
            self.choice_line(Setting::Distance, "Distance/Speed"),
            self.choice_line(Setting::Fuel, "Fuel"),
            self.amount_line(Amount::Variation, "Magnetic Variation"),
            self.choice_line(Setting::NavAngle, "NAV Angle"),
            self.choice_line(Setting::Position, "Position Format"),
            self.choice_line(Setting::Pressure, "Pressure"),
            self.choice_line(Setting::Temperature, "Temperature"),
        ])
    }

    fn sub_lines(&self, key: SubKey) -> [Option<Line>; LINES] {
        let settings = &self.memory.settings;
        let product = &self.setup.product;
        match key {
            SubKey::Course => filled([
                self.choice_line(Setting::Scale, "CDI Scale"),
                Line::Next(
                    Switch::LocalizerCapture,
                    "ILS CDI Capture",
                    settings.localizer.as_str(),
                ),
            ]),
            SubKey::DateTime => filled([
                Line::Clock(self.clock()),
                self.amount_line(Amount::LocalOffset, "Local Offset"),
                self.choice_line(Setting::TimeFormat, "Time Format"),
            ]),
            SubKey::NearestAirport => {
                let includes_own = settings.nearest.includes_own;
                let own = Switch::IncludeOwnAirports;
                filled([
                    self.choice_line(Setting::Surface, "Runway Surface"),
                    self.amount_line(Amount::RunwayLength, "Minimum Runway Length"),
                    Line::Switch(own, "Include User Airports", includes_own),
                ])
            }
            SubKey::Radios => self.radio_lines(),
            SubKey::SystemInfo => {
                let own = [
                    ("Serial Number", product.serial),
                    ("System ID", product.system),
                    ("Main Software Version", product.software),
                    ("GPS / WAAS Software Version", product.receiver_software),
                ];
                let all = own.into_iter().chain(product.parts.iter().copied());
                filled(all.map(|(name, words)| Line::Words(name, words)))
            }
            SubKey::ActiveDatabases => self.database_page(&self.installed()),
            SubKey::StandbyDatabases => {
                self.database_page(&waiting(&self.memory.databases, self.inputs.card))
            }
            SubKey::Conflicts => self.database_page(&self.inputs.conflicts),
            SubKey::Providers => filled(Provider::ALL.iter().map(|provider| {
                let switch = Switch::Provider(*provider);
                Line::Switch(switch, provider.as_str(), settings.uses(*provider))
            })),
            SubKey::AirspaceOptions => {
                let kinds = Airspace::ALL.iter().map(|airspace| {
                    let is_on = settings.alerts.has_airspace(*airspace);
                    Line::Switch(Switch::Airspace(*airspace), airspace.as_str(), is_on)
                });
                let buffer = self.amount_line(Amount::AltitudeBuffer, "Altitude Buffer");
                filled(kinds.chain([buffer]))
            }
        }
    }

    fn database_page(&self, databases: &Databases) -> [Option<Line>; LINES] {
        let databases = databases.iter().flatten();
        filled(databases.map(|database| Line::Database(self.line(database))))
    }

    fn radio_lines(&self) -> [Option<Line>; LINES] {
        let settings = &self.memory.settings;
        let spacing = match settings.spacing {
            ComSpacing::Wide => "25.0 kHz",
            ComSpacing::Narrow => "8.33 kHz",
        };
        let offset = settings.sidetone_offset;
        let link = Line::Switch(
            Switch::SidetoneLink,
            "Link to COM VOL",
            settings.sidetone_linked,
        );
        let level = Line::Level(
            "Sidetone Offset",
            i16::from(offset),
            [offset > -10, offset < 10],
        );
        let own = [
            Some(Line::Next(Switch::Spacing, "COM Channel Spacing", spacing)),
            Some(Line::Switch(
                Switch::StationNames,
                "Reverse Frequency Lookup",
                settings.names_stations,
            )),
            self.setup.sidetone.map(|_| link),
            self.setup.sidetone.map(|_| level),
        ];
        filled(own.into_iter().flatten())
    }
}

impl AmountView {
    /// The unit of the number.
    pub const fn unit(amount: Amount, heights: AltitudeUnit) -> &'static str {
        match (amount, heights) {
            (Amount::LocalOffset, _) => "HHMM",
            (Amount::Proximity, _) => "NM",
            (Amount::Variation, _) => "\u{b0}",
            (Amount::RunwayLength, AltitudeUnit::Metres) => "M",
            (Amount::RunwayLength | Amount::AltitudeBuffer, _) => "FT",
        }
    }
}

fn filled(lines: impl IntoIterator<Item = Line>) -> [Option<Line>; LINES] {
    let mut lines = lines.into_iter();
    core::array::from_fn(|_| lines.next())
}
