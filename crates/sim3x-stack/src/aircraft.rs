//! What the aircraft known have beside the display.

use crate::Fitting;

/// What the navigator says of itself. Its names are ours: what the maker calls it does not belong
/// here.
const NAVIGATOR: sim3x_navigator::Product = sim3x_navigator::Product {
    name: "SIM3X NAV",
    short_name: "NAV",
    copyright: "Copyright 2026 Fang Luo",
    software: env!("CARGO_PKG_VERSION"),
    receiver_software: env!("CARGO_PKG_VERSION"),
    serial: "",
    system: "",
    parts: &[],
};

/// N642SP has a navigator, which is its first radio too, a second radio, and a transponder with keys
/// and screens of their own. The second radio has a line to the display, on whose bar it stands. The
/// bar has no box for it right after power comes, while the radio still starts. Otherwise the units
/// are set up as they come.
#[must_use]
pub fn n642sp() -> Fitting {
    Fitting {
        navigator: Some(sim3x_navigator::Setup {
            product: NAVIGATOR,
            ..sim3x_navigator::Setup::default()
        }),
        second_radio: Some(sim3x_second_radio::Setup {
            hears_display: true,
            ..sim3x_second_radio::Setup::default()
        }),
        transponder: Some(sim3x_transponder::Setup::default()),
    }
}
