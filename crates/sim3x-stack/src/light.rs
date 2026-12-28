//! How light the pictures of the units are.

use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::suite::settings::{BacklightControl, DisplaySetup};

/// The light that suits a picture where `sensed` says how light the cockpit is: the eye that
/// looks at it is the one that looks at the display.
pub(crate) fn light(sensed: &Sensed) -> Option<f64> {
    let follows = DisplaySetup {
        backlight_control: BacklightControl::PhotoCell,
        ..DisplaySetup::default()
    };
    let lux = sensed.cockpit_lux?;
    Some(follows.brightness(None, Some(lux)).into())
}
