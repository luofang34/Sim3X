//! The lamps of the mode controller and of the audio panel, in an aircraft that has them built in.

use cockpit_link::{Control, Key as Part, Way};
use sim_avionics_bay::{LampLight, PanelLamp};
use sim3x_avionics::command::TunerId;
use sim3x_avionics::suite::afcs::{AfcsKey, MODE_LAMPS, ModeLamps};
use sim3x_avionics::suite::lamps::Lamps;
use sim3x_avionics::suite::radios::{AUDIO_LAMPS, AudioLamp, AudioLamps, Seat};

use super::MODE_CONTROLLER;
use super::audio::AUDIO_PANEL;

/// What the cockpit calls a lamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Name {
    /// The same as the key it is beside.
    Key(Part),
    /// It is beside no key.
    Own(&'static str),
}

/// A lamp of the avionics, its name, and what a person calls it.
type Line<L> = (L, Name, &'static str);

const MODE_CONTROLLER_LAMPS: [Line<AfcsKey>; MODE_LAMPS.len()] = [
    (AfcsKey::Approach, Name::Key(Part::ApproachMode), "APR lamp"),
    (AfcsKey::Nav, Name::Key(Part::NavMode), "NAV lamp"),
    (AfcsKey::Heading, Name::Key(Part::HeadingMode), "HDG lamp"),
    (AfcsKey::Track, Name::Key(Part::TrackMode), "TRK lamp"),
    (AfcsKey::Autopilot, Name::Key(Part::Autopilot), "AP lamp"),
    (AfcsKey::Level, Name::Key(Part::Level), "LVL lamp"),
    (AfcsKey::Director, Name::Key(Part::Director), "FD lamp"),
    (AfcsKey::YawDamper, Name::Key(Part::YawDamper), "YD lamp"),
    (AfcsKey::Airspeed, Name::Key(Part::AirspeedMode), "IAS lamp"),
    (
        AfcsKey::VerticalNav,
        Name::Key(Part::VerticalNavMode),
        "VNAV lamp",
    ),
    (
        AfcsKey::VerticalSpeed,
        Name::Key(Part::VerticalSpeedMode),
        "VS lamp",
    ),
    (AfcsKey::Altitude, Name::Key(Part::AltitudeMode), "ALT lamp"),
];

const AUDIO_PANEL_LAMPS: [Line<AudioLamp>; AUDIO_LAMPS.len()] = {
    use AudioLamp::{
        Auxiliary, Intercom, Marker, Microphone, Music, Radio, Recording, Speaker, Squelch,
        Telephone,
    };
    use Name::{Key, Own};
    use TunerId::{Com, Nav};
    [
        (Microphone(0), Key(Part::MicCom1), "COM 1 microphone lamp"),
        (Microphone(1), Key(Part::MicCom2), "COM 2 microphone lamp"),
        (Radio(Com(0)), Key(Part::HearCom1), "COM 1 lamp"),
        (Radio(Com(1)), Key(Part::HearCom2), "COM 2 lamp"),
        (Radio(Nav(0)), Key(Part::HearNav1), "NAV 1 lamp"),
        (Radio(Nav(1)), Key(Part::HearNav2), "NAV 2 lamp"),
        (Auxiliary, Key(Part::HearAuxiliary), "Auxiliary lamp"),
        (Speaker, Key(Part::Speaker), "Speaker lamp"),
        (
            Intercom(Seat::Pilot),
            Key(Part::IntercomPilot),
            "Pilot intercom lamp",
        ),
        (
            Intercom(Seat::Copilot),
            Key(Part::IntercomCopilot),
            "Copilot intercom lamp",
        ),
        (
            Intercom(Seat::Passengers),
            Key(Part::IntercomPassengers),
            "Passenger intercom lamp",
        ),
        (Telephone, Key(Part::Telephone), "Telephone lamp"),
        (Music(0), Key(Part::Music1), "Music 1 lamp"),
        (Music(1), Key(Part::Music2), "Music 2 lamp"),
        (Recording, Key(Part::Play), "Play lamp"),
        (Squelch, Key(Part::Squelch), "Squelch lamp"),
        (Marker(0), Own("marker_outer"), "Outer marker lamp"),
        (Marker(1), Own("marker_middle"), "Middle marker lamp"),
        (Marker(2), Own("marker_inner"), "Inner marker lamp"),
    ]
};

/// How they are lit, in the order in which they are [`named`]. Dark before the first step.
pub(crate) type Lit = [LampLight; MODE_LAMPS.len() + AUDIO_LAMPS.len()];

/// The lamps of `lines` on `unit`.
fn on<L: Copy>(unit: &str, lines: &[Line<L>]) -> Vec<PanelLamp> {
    let lamp = |&(_, name, label): &Line<L>| {
        let name = match name {
            Name::Key(key) => cockpit_link::Part {
                control: Control::Key(key),
                way: Way::Press,
            }
            .to_string(),
            Name::Own(name) => name.to_owned(),
        };
        PanelLamp::new(unit, &name, label)
    };
    lines.iter().map(lamp).collect()
}

/// All of them. The model of an aircraft knows which it has and where.
pub(crate) fn named() -> Vec<PanelLamp> {
    let mut lamps = on(MODE_CONTROLLER, &MODE_CONTROLLER_LAMPS);
    lamps.extend(on(AUDIO_PANEL, &AUDIO_PANEL_LAMPS));
    lamps
}

/// The same lamps with the light that the avionics give them. What colour is seen is that of the
/// lens, which the model of the aircraft has: those of the keys are white, as no wireless device
/// is connected (190-02177-03, section 4.5, "Intercom").
pub(crate) fn lit(controller: &ModeLamps, panel: &AudioLamps) -> Lit {
    let mut lit = Lit::default();
    let shares = shares(&MODE_CONTROLLER_LAMPS, controller);
    let shares = shares.chain(self::shares(&AUDIO_PANEL_LAMPS, panel));
    for (light, share) in lit.iter_mut().zip(shares) {
        *light = LampLight::white(share.into());
    }
    lit
}

/// The share of its full brightness that each lamp of `lines` has.
fn shares<L: Copy + PartialEq, const N: usize>(
    lines: &[Line<L>; N],
    lamps: &Lamps<L, N>,
) -> impl Iterator<Item = f32> {
    lines.iter().map(|(lamp, ..)| lamps.brightness(*lamp))
}

#[cfg(test)]
mod tests;
