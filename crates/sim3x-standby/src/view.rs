//! What stands on its screen.

use avionics_base::readings::AltimeterSetting;

use crate::{
    AltitudeBug, Attitude, BatteryView, Ground, Heading, LightLevel, Message, Nav, Page,
    REFERENCES, Reference, Speeds, Wind, Window,
};

/// What it shows of the attitude (sec. 1.4.1.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Horizon {
    /// It has none yet, and the wings are to be kept level.
    Levelling,
    /// One that can be used, though it is not yet within its limits.
    Settling(Attitude),
    /// One within its limits.
    Steady(Attitude),
    /// The sensors for it have failed.
    Failed,
}

impl Horizon {
    /// The attitude, if there is one to fly by.
    #[must_use]
    pub const fn attitude(self) -> Option<Attitude> {
        match self {
            Self::Settling(attitude) | Self::Steady(attitude) => Some(attitude),
            Self::Levelling | Self::Failed => None,
        }
    }
}

/// What it shows of the air.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirView {
    /// Indicated airspeed, knots.
    pub ias_kt: f64,
    /// How much more that will be in six seconds, knots.
    pub trend_kt: f64,
    /// The altitude at its own altimeter setting, feet.
    pub altitude_ft: f64,
    /// Vertical speed, feet a minute.
    pub vertical_fpm: f64,
}

/// What stands on its screen while it is on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Which main page is shown (sec. 1.5.1).
    pub page: Page,
    /// Whether the HSI page is enabled in setup (sec. 1.5.1 and 2.2).
    pub hsi_enabled: bool,
    /// The attitude.
    pub horizon: Horizon,
    /// The magnetic heading.
    pub heading: Option<Heading>,
    /// Airspeed and altitude.
    pub air: Option<AirView>,
    /// The motion over the ground.
    pub ground: Option<Ground>,
    /// External navigation guidance for the HSI page (sec. 2.2 and 2.3).
    pub nav: Option<Nav>,
    /// Wind vector shown on the HSI page (fig. 2-33).
    pub wind: Option<Wind>,
    /// What its altimeter is set to.
    pub setting: AltimeterSetting,
    /// The display is setting it.
    pub setting_is_followed: bool,
    /// The selected heading, or the selected track while it has no heading, from 1 to 360 degrees.
    pub heading_bug: Option<u16>,
    /// The display is setting it.
    pub heading_is_followed: bool,
    /// The selected altitude.
    pub altitude_bug: Option<AltitudeBug>,
    /// The messages, one after the other.
    pub messages: [Option<Message>; Message::ALL.len()],
    /// The sign that there are any is to be seen: it flashes until the crew has read them all.
    pub message_is_lit: bool,
    /// What is open over the page.
    pub window: Option<Window>,
    /// How the light of the screen is set.
    pub light: LightLevel,
    /// The battery, while that is to be seen.
    pub battery: Option<BatteryView>,
    /// The speeds of the aircraft, for the colours of the strip.
    pub speeds: Option<Speeds>,
    /// The speed references.
    pub references: [Option<Reference>; REFERENCES],
}

impl View {
    /// The way it points, degrees: its heading, and without one its track over the ground, as the
    /// unit does without a magnetometer (sec. 2.1.5).
    #[must_use]
    pub fn direction_deg(&self) -> Option<f64> {
        let track = self.ground.map(|ground| ground.track_deg);
        self.heading.map(|heading| heading.deg).or(track)
    }
}
