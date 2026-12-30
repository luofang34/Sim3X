//! What the crew sets on the System pages.

use serde::{Deserialize, Serialize};
use sim3x_lines::ComSpacing;

use crate::choices::choices;
use crate::clock::TimeFormat;
use crate::field::{Field, FieldPlace, NAVIGATION_FIELDS};
use crate::map::MapSetup;
use crate::plan::PlanColumn;
use crate::satellites::Provider;
use crate::units::Units;

choices!(
    /// The scale of the course indicator (NSY-009).
    CourseScale = Auto {
        /// 0.30 nautical miles.
        Third => "0.30 NM",
        /// One nautical mile.
        One => "1.00 NM",
        /// Two nautical miles.
        Two => "2.00 NM",
        /// By the phase of flight.
        Auto => "Auto",
    }
);

choices!(
    /// How the needle of the display comes from the course of the satellites to the localizer of
    /// an approach (sec. 15.4.1).
    LocalizerCapture {
        /// By itself, on the way to the final fix.
        Auto => "Auto Switch",
        /// With the key for the source.
        Manual => "Manual",
    }
);

impl CourseScale {
    /// The widest scale that any phase of flight may use, nautical miles. None on 'Auto'. How
    /// it goes with the phases is a matter of the plan (NSY-010 to NSY-015).
    pub const fn widest_nm(self) -> Option<f64> {
        match self {
            Self::Auto => None,
            Self::Third => Some(0.3),
            Self::One => Some(1.0),
            Self::Two => Some(2.0),
        }
    }
}

choices!(
    /// The surface that the runways of the nearest airports have (NSY-021).
    SurfaceLimit {
        /// Any.
        Any => "Any",
        /// Only hard ones.
        Hard => "Hard Only",
        /// Hard or soft ones.
        HardOrSoft => "Hard / Soft",
        /// Water.
        Water => "Water",
    }
);
choices!(
    /// The surface of a runway.
    Surface {
        /// Hard.
        Hard => "Hard",
        /// Soft.
        Soft => "Soft",
        /// Water.
        Water => "Water",
    }
);
choices!(
    /// The keyboard for names (NSY-025). Which one a new unit has is assumed.
    Keyboard {
        /// In the order of the alphabet.
        Abc => "ABC",
        /// In the order of a typewriter.
        Qwerty => "QWERTY",
        /// Five keys at a time.
        Slider => "Slider",
    }
);
choices!(
    /// Airspace whose alerts can be switched (NSY-029).
    Airspace {
        /// Class B, or a terminal area.
        ClassB => "Class B / TMA",
        /// Class C, or a control area.
        ClassC => "Class C / TCA",
        /// Class D.
        ClassD => "Class D",
        /// Restricted.
        Restricted => "Restricted",
        /// Military.
        Military => "MOA (Military)",
        /// Any other that is not prohibited.
        Other => "Other",
    }
);

/// Which airports are among the nearest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NearestAirports {
    /// The surface of their runways.
    pub surface: SurfaceLimit,
    /// The least length of a runway, feet. Zero admits every length (NSY-022).
    pub length_ft: u32,
    /// Airports that the crew has made are among them (NSY-023). That they are before anybody
    /// has chosen is assumed.
    pub includes_own: bool,
}

impl NearestAirports {
    /// Whether an airport with such a runway is one of them.
    pub fn admits(&self, surface: Surface, length_ft: u32, is_own: bool) -> bool {
        let fits = match self.surface {
            SurfaceLimit::Any => true,
            SurfaceLimit::Hard => surface == Surface::Hard,
            SurfaceLimit::HardOrSoft => surface != Surface::Water,
            SurfaceLimit::Water => surface == Surface::Water,
        };
        fits && length_ft >= self.length_ft && (self.includes_own || !is_own)
    }
}

/// The alerts. Those for airspace are off in a new unit, and their buffer is 200 ft, as in a
/// sister unit (190-02046-01 Rev. A, "Airspace Alerts" and fig. 5-78). That the one before the
/// destination is off in it, without a distance, is assumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alerts {
    /// The one before the destination is on (NSY-028).
    pub arrival: bool,
    /// Its distance, tenths of a nautical mile (NSY-048).
    pub proximity_tenths: u32,
    /// Those for each kind of airspace, in the order of [`Airspace::ALL`]. For prohibited
    /// airspace there is no switch: its alerts are always on (NSY-030).
    pub airspace: [bool; 6],
    /// The buffer above and below airspace, feet (NSY-031).
    pub buffer_ft: u32,
}

