//! What the crew sets at the navigator and the display's suite goes by.
//!
//! The settings are the unit's, which keeps them without power. The suite has them as it hears them
//! and never sets them by itself.

use sim3x_avionics::suite::fms::{NavigatorView, WidestScale};
use sim3x_navigator::{CourseScale, LocalizerCapture, Navigator};

/// Brings `heard` to what is set at `unit`.
pub(crate) fn told(unit: &Navigator, heard: &mut NavigatorView<'_>) {
    let settings = unit.memory().settings;
    *heard.widest = match settings.scale {
        CourseScale::Auto => WidestScale::Auto,
        CourseScale::Two => WidestScale::Enroute,
        CourseScale::One => WidestScale::Terminal,
        CourseScale::Third => WidestScale::Approach,
    };
    *heard.captures_localizer = settings.localizer == LocalizerCapture::Auto;
    *heard.takes_plans = unit.takes_plans();
}

/// The scale of the needle is chosen at the display.
pub(crate) fn choose_scale(unit: &mut Navigator, widest: WidestScale) {
    unit.choose_scale(match widest {
        WidestScale::Auto => CourseScale::Auto,
        WidestScale::Enroute => CourseScale::Two,
        WidestScale::Terminal => CourseScale::One,
        WidestScale::Approach => CourseScale::Third,
    });
}
