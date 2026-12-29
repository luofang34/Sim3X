//! The lamps of the mode controller, on the panel of an aircraft that has it built in.

use cockpit_link::{Control, Key as Part, Way};
use sim_avionics_bay::{LampLight, PanelLamp};
use sim3x_avionics::suite::afcs::{AfcsKey, MODE_LAMPS, ModeLamps};

use super::MODE_CONTROLLER;

/// The key a lamp is beside, what the cockpit calls that key, and what a person calls the lamp.
const LAMPS: [(AfcsKey, Part, &str); MODE_LAMPS.len()] = [
    (AfcsKey::Approach, Part::ApproachMode, "APR lamp"),
    (AfcsKey::Nav, Part::NavMode, "NAV lamp"),
    (AfcsKey::Heading, Part::HeadingMode, "HDG lamp"),
    (AfcsKey::Track, Part::TrackMode, "TRK lamp"),
    (AfcsKey::Autopilot, Part::Autopilot, "AP lamp"),
    (AfcsKey::Level, Part::Level, "LVL lamp"),
    (AfcsKey::Director, Part::Director, "FD lamp"),
    (AfcsKey::YawDamper, Part::YawDamper, "YD lamp"),
    (AfcsKey::Airspeed, Part::AirspeedMode, "IAS lamp"),
    (AfcsKey::VerticalNav, Part::VerticalNavMode, "VNAV lamp"),
    (AfcsKey::VerticalSpeed, Part::VerticalSpeedMode, "VS lamp"),
    (AfcsKey::Altitude, Part::AltitudeMode, "ALT lamp"),
];

/// How they are lit, in the order in which they are [`named`]. Dark before the first step.
pub(crate) type Lit = [LampLight; LAMPS.len()];

/// All of them. The model of an aircraft knows which it has and where.
pub(crate) fn named() -> Vec<PanelLamp> {
    let lamp = |(_, key, label): (AfcsKey, Part, &str)| {
        let key = cockpit_link::Part {
            control: Control::Key(key),
            way: Way::Press,
        };
        PanelLamp::new(MODE_CONTROLLER, &key.to_string(), label)
    };
    LAMPS.into_iter().map(lamp).collect()
}

/// The same lamps with the light that the avionics give them. No guide names a colour, so what
/// is seen is that of the lens, which the model of the aircraft has.
pub(crate) fn lit(lamps: &ModeLamps) -> Lit {
    LAMPS.map(|(key, ..)| LampLight::white(lamps.brightness(key).into()))
}

#[cfg(test)]
mod tests;