impl Default for Alerts {
    fn default() -> Self {
        Self {
            arrival: false,
            proximity_tenths: 0,
            airspace: [false; 6],
            buffer_ft: 200,
        }
    }
}

impl Alerts {
    /// Whether airspace of this kind gives alerts.
    pub fn has_airspace(&self, airspace: Airspace) -> bool {
        self.airspace.get(airspace as usize) == Some(&true)
    }
}

/// Every setting. They stay without power (NPW-033, NPW-034).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// The scale of the course indicator.
    pub scale: CourseScale,
    /// How the needle comes to the localizer of an approach.
    #[serde(default)]
    pub localizer: LocalizerCapture,
    /// It flies the plans that the display shares. None until the crew has chosen: then it is as
    /// the [setup](crate::Setup::takes_plans) has it.
    #[serde(default)]
    pub takes_plans: Option<bool>,
    /// How the time is written.
    pub time_format: TimeFormat,
    /// Local time is so many minutes ahead of UTC.
    pub offset_min: i16,
    /// The nearest airports.
    pub nearest: NearestAirports,
    /// How far apart the channels for speech are that can be tuned (NCM-002).
    pub spacing: ComSpacing,
    /// The names of stations stand under the frequencies (NSY-024). That they do before
    /// anybody has chosen is assumed.
    pub names_stations: bool,
    /// Whether COM sidetone tracks COM receiver volume instead of the configured level
    /// (sec. 15.4.4.3).
    #[serde(default)]
    pub sidetone_linked: bool,
    /// How much louder COM sidetone is than its reference volume, percent (-10 to 10)
    /// (sec. 15.4.4.3).
    #[serde(default)]
    pub sidetone_offset: i8,
    /// The keyboard.
    pub keyboard: Keyboard,
    /// The alerts.
    pub alerts: Alerts,
    /// The units.
    pub units: Units,
    /// The field at the right.
    pub field: Field,
    /// The values on the page with the guidance, row by row (sec. 1.11.1).
    #[serde(default = "navigation_fields")]
    pub navigation_fields: [Field; 6],
    /// The figures beside the points of the plan (sec. 4.3.6).
    #[serde(default = "plan_columns")]
    pub plan_columns: [PlanColumn; 2],
    /// The map (sec. 8.1).
    #[serde(default)]
    pub map: MapSetup,
    /// How loud the click of a key is, percent (NSY-043). What a new unit has is assumed.
    pub click: u8,
    /// How much lighter the picture is than the light in the cockpit asks for, percent
    /// (NSY-044).
    pub light_offset: i8,
    /// The providers of corrections that are used, in the order of [`Provider::ALL`]
    /// (NGP-013). That all are before anybody has chosen is assumed.
    pub providers: [bool; 4],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            scale: CourseScale::default(),
            localizer: LocalizerCapture::default(),
            takes_plans: None,
            time_format: TimeFormat::default(),
            offset_min: 0,
            nearest: NearestAirports {
                surface: SurfaceLimit::Any,
                length_ft: 0,
                includes_own: true,
            },
            spacing: ComSpacing::Wide,
            names_stations: true,
            sidetone_linked: false,
            sidetone_offset: 0,
            keyboard: Keyboard::Abc,
            alerts: Alerts::default(),
            units: Units::default(),
            field: Field::default(),
            navigation_fields: NAVIGATION_FIELDS,
            plan_columns: PlanColumn::USUAL,
            map: MapSetup::default(),
            click: 50,
            light_offset: 0,
            providers: [true; 4],
        }
    }
}

/// Those of a unit that nobody has set, which a file has that knows of none.
const fn navigation_fields() -> [Field; 6] {
    NAVIGATION_FIELDS
}

/// Likewise.
const fn plan_columns() -> [PlanColumn; 2] {
    PlanColumn::USUAL
}

impl Settings {
    /// What stands in the field at `place`.
    pub(crate) fn field_at(&self, place: FieldPlace) -> Option<Field> {
        match place {
            FieldPlace::Side => Some(self.field),
            FieldPlace::Navigation(place) => self.navigation_fields.get(place).copied(),
            FieldPlace::Corner(place) => self.map.corners.get(place).copied(),
        }
    }

    pub(crate) fn field_at_mut(&mut self, place: FieldPlace) -> Option<&mut Field> {
        match place {
            FieldPlace::Side => Some(&mut self.field),
            FieldPlace::Navigation(place) => self.navigation_fields.get_mut(place),
            FieldPlace::Corner(place) => self.map.corners.get_mut(place),
        }
    }

    /// Whether the corrections of `provider` are used.
    pub fn uses(&self, provider: Provider) -> bool {
        self.providers.get(provider as usize) == Some(&true)
    }
}
