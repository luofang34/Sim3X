//! What the aircraft known have beside the display.

use sim3x_avionics::aircraft;
use sim3x_standby::{REFERENCES as REFERENCES_FIT, Reference, Speeds};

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

/// The speeds that are flagged on the standby display of N642SP, knots.
const REFERENCES: [(char, f64); 3] = [('Y', 74.0), ('G', 68.0), ('X', 62.0)];

/// N642SP has a navigator, which is its first radio too, a second radio, a transponder and a standby
/// display with keys and screens of their own. The second radio has a line to the display, on whose
/// bar it stands. The bar has no box for it right after power comes, while the radio still starts.
/// That the navigator has a line to the standby display, and one to the second radio which tells
/// that where it is, is assumed. Otherwise the units are set up as
/// they come.
#[must_use]
pub fn n642sp() -> Fitting {
    Fitting {
        navigator: Some(sim3x_navigator::Setup {
            product: NAVIGATOR,
            ..sim3x_navigator::Setup::default()
        }),
        second_radio: Some(sim3x_second_radio::Setup {
            hears_display: true,
            hears_position: true,
            has_shortcuts: true,
            ..sim3x_second_radio::Setup::default()
        }),
        transponder: Some(sim3x_transponder::Setup::default()),
        standby: Some(standby()),
    }
}

/// How the standby display of N642SP is set up: with the speeds that its display has too.
fn standby() -> sim3x_standby::Setup {
    let marks = aircraft::n642sp().speeds;
    let mut references = [None; REFERENCES_FIT];
    for (place, (letter, kt)) in references.iter_mut().zip(REFERENCES) {
        *place = Some(Reference { letter, kt });
    }
    sim3x_standby::Setup {
        speeds: Some(Speeds {
            stall_flaps_kt: marks.stall_flaps_kt,
            stall_clean_kt: marks.stall_clean_kt,
            full_flaps_kt: marks.full_flaps_kt,
            rough_air_kt: marks.rough_air_kt,
            never_exceed_kt: marks.never_exceed_kt,
        }),
        references,
        hears_navigator: true,
        ..sim3x_standby::Setup::default()
    }
}
