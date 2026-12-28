//! What the aircraft known have beside the display.

use crate::Fitting;

/// N642SP has a second radio and a transponder with keys and screens of their own. The radio has a
/// line to the display, on whose bar it stands. The bar has no box for it right after power comes,
/// while the radio still starts. Otherwise the units are set up as they come.
#[must_use]
pub fn n642sp() -> Fitting {
    Fitting {
        navigator: None,
        second_radio: Some(sim3x_second_radio::Setup {
            hears_display: true,
            ..sim3x_second_radio::Setup::default()
        }),
        transponder: Some(sim3x_transponder::Setup::default()),
    }
}
