//! What the unit's own screen shows, as values.

use sim3x_lines::{Code, FlightId, TransponderMode};

use crate::{Message, sign_entry, time_entry};

/// What the screen shows. A dark one shows nothing at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    /// The mode.
    pub mode: TransponderMode,
    /// The figures in the place of the code.
    pub figures: Figures,
    /// The word of the identification pulse stands there, for as long as it is sent.
    pub is_identifying: bool,
    /// The sign of an answer is lit.
    pub has_replied: bool,
    /// The sign that there are messages stands there. One that flashes comes and goes.
    pub has_message: bool,
    /// The unit answers but does not broadcast, because the crew has switched that off.
    pub is_silent: bool,
    /// The display contrast, percent (0..=100; default 50).
    pub contrast_pct: u8,
    /// The page at the right.
    pub page: Page,
    /// Which page of its group that is, from 0, and how many the group has.
    pub place: [usize; 2],
}

/// What a page shows. Where one flashes, `is_lit` says whether it is there at the moment; where
/// something can be set, `is_chosen` says that the cursor is on it. Altitudes are pressure
/// altitudes, to the nearest ten feet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// The flight identification in use.
    FlightId(FlightId),
    /// What can be done with it: one of several, some of which `is_above` or `is_below`.
    FlightIdChoice {
        /// The one that is chosen.
        choice: FlightIdChoice,
        /// There are others before it.
        is_above: bool,
        /// There are others after it.
        is_below: bool,
    },
    /// A new one that is being entered, as ASCII signs. It takes the whole screen.
    FlightIdEntry([Option<u8>; sign_entry::PLACES]),
    /// Whether positions are broadcast.
    Broadcast {
        /// They are.
        is_on: bool,
        /// The cursor is there.
        is_chosen: bool,
    },
    /// The timer that counts up, seconds.
    UpCounter(u32),
    /// The one that counts down.
    DownCounter {
        /// What is left, seconds.
        left_s: u32,
        /// It flashes once it has come to its end.
        is_lit: bool,
    },
    /// A new time for it that is being entered: hours, minutes and seconds.
    DownCounterEntry([Option<u8>; time_entry::PLACES]),
    /// The time in the air since the last take-off, seconds.
    FlightTimer(u32),
    /// The time in the air since this timer was last set back, seconds.
    TripTimer(u32),
    /// The altitude, feet.
    PressureAltitude(Option<i32>),
    /// The watch over an altitude.
    AltitudeMonitor {
        /// What it says.
        watch: Watch,
        /// It flashes after the altitude was left.
        is_lit: bool,
        /// The cursor is there.
        is_chosen: bool,
    },
    /// The altitude that was to be kept is being left. It stands there in place of any page.
    LeavingAltitude {
        /// The words are there.
        is_lit: bool,
    },
    /// The static air temperature (°C) and density altitude (ft), when available.
    OutsideAir {
        /// Static air temperature, rounded to whole degrees Celsius.
        sat_c: Option<i32>,
        /// Density altitude, rounded to the nearest ten feet.
        dalt_ft: Option<i32>,
    },
    /// The light of the screen.
    Backlight(Level),
    /// The contrast of the screen.
    Contrast(Level),
    /// How many messages there are.
    Messages {
        /// The number.
        count: usize,
        /// The cursor is there.
        is_chosen: bool,
    },
    /// One of them.
    Message {
        /// Which.
        message: Message,
        /// There are others before it.
        is_above: bool,
        /// There are others after it.
        is_below: bool,
    },
    /// How the position is found.
    Position {
        /// That.
        fix: Fix,
        /// The cursor is there.
        is_chosen: bool,
    },
    /// The one source of positions that the unit is connected to, and whether it goes by it.
    PositionSource {
        /// It does.
        is_in_use: bool,
    },
}

/// Something on the list of the flight identification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlightIdChoice {
    /// To enter another one.
    Edit,
    /// To take this one, which was entered before.
    Earlier(FlightId),
    /// To forget all that were entered before.
    ClearHistory,
}

/// What the watch over an altitude says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Watch {
    /// It is off.
    Off,
    /// How far the aircraft is above the altitude that it is to keep, feet, if its own is known.
    By(Option<i32>),
}

/// Something of the screen that can be more or less.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    /// How much it is now, percent.
    pub percent: u8,
    /// By how much the crew has it more or less than it would be.
    pub offset: i8,
    /// The cursor is there.
    pub is_chosen: bool,
}

/// How the position is found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    /// There is none.
    None,
    /// By the satellites, whether alone or in some way of which the unit is not told.
    Satellites,
    /// With corrections.
    Corrected,
}

/// The large figures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Figures {
    /// The code in use.
    InUse(Code),
    /// A code that is being entered. A place that is not filled yet is an underscored blank
    /// (XCD-004).
    Entry([Option<u8>; 4]),
}
