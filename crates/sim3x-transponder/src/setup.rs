//! What the installer has set, and the limits of the unit.

use sim3x_lines::Code;

use crate::{FlightLimits, MonitorLimits};

/// The installer's settings. They are part of the unit and outlast its supply (XMM-004).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setup {
    /// The start contact is wired to ground: the unit comes on with its supply, without a key
    /// (XPW-016). Otherwise it stays off until a key is pressed (XPW-017).
    pub starts_with_supply: bool,
    /// On leaving the ground, standby gives way to replies with altitude (XMD-018, XMD-019).
    pub leaves_standby_in_flight: bool,
    /// The code for flight under visual rules (XCD-014).
    pub visual_code: Code,
    /// From when on the aircraft counts as flying, which depends on its kind (XMD-020).
    pub flight: FlightLimits,
    /// What there is on the pages.
    pub pages: PageSetup,
    /// The limits of the unit.
    pub limits: Limits,
}

/// The settings as they are taken where nobody knows them. That the start contact is wired to
/// ground and that standby stays in flight is assumed; the code is the factory's.
impl Default for Setup {
    fn default() -> Self {
        Self {
            starts_with_supply: true,
            leaves_standby_in_flight: false,
            visual_code: Code::VISUAL,
            flight: FlightLimits::default(),
            pages: PageSetup::default(),
            limits: Limits::default(),
        }
    }
}

/// What the installer allows the crew on the pages (190-01499-00 Rev. H, sec. 3 and 7.2).
///
/// Two more things can be set there which this unit always has as they come: at power-on it begins
/// with its first page, and it says nothing aloud when an altitude is left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSetup {
    /// The flight identification can be entered on the unit (sec. 3.1).
    pub edits_flight_id: bool,
    /// The broadcast can be switched off on the unit (sec. 3.1).
    pub switches_broadcast: bool,
    /// The sign of a message flashes until all of them are read (sec. 7.2).
    pub message_flashes: bool,
    /// The limits of the watch over an altitude (sec. 3.3).
    pub monitor: MonitorLimits,
}

/// Those of a unit that nobody has configured. That the sign flashes there is assumed.
impl Default for PageSetup {
    fn default() -> Self {
        Self {
            edits_flight_id: false,
            switches_broadcast: false,
            message_flashes: true,
            monitor: MonitorLimits::default(),
        }
    }
}

/// The limits of the unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    /// How long the identification pulse is sent, seconds.
    pub ident_s: f64,
    /// How long the sign of an answer stays lit, seconds.
    pub sign_s: f64,
    /// The key that takes figures back counts as held after this, seconds.
    pub held_s: f64,
    /// Another press of the same key within this changes the sign that it entered, seconds.
    pub sign_again_s: f64,
    /// What flashes is there for this long and away for as long, seconds.
    pub flash_s: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            // XCD-017.
            ident_s: 18.0,
            // XSC-007, assumed: long enough to be seen.
            sign_s: 0.5,
            // XCD-009, assumed.
            held_s: 1.0,
            // Assumed, both.
            sign_again_s: 1.0,
            flash_s: 0.5,
        }
    }
}
