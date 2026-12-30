//! The System pages, and the keys on them.

use crate::choices::choices;
use crate::clock::TimeFormat;
use crate::field::{Field, FieldData, FieldFunction, FieldPage, FieldPlace, FieldTab};
use crate::fuel::FuelUnit;
use crate::map::{MapItem, MapPage};
use crate::number::NumberEntry;
use crate::pages::Page;
use crate::plan::{GuidancePage, PlanColumn, PlanPage};
use crate::satellites::Provider;
use crate::scroll::Scroll;
use crate::settings::{Airspace, CourseScale, Settings, SurfaceLimit};
use crate::units::{
    AltitudeUnit, DistanceUnit, NavAngle, PositionFormat, PressureUnit, TemperatureUnit,
};
use crate::view::LINES_IN_VIEW;

choices!(
    /// A key of the System page, in their order (NSY-001). Those of options are missing: none
    /// is known to be fitted.
    SystemKey {
        /// The versions and the databases.
        SystemStatus => "System Status",
        /// The satellites.
        GpsStatus => "GPS Status",
        /// The units that are connected.
        ExternalUnits => "External LRUs",
        /// Scale, time, airports, radios and keyboard.
        Setup => "Setup",
        /// The alerts.
        Alerts => "Alerts",
        /// The field at the right.
        UserFields => "User Fields",
        /// The units of the values.
        Units => "Units",
        /// The click of the keys.
        Audio => "Audio",
        /// The light of the picture.
        Backlight => "Backlight",
    }
);
choices!(
    /// A key that leads from one of the System pages to a page below it.
    SubKey {
        /// 'CDI' on the page 'Setup' (NSY-008).
        Course => "CDI",
        /// 'Date / Time' there.
        DateTime => "Date / Time",
        /// 'Nearest Airport' there.
        NearestAirport => "Nearest Airport",
        /// 'COM / NAV' there.
        Radios => "COM / NAV",
        /// 'System Info' on the page 'System Status' (NSY-003).
        SystemInfo => "System Info",
        /// The databases in use (NSY-004).
        ActiveDatabases => "Active",
        /// Those that wait on the card.
        StandbyDatabases => "Standby",
        /// Those that do not go together.
        Conflicts => "Conflicts",
        /// The providers of corrections, on the page 'GPS Status' (NGP-013).
        Providers => "SBAS",
        /// The kinds of airspace, on the page 'Alerts'.
        AirspaceOptions => "Airspace Alert Options",
    }
);

/// A System page without anything that is being entered on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemPage {
    /// One that a key of the System page leads to.
    Main(SystemKey),
    /// One below it.
    Sub(SubKey),
}

impl SystemPage {
    /// How many of its lines are in view at once, if they are a list that moves (fig. 15-7, 15-9
    /// and 15-41).
    pub const fn in_view(self) -> Option<usize> {
        match self {
            Self::Main(SystemKey::Units | SystemKey::ExternalUnits)
            | Self::Sub(SubKey::Providers) => Some(LINES_IN_VIEW),
            Self::Main(_) | Self::Sub(_) => None,
        }
    }
}

impl SubKey {
    /// The page on which the key stands.
    pub const fn stands_on(self) -> SystemKey {
        match self {
            Self::Course | Self::DateTime | Self::NearestAirport | Self::Radios => SystemKey::Setup,
            Self::SystemInfo | Self::ActiveDatabases | Self::StandbyDatabases | Self::Conflicts => {
                SystemKey::SystemStatus
            }
            Self::Providers => SystemKey::GpsStatus,
            Self::AirspaceOptions => SystemKey::Alerts,
        }
    }
}

/// A setting that is chosen from a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Setting {
    /// 'CDI Scale'.
    Scale,
    /// 'Time Format'.
    TimeFormat,
    /// 'Runway Surface'.
    Surface,
    /// Heights and vertical speeds.
    Altitude,
    /// Distances and speeds.
    Distance,
    /// Fuel.
    Fuel,
    /// 'Nav Angle'.
    NavAngle,
    /// 'Position Format'.
    Position,
    /// Pressures.
    Pressure,
    /// Temperatures.
    Temperature,
    /// What stands in a field, from one of the lists for it.
    Field(FieldPlace, FieldTab),
    /// What stands in a column beside the points of the plan, by its place.
    PlanColumn(usize),
    /// A line of the page 'Map Setup'.
    Map(MapItem),
}

