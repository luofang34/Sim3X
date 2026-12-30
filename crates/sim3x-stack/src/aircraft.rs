//! What the aircraft known have beside the display.

use sim3x_avionics::aircraft;
use sim3x_standby::{REFERENCES as REFERENCES_FIT, Reference, Speeds};
use sim3x_transponder::PageSetup;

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
/// that where it is, is assumed. Otherwise the units are set up as they come, but for the
/// transponder.
#[must_use]
pub fn n642sp() -> Fitting {
    Fitting {
        navigator: Some(navigator()),
        second_radio: Some(sim3x_second_radio::Setup {
            hears_display: true,
            hears_position: true,
            has_shortcuts: true,
            ..sim3x_second_radio::Setup::default()
        }),
        transponder: Some(transponder()),
        standby: Some(standby()),
    }
}

/// How the navigator of N642SP is set up: it has the key that switches the needle of the display
/// between satellites and the receiver (190-02472-00 Rev. G, "Changing the Navigation Source").
/// That its crew has let it take the plans of the display is assumed, for the display shares them.
fn navigator() -> sim3x_navigator::Setup {
    sim3x_navigator::Setup {
        product: NAVIGATOR,
        has_course_key: true,
        takes_plans: Some(true),
        ..sim3x_navigator::Setup::default()
    }
}

/// How the transponder of N642SP is set up: its crew can enter the flight identification and switch
/// the broadcast on its pages. Nothing says so of this aircraft. It is assumed because both can be
/// set at the display, which takes the same leave of the installer (190-01499-00 Rev. H, sec. 2.5
/// and 3.1).
fn transponder() -> sim3x_transponder::Setup {
    sim3x_transponder::Setup {
        pages: PageSetup {
            edits_flight_id: true,
            switches_broadcast: true,
            ..PageSetup::default()
        },
        ..sim3x_transponder::Setup::default()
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
