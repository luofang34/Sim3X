//! What an aircraft has beside its display, and what a host tells of it.

use sim3x_avionics::sensed::NavSignal;
use sim3x_lines::SupplyInput;

/// Which units an aircraft has beside the display, and how its installer has set them up. One
/// that is left out the display has within itself.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Fitting {
    /// The second radio.
    pub second_radio: Option<sim3x_second_radio::Setup>,
    /// The transponder.
    pub transponder: Option<sim3x_transponder::Setup>,
}

/// What the units keep while they have no power, as far as it is known. A unit of which nothing
/// is known begins with what the display last heard of it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Kept {
    /// The second radio.
    pub second_radio: Option<sim3x_second_radio::Memory>,
    /// The transponder.
    pub transponder: Option<sim3x_transponder::Memory>,
}

/// The supplies of the units, each behind a breaker of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Feeds {
    /// That of the second radio.
    pub second_radio: SupplyInput,
    /// That of the transponder.
    pub transponder: SupplyInput,
}

impl Feeds {
    /// All of them are the same.
    pub const fn all(supply: SupplyInput) -> Self {
        Self {
            second_radio: supply,
            transponder: supply,
        }
    }
}

/// What a host knows of the units in one step and the display has no reading for.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    /// Their supplies.
    pub feeds: Feeds,
    /// The talk keys of the pilot and the copilot are held, and their audio panel leads them to
    /// the second radio.
    pub talk: [bool; 2],
    /// What the second radio hears on the standby for navigation, while
    /// [`Listening::nav_standby_khz`](crate::Listening) asks for that.
    pub nav_standby: Option<NavSignal>,
    /// The key of the transponder that takes figures back is down.
    pub clear_is_down: bool,
}

impl Told {
    /// Nothing but the supplies: nobody talks, and no key is held.
    pub const fn only(feeds: Feeds) -> Self {
        Self {
            feeds,
            talk: [false; 2],
            nav_standby: None,
            clear_is_down: false,
        }
    }
}
