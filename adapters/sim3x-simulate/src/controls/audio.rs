//! The keys and knobs of an audio panel beside the display. They are wired past its glass: what a
//! hand does there is done whatever window is open.
//!
//! What they select is what the display has selected too, since there is but one panel for both.
//! How each key works follows the window of the display that has the same button, and
//! 190-02177-03, sections 4.1, 4.3 and 4.5, the guide of a sister unit with the same keys: none of a
//! panel of this kind was found.

use avionics_simulate::{Fitted, Hands};
use cockpit_link::Way::{Press, Turn};
use cockpit_link::{Control, Key as Part, Movement, Place, Ring, TwoRings, Way};
use sim_avionics_bay::{PanelControl, Signal};
use sim3x_avionics::command::{AudioSwitch, RadioCommand, TunerId};
use sim3x_avionics::suite::radios::{AudioPanel, Seat};

/// What an aircraft calls the audio panel.
pub(super) const AUDIO_PANEL: &str = "audio_panel";

/// What a key is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AudioKey {
    /// Talks on a communication radio.
    Talk(u8),
    /// Listens to a radio, or no longer.
    Hear(TunerId),
    /// Turns a switch over.
    Switch(AudioSwitch),
    /// Plays what was last received once more.
    Play,
}

impl AudioKey {
    /// What it asks for when it is pressed on `panel` as that is set.
    pub(crate) fn asks(self, panel: &AudioPanel) -> RadioCommand {
        let is_heard = |heard: [bool; 2], n: u8| heard.get(usize::from(n)).is_some_and(|on| *on);
        match self {
            Self::Talk(n) => RadioCommand::Microphone(n),
            Self::Hear(id) => {
                let on = match id {
                    TunerId::Com(n) => is_heard(panel.com_heard, n),
                    TunerId::Nav(n) => is_heard(panel.nav_heard, n),
                };
                RadioCommand::Hear(id, !on)
            }
            Self::Switch(switch) => RadioCommand::Audio(switch),
            Self::Play => RadioCommand::PlayBack,
        }
    }
}

/// One of them: which it is, how it is moved, what a person calls it and what it is for. One that
/// is for nothing moves in the cockpit and does nothing.
pub(super) type Line = (Control, Way, &'static str, Option<AudioKey>);

const fn key(part: Part, label: &'static str, is_for: AudioKey) -> Line {
    (Control::Key(part), Press, label, Some(is_for))
}

/// The key that takes somebody on the intercom or off it.
const fn intercom(part: Part, label: &'static str, seat: Seat) -> Line {
    key(part, label, AudioKey::Switch(AudioSwitch::OnIntercom(seat)))
}

const fn idle(part: Part, label: &'static str) -> Line {
    (Control::Key(part), Press, label, None)
}

const fn ring(ring: Ring, way: Way, label: &'static str) -> Line {
    (Control::Knob(TwoRings::Audio, ring), way, label, None)
}

pub(super) const LINES: [Line; 20] = [
    ring(Ring::Large, Turn, "Audio knob, outer"),
    ring(Ring::Small, Turn, "Audio knob, inner"),
    ring(Ring::Small, Press, "Audio knob, push"),
    key(Part::MicCom1, "COM 1 microphone key", AudioKey::Talk(0)),
    key(Part::MicCom2, "COM 2 microphone key", AudioKey::Talk(1)),
    key(Part::HearCom1, "COM 1 key", AudioKey::Hear(TunerId::Com(0))),
    key(Part::HearCom2, "COM 2 key", AudioKey::Hear(TunerId::Com(1))),
    key(Part::HearNav1, "NAV 1 key", AudioKey::Hear(TunerId::Nav(0))),
    key(Part::HearNav2, "NAV 2 key", AudioKey::Hear(TunerId::Nav(1))),
    idle(Part::HearAuxiliary, "Auxiliary key"),
    key(
        Part::Marker,
        "Marker key",
        AudioKey::Switch(AudioSwitch::MarkerOrMute),
    ),
    key(
        Part::Speaker,
        "Speaker key",
        AudioKey::Switch(AudioSwitch::Speaker),
    ),
    intercom(Part::IntercomPilot, "Pilot intercom key", Seat::Pilot),
    intercom(Part::IntercomCopilot, "Copilot intercom key", Seat::Copilot),
    intercom(
        Part::IntercomPassengers,
        "Passenger intercom key",
        Seat::Passengers,
    ),
    key(
        Part::Telephone,
        "Telephone key",
        AudioKey::Switch(AudioSwitch::Telephone),
    ),
    key(
        Part::Music1,
        "Music 1 key",
        AudioKey::Switch(AudioSwitch::Music1),
    ),
    key(
        Part::Music2,
        "Music 2 key",
        AudioKey::Switch(AudioSwitch::Music2),
    ),
    key(Part::Play, "Play key", AudioKey::Play),
    idle(Part::Squelch, "Squelch key"),
];

fn fitted() -> Vec<Fitted> {
    let fitted = |(control, way, label, _): Line| {
        let part = cockpit_link::Part { control, way };
        Fitted::new(Place::AUDIO, AUDIO_PANEL, part, label)
    };
    LINES.into_iter().map(fitted).collect()
}

/// What Sim3X names to the simulator.
pub(super) fn named() -> Vec<PanelControl> {
    let fitted = fitted();
    fitted.iter().map(|it| it.control().clone()).collect()
}

/// Those that an aircraft has built in, with how they stand: a part of the flight, which goes back
/// with it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OnAudioPanel(Hands);

impl OnAudioPanel {
    /// All at rest, for an aircraft that tells of `signals`.
    pub(crate) fn told(signals: &[Signal]) -> Self {
        Self(Hands::new(&fitted(), signals))
    }

    /// Those pressed since the step before, by the `values` of the signals at this one.
    pub(crate) fn pressed(&mut self, values: &[Option<f64>]) -> Vec<AudioKey> {
        let hands = self.0.since_last(values).into_iter();
        let pressed = hands.filter(|hand| hand.movement == Movement::Press);
        let is_for = |control: Control| {
            let mut keys = LINES.iter().filter(|(_, way, ..)| *way == Press);
            keys.find(|(own, ..)| *own == control)?.3
        };
        pressed.filter_map(|hand| is_for(hand.control)).collect()
    }
}
