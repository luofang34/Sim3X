//! The lamps of the mode controller and of the audio panel, in an aircraft that has them built in.

use avionics_simulate::FittedLamp;
use cockpit_link::Key;
use sim_avionics_bay::{LampLight, PanelLamp};
use sim3x_avionics::command::TunerId;
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::lamps::Lamps;
use sim3x_avionics::suite::mode_lamps::{MODE_LAMPS, ModeLamps};
use sim3x_avionics::suite::radios::{AUDIO_LAMPS, AudioLamp, AudioLamps, AudioPanel, Seat};

use super::MODE_CONTROLLER;
use super::audio::AUDIO_PANEL;

const MODE_CONTROLLER_LAMPS: [FittedLamp<AfcsKey>; MODE_LAMPS.len()] = [
    FittedLamp::beside(AfcsKey::Approach, Key::ApproachMode, "APR lamp"),
    FittedLamp::beside(AfcsKey::Navigation, Key::NavMode, "NAV lamp"),
    FittedLamp::beside(AfcsKey::Heading, Key::HeadingMode, "HDG lamp"),
    FittedLamp::beside(AfcsKey::Track, Key::TrackMode, "TRK lamp"),
    FittedLamp::beside(AfcsKey::Autopilot, Key::Autopilot, "AP lamp"),
    FittedLamp::beside(AfcsKey::Level, Key::Level, "LVL lamp"),
    FittedLamp::beside(AfcsKey::Director, Key::Director, "FD lamp"),
    FittedLamp::beside(AfcsKey::YawDamper, Key::YawDamper, "YD lamp"),
    FittedLamp::beside(AfcsKey::Airspeed, Key::AirspeedMode, "IAS lamp"),
    FittedLamp::beside(AfcsKey::Descent, Key::VerticalNavMode, "VNAV lamp"),
    FittedLamp::beside(AfcsKey::VerticalSpeed, Key::VerticalSpeedMode, "VS lamp"),
    FittedLamp::beside(AfcsKey::Altitude, Key::AltitudeMode, "ALT lamp"),
];

const AUDIO_PANEL_LAMPS: [FittedLamp<AudioLamp>; AUDIO_LAMPS.len()] = {
    use AudioLamp::{
        Auxiliary, Intercom, Marker, MarkerAudio, Microphone, Music, Radio, Recording, Scale,
        Speaker, Squelch, Telephone,
    };
    use TunerId::{Com, Nav};
    [
        FittedLamp::beside(Microphone(0), Key::MicCom1, "COM 1 microphone lamp"),
        FittedLamp::beside(Microphone(1), Key::MicCom2, "COM 2 microphone lamp"),
        FittedLamp::beside(Radio(Com(0)), Key::HearCom1, "COM 1 lamp"),
        FittedLamp::beside(Radio(Com(1)), Key::HearCom2, "COM 2 lamp"),
        FittedLamp::beside(Radio(Nav(0)), Key::HearNav1, "NAV 1 lamp"),
        FittedLamp::beside(Radio(Nav(1)), Key::HearNav2, "NAV 2 lamp"),
        FittedLamp::beside(Auxiliary, Key::HearAuxiliary, "Auxiliary lamp"),
        FittedLamp::beside(Speaker, Key::Speaker, "Speaker lamp"),
        FittedLamp::beside(
            Intercom(Seat::Pilot),
            Key::IntercomPilot,
            "Pilot intercom lamp",
        ),
        FittedLamp::beside(
            Intercom(Seat::Copilot),
            Key::IntercomCopilot,
            "Copilot intercom lamp",
        ),
        FittedLamp::beside(
            Intercom(Seat::Passengers),
            Key::IntercomPassengers,
            "Passenger intercom lamp",
        ),
        FittedLamp::beside(Telephone, Key::Telephone, "Telephone lamp"),
        FittedLamp::beside(Music(0), Key::Music1, "Music 1 lamp"),
        FittedLamp::beside(Music(1), Key::Music2, "Music 2 lamp"),
        FittedLamp::beside(Recording, Key::Play, "Play lamp"),
        FittedLamp::beside(Squelch, Key::Squelch, "Squelch lamp"),
        FittedLamp::beside(MarkerAudio, Key::Marker, "Marker lamp"),
        FittedLamp::called(Marker(0), "marker_outer", "Outer marker lamp"),
        FittedLamp::called(Marker(1), "marker_middle", "Middle marker lamp"),
        FittedLamp::called(Marker(2), "marker_inner", "Inner marker lamp"),
        FittedLamp::called(Scale(0), "scale_1", "Volume scale, bar 1"),
        FittedLamp::called(Scale(1), "scale_2", "Volume scale, bar 2"),
        FittedLamp::called(Scale(2), "scale_3", "Volume scale, bar 3"),
        FittedLamp::called(Scale(3), "scale_4", "Volume scale, bar 4"),
        FittedLamp::called(Scale(4), "scale_5", "Volume scale, bar 5"),
        FittedLamp::called(Scale(5), "scale_6", "Volume scale, bar 6"),
        FittedLamp::called(Scale(6), "scale_7", "Volume scale, bar 7"),
        FittedLamp::called(Scale(7), "scale_8", "Volume scale, bar 8"),
    ]
};

/// How many there are.
const LAMPS: usize = MODE_LAMPS.len() + AUDIO_LAMPS.len();

/// How they are lit, in the order in which they are [`named`].
pub(crate) type Lit = [LampLight; LAMPS];

/// They before the first step.
pub(crate) const DARK: Lit = [LampLight::white(0.0); LAMPS];

/// All of them. The model of an aircraft knows which it has and where.
pub(crate) fn named() -> Vec<PanelLamp> {
    let of_controller = MODE_CONTROLLER_LAMPS
        .iter()
        .map(|it| it.on(MODE_CONTROLLER));
    let of_panel = AUDIO_PANEL_LAMPS.iter().map(|it| it.on(AUDIO_PANEL));
    of_controller.chain(of_panel).collect()
}

/// The blue of the lamps above the keys, as linear red, green and blue. How blue it is, is judged
/// by the figure in 190-01134-12, "Blue-Select Mode".
const BLUE: [f32; 3] = [0.15, 0.25, 1.0];

/// The same lamps with the light that the avionics give them, those of the panel as it is set in
/// `audio`. Most are white: what colour is seen of them is that of the lens, which the model of the
/// aircraft has.
pub(crate) fn lit(controller: &ModeLamps, panel: &AudioLamps, audio: &AudioPanel) -> Lit {
    let mut lit = DARK;
    let of_controller = shares(&MODE_CONTROLLER_LAMPS, controller);
    let of_controller = of_controller.map(|share| LampLight::white(share.into()));
    let lamps = AUDIO_PANEL_LAMPS.iter().map(FittedLamp::lamp);
    let of_panel = shares(&AUDIO_PANEL_LAMPS, panel).zip(lamps);
    let of_panel = of_panel.map(|(share, lamp)| {
        let white = LampLight::white(share.into());
        if audio.is_blue(lamp) {
            LampLight {
                colour: BLUE,
                ..white
            }
        } else {
            white
        }
    });
    for (light, shines) in lit.iter_mut().zip(of_controller.chain(of_panel)) {
        *light = shines;
    }
    lit
}

/// The share of its full brightness that each lamp of `fitted` has.
fn shares<L: Copy + PartialEq, const N: usize>(
    fitted: &[FittedLamp<L>; N],
    lamps: &Lamps<L, N>,
) -> impl Iterator<Item = f32> {
    fitted.iter().map(|it| lamps.brightness(it.lamp()))
}

#[cfg(test)]
mod tests;