impl Setting {
    /// The words of its list.
    pub fn words(self) -> &'static [&'static str] {
        match self {
            Self::Scale => CourseScale::WORDS,
            Self::TimeFormat => TimeFormat::WORDS,
            Self::Surface => SurfaceLimit::WORDS,
            Self::Altitude => AltitudeUnit::WORDS,
            Self::Distance => DistanceUnit::WORDS,
            Self::Fuel => FuelUnit::WORDS,
            Self::NavAngle => NavAngle::WORDS,
            Self::Position => PositionFormat::WORDS,
            Self::Pressure => PressureUnit::WORDS,
            Self::Temperature => TemperatureUnit::WORDS,
            Self::Field(_, tab) => tab.words(),
            Self::PlanColumn(_) => PlanColumn::WORDS,
            Self::Map(item) => item.words(),
        }
    }

    /// That of the field in the `place` on the page with the guidance, whose values come first.
    pub(crate) fn of_navigation(place: usize) -> Option<Self> {
        let place = FieldPlace::Navigation(place);
        place
            .is_there()
            .then_some(Self::Field(place, FieldTab::Data))
    }

    /// The page on which its key stands.
    pub(crate) fn stands_on(self) -> Page {
        Page::system(match self {
            Self::Field(FieldPlace::Navigation(_), _) => {
                return Page::Guidance(GuidancePage::Fields);
            }
            Self::Field(FieldPlace::Corner(_), _) => return Page::Map(MapPage::Corners),
            Self::PlanColumn(_) => return Page::Plan(PlanPage::Columns),
            Self::Map(item) => return Page::Map(MapPage::Setup(item.tab(), Scroll::default())),
            Self::Scale => SystemPage::Sub(SubKey::Course),
            Self::TimeFormat => SystemPage::Sub(SubKey::DateTime),
            Self::Surface => SystemPage::Sub(SubKey::NearestAirport),
            Self::Field(FieldPlace::Side, _) => SystemPage::Main(SystemKey::UserFields),
            Self::Altitude
            | Self::Distance
            | Self::Fuel
            | Self::NavAngle
            | Self::Position
            | Self::Pressure
            | Self::Temperature => SystemPage::Main(SystemKey::Units),
        })
    }

    /// The place in its list of the value that holds, if it is in it.
    pub(crate) fn chosen(self, settings: &Settings) -> Option<usize> {
        fn place<T: PartialEq>(all: &[T], chosen: &T) -> Option<usize> {
            all.iter().position(|one| one == chosen)
        }
        let units = &settings.units;
        match self {
            Self::Scale => place(CourseScale::ALL, &settings.scale),
            Self::TimeFormat => place(TimeFormat::ALL, &settings.time_format),
            Self::Surface => place(SurfaceLimit::ALL, &settings.nearest.surface),
            Self::Altitude => place(AltitudeUnit::ALL, &units.altitude),
            Self::Distance => place(DistanceUnit::ALL, &units.distance),
            Self::Fuel => place(FuelUnit::ALL, &units.fuel),
            Self::NavAngle => place(NavAngle::ALL, &units.angle),
            Self::Position => place(PositionFormat::ALL, &units.position),
            Self::Pressure => place(PressureUnit::ALL, &units.pressure),
            Self::Temperature => place(TemperatureUnit::ALL, &units.temperature),
            Self::Field(of, tab) => match (tab, settings.field_at(of)?) {
                (FieldTab::Data, Field::Data(data)) => place(FieldData::ALL, &data),
                (FieldTab::Function, Field::Function(function)) => {
                    place(FieldFunction::ALL, &function)
                }
                (FieldTab::Page, Field::Page(page)) => place(FieldPage::ALL, &page),
                _ => None,
            },
            Self::PlanColumn(of) => place(PlanColumn::ALL, settings.plan_columns.get(of)?),
            Self::Map(item) => item.place(settings.map),
        }
    }

    /// Puts the `place`-th value of the list into `settings`. Whether there is one.
    pub(crate) fn put(self, settings: &mut Settings, place: usize) -> bool {
        fn set<T: Copy>(setting: &mut T, all: &[T], place: usize) -> bool {
            let chosen = all.get(place);
            if let Some(chosen) = chosen {
                *setting = *chosen;
            }
            chosen.is_some()
        }
        let units = &mut settings.units;
        match self {
            Self::Scale => set(&mut settings.scale, CourseScale::ALL, place),
            Self::TimeFormat => set(&mut settings.time_format, TimeFormat::ALL, place),
            Self::Surface => set(&mut settings.nearest.surface, SurfaceLimit::ALL, place),
            Self::Altitude => set(&mut units.altitude, AltitudeUnit::ALL, place),
            Self::Distance => set(&mut units.distance, DistanceUnit::ALL, place),
            Self::Fuel => set(&mut units.fuel, FuelUnit::ALL, place),
            Self::NavAngle => set(&mut units.angle, NavAngle::ALL, place),
            Self::Position => set(&mut units.position, PositionFormat::ALL, place),
            Self::Pressure => set(&mut units.pressure, PressureUnit::ALL, place),
            Self::Temperature => set(&mut units.temperature, TemperatureUnit::ALL, place),
            Self::Field(of, tab) => match (settings.field_at_mut(of), tab.field(place)) {
                (Some(content), Some(field)) if of.takes(tab) => {
                    *content = field;
                    true
                }
                _ => false,
            },
            Self::PlanColumn(of) => {
                let column = settings.plan_columns.get_mut(of);
                column.is_some_and(|column| set(column, PlanColumn::ALL, place))
            }
            Self::Map(item) => item.held(&mut settings.map).put(place),
        }
    }
}

