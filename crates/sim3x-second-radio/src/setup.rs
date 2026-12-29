//! What an installer sets, and what the aircraft has.

use crate::settings::Percent;

/// The setup of the unit. No installation manual of it is at hand, so whatever hangs on a
/// wire, a bought feature or newer software is off until somebody knows better.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setup {
    /// How long the start picture stands, seconds. Assumed: the guide has no number (RPW-005).
    pub start_s: f64,
    /// The needle of the course may be chosen for the screen (RST-004).
    pub has_cdi: bool,
    /// An indicator beside the unit has a selector for the course and tells the unit what is
    /// selected there (190-02766-02, "CDI").
    pub hears_course: bool,
    /// The line to the display is there, and the unit does what is asked over it (RNV-032).
    pub hears_display: bool,
    /// A navigator tells the unit where it is, which the lists of what is around the aircraft
    /// take (190-02766-02, "Find a COM Frequency").
    pub hears_position: bool,
    /// A unit that measures distances is tuned along with navigation (RNV-031).
    pub tunes_distance: bool,
    /// The level of the own voice, before the offset of the crew (RCM-035). Its value is
    /// assumed.
    pub sidetone: Percent,
    /// The bought feature for a stronger transmitter is there (RCM-037, RCM-047): an installer
    /// sets it, or a card with software 2.22 or later.
    pub has_high_power: bool,
    /// The crew can choose what the soft keys do, which takes software 2.22 or later
    /// (190-02766-02, "Assign Soft Key Shortcuts").
    pub has_shortcuts: bool,
    /// The unit's intercom is set up, which takes software 2.22 or later (RCM-030).
    pub has_intercom: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            start_s: 5.0,
            has_cdi: true,
            hears_course: false,
            hears_display: false,
            hears_position: false,
            tunes_distance: false,
            sidetone: Percent::new(50),
            has_high_power: false,
            has_shortcuts: false,
            has_intercom: false,
        }
    }
}
