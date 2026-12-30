//! The words for the modes of the flight director, on the display and in the log of a flight.

use super::afcs::{Lateral, Vertical};

/// The word for a lateral mode.
#[must_use]
pub const fn lateral_word(mode: Lateral) -> &'static str {
    match mode {
        Lateral::Roll => "ROL",
        Lateral::Heading => "HDG",
        Lateral::Track => "TRK",
        Lateral::Gps => "GPS",
        Lateral::Vor => "VOR",
        Lateral::VorApproach => "VAPP",
        Lateral::Localizer => "LOC",
        Lateral::BackCourse => "BC",
        Lateral::Level => "LVL",
        Lateral::Takeoff => "TO",
        Lateral::GoAround => "GA",
    }
}

/// The word for a vertical mode.
#[must_use]
pub const fn vertical_word(mode: Vertical) -> &'static str {
    match mode {
        Vertical::Pitch => "PIT",
        Vertical::SelectedCapture => "ALTS",
        Vertical::DescentCapture => "ALTV",
        Vertical::Altitude => "ALT",
        Vertical::VerticalSpeed => "VS",
        Vertical::Airspeed => "IAS",
        Vertical::Glide => "GLD",
        Vertical::Descent => "VNAV",
        Vertical::Glidepath => "GP",
        Vertical::Glideslope => "GS",
        Vertical::Level => "LVL",
        Vertical::Takeoff => "TO",
        Vertical::GoAround => "GA",
    }
}