/// A key that switches something, or goes on to the next of a few values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Switch {
    /// 'Include User Airports'.
    IncludeOwnAirports,
    /// 'COM Channel Spacing'.
    Spacing,
    /// 'Reverse Frequency Lookup'.
    StationNames,
    /// 'Link to COM VOL' (sec. 15.4.4.3).
    SidetoneLink,
    /// 'Keyboard'.
    Keyboard,
    /// 'Arrival'.
    Arrival,
    /// The alerts of a kind of airspace.
    Airspace(Airspace),
    /// A provider of corrections.
    Provider(Provider),
    /// 'Restore Defaults' of the field at the right.
    UsualField,
    /// 'ILS CDI Capture'.
    LocalizerCapture,
    /// 'External FPL XFILL'.
    TakesPlans,
}

impl Switch {
    pub(crate) const fn stands_on(self) -> SystemPage {
        match self {
            Self::IncludeOwnAirports => SystemPage::Sub(SubKey::NearestAirport),
            Self::Spacing | Self::StationNames | Self::SidetoneLink => {
                SystemPage::Sub(SubKey::Radios)
            }
            Self::Keyboard | Self::TakesPlans => SystemPage::Main(SystemKey::Setup),
            Self::Arrival => SystemPage::Main(SystemKey::Alerts),
            Self::Airspace(_) => SystemPage::Sub(SubKey::AirspaceOptions),
            Self::Provider(_) => SystemPage::Sub(SubKey::Providers),
            Self::UsualField => SystemPage::Main(SystemKey::UserFields),
            Self::LocalizerCapture => SystemPage::Sub(SubKey::Course),
        }
    }
}

/// A setting that is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Amount {
    /// 'Local Offset', as hours and two figures of minutes: 530 is five and a half hours.
    LocalOffset,
    /// 'Minimum Runway Length', feet, or metres where those are chosen.
    RunwayLength,
    /// 'Proximity', nautical miles.
    Proximity,
    /// 'Altitude Buffer' of the alerts for airspace, feet.
    AltitudeBuffer,
    /// 'Magnetic Variation', degrees.
    Variation,
}

impl Amount {
    pub(crate) const fn stands_on(self) -> SystemPage {
        match self {
            Self::LocalOffset => SystemPage::Sub(SubKey::DateTime),
            Self::RunwayLength => SystemPage::Sub(SubKey::NearestAirport),
            Self::Proximity => SystemPage::Main(SystemKey::Alerts),
            Self::AltitudeBuffer => SystemPage::Sub(SubKey::AirspaceOptions),
            Self::Variation => SystemPage::Main(SystemKey::Units),
        }
    }

    /// Whether it lies on one of two sides: behind or ahead of UTC, west or east.
    pub const fn has_sides(self) -> bool {
        matches!(self, Self::LocalOffset | Self::Variation)
    }

    /// Its keypad, on which `now` stands.
    pub(crate) const fn entry(self, now: f64) -> NumberEntry {
        let now = Some(now);
        match self {
            Self::LocalOffset => NumberEntry::of_time(now, 2),
            Self::RunwayLength => NumberEntry::new(now, [5, 0]),
            Self::Proximity => NumberEntry::new(now, [2, 1]),
            Self::AltitudeBuffer => NumberEntry::new(now, [4, 0]),
            Self::Variation => NumberEntry::new(now, [3, 0]),
        }
    }
}
