//! What the unit keeps while it has no power.

use serde::{Deserialize, Serialize};
use sim3x_lines::{ComChannel, NavChannel, Volume};
use sim3x_tuning::Pair;

use crate::choices::Choices;
use crate::course::Course;
use crate::owned::Owned;
use crate::recent::Recents;
use crate::settings::ComSettings;
use crate::timer::Countdown;

/// What is kept of the radio for speech.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ComMemory {
    /// Its channels. That they are kept is assumed (RME-006).
    pub channels: Pair<ComChannel>,
    /// Its volume (RME-001).
    pub volume: Volume,
    /// How it is set up.
    pub settings: ComSettings,
    /// The channels it was on.
    #[serde(default)]
    pub recent: Recents<ComChannel>,
    /// The frequencies of the crew (190-02766-02, "Create COM User Frequencies").
    #[serde(default)]
    pub own: Owned,
}

/// What is kept of the receiver for navigation. That it is kept is assumed (RME-008, RME-013).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NavMemory {
    /// Its channels.
    pub channels: Pair<NavChannel>,
    /// Its volume.
    pub volume: Volume,
    /// The channels it was on.
    #[serde(default)]
    pub recent: Recents<NavChannel>,
}

/// What stands beside the active frequency for navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum VorInfo {
    /// Nothing.
    #[default]
    Off,
    /// The bearing to the station.
    To,
    /// The radial from it.
    From,
}

/// What stands below the active frequency for navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Function {
    /// The standby frequency.
    #[default]
    Standby,
    /// The needle of the course.
    Cdi,
    /// The timer.
    Timer,
}

/// All that is kept. The squelch and the monitoring are not: whether they were is not printed,
/// and it is assumed that a radio comes on without them (RME-009, RME-010).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    /// The small knob is past its stop: the unit was put out by it.
    pub is_past_stop: bool,
    /// The radio for speech.
    pub com: ComMemory,
    /// The receiver for navigation.
    pub nav: NavMemory,
    /// The choice beside the active frequency. That it is kept is assumed (RME-015).
    pub vor_info: VorInfo,
    /// The choice below it, assumed likewise.
    pub function: Function,
    /// The course that was selected last (190-02766-02, "Specify an OBS Course").
    #[serde(default)]
    pub course: Course,
    /// The time from which the timer counts down (190-02766-02, "Set Countdown Timer").
    #[serde(default)]
    pub countdown: Countdown,
    /// What the crew has chosen for the unit as a whole.
    #[serde(default)]
    pub choices: Choices,
}

impl Memory {
    /// What a unit has that was never worked: `com` and `nav` as its channels, its knob before
    /// the stop, and every choice as it is until somebody makes it.
    pub fn new(
        com: Pair<ComChannel>,
        nav: Pair<NavChannel>,
        com_volume: Volume,
        nav_volume: Volume,
    ) -> Self {
        Self {
            is_past_stop: false,
            com: ComMemory {
                channels: com,
                volume: com_volume,
                settings: ComSettings::default(),
                recent: Recents::default(),
                own: Owned::default(),
            },
            nav: NavMemory {
                channels: nav,
                volume: nav_volume,
                recent: Recents::default(),
            },
            vor_info: VorInfo::Off,
            function: Function::Standby,
            course: Course::NORTH,
            countdown: Countdown::FACTORY,
            choices: Choices::default(),
        }
    }
}
