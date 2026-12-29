//! How light the pictures of the units are.

use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::suite::light::by_photocell;

/// The light that suits a picture where `sensed` says how light the cockpit is: the eye that
/// looks at it is the one that looks at the display.
pub(crate) fn light(sensed: &Sensed) -> Option<f64> {
    let lux = sensed.cockpit_lux?;
    Some(by_photocell(lux).into())
}
