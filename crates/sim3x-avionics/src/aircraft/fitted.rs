//! The units one aircraft has and another one lacks.

use serde::{Deserialize, Serialize};

/// A detector of carbon monoxide in the cabin, which measures the pressure there too.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CoDetector {
    /// The crew is cautioned while there is more than so much, parts per million, once it has
    /// lasted for so many minutes.
    pub cautions: [(f64, f64); 4],
}

impl Default for CoDetector {
    /// The amounts and times of the detector the maker of the display offers.
    fn default() -> Self {
        Self {
            cautions: [(30.0, 120.0), (50.0, 60.0), (100.0, 10.0), (300.0, 0.0)],
        }
    }
}

/// How the audio panel of an aircraft is worked, by which the display has more or less to do
/// with it. The kinds are those of 190-01115-01, section 31.4.26.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AudioPanelKind {
    /// There is none.
    #[default]
    None,
    /// It has keys of its own. It tells the display which radio is talked on, and is not
    /// worked from there.
    OwnKeys,
    /// It is worked at the display.
    Remote,
}

impl AudioPanelKind {
    /// Whether there is one, which then selects the radio that is talked on.
    #[must_use]
    pub const fn is_fitted(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Whether the display has the controls of it: a box on its bar and a page.
    #[must_use]
    pub const fn is_worked_at_display(self) -> bool {
        matches!(self, Self::Remote)
    }

    /// What its recorder of the radio that is talked on is like.
    #[must_use]
    pub const fn recorder(self) -> RecorderKind {
        match self {
            // 190-01134-12, "Clearance Recorder and Player".
            Self::OwnKeys => RecorderKind {
                holds_s: 150,
                gives_way: true,
            },
            // 190-02472-00, "PLAY BUTTON".
            Self::None | Self::Remote => RecorderKind {
                holds_s: 60,
                gives_way: false,
            },
        }
    }
}

/// What the recorder of an audio panel is like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecorderKind {
    /// Seconds of reception that it holds.
    pub holds_s: u16,
    /// It plays no longer when somebody calls.
    pub gives_way: bool,
}

/// What one aircraft has and another one lacks; none of it by default. The display shows
/// nothing of a unit that is not here, nor misses it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
// That of the autopilot has the same name, and what is sent is told apart by names.
#[serde(rename = "FittedUnits")]
pub struct Fitted {
    /// A detector of carbon monoxide.
    pub co_detector: Option<CoDetector>,
    /// The unit through which the landing and the taxi lights flash.
    pub lights_controller: bool,
    /// A landing gear that is retracted in flight, and tells when it is down.
    pub retractable_gear: bool,
    /// An autopilot of another maker, which follows the heading the display tells it. The
    /// display then has none of its own, and no flight director.
    pub other_autopilot: bool,
    /// A probe that measures the angle of attack.
    pub incidence_probe: bool,
    /// The audio panel.
    pub audio_panel: AudioPanelKind,
    /// The crew is reminded on the ground of an altimeter that is not set to the field.
    pub baro_reminder: bool,
}
