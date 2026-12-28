//! What the aircraft known have beside the display.

use crate::Fitting;

/// N642SP has a second radio and a transponder with keys and screens of their own. That the radio
/// has a line to the display, as the transponder has, is assumed; the rest is as the units come.
#[must_use]
pub fn n642sp() -> Fitting {
    Fitting {
        second_radio: Some(sim3x_second_radio::Setup {
            hears_display: true,
            ..sim3x_second_radio::Setup::default()
        }),
        transponder: Some(sim3x_transponder::Setup::default()),
    }
}
