//! The keys and knobs of an audio panel beside the display. They are wired past its glass: what a
//! hand does there is done whatever window is open.
//!
//! What they select is what the display has selected too, since there is but one panel for both.
//! How each key works follows the guide of the panel, 190-01134-12, "Controls".

use avionics_simulate::{Fitted, Hands};
use cockpit_link::Way::{Press, Turn};
use cockpit_link::{Control, Key as Part, Movement, Place, Ring, TwoRings, Way};
use sim_avionics_bay::{PanelControl, Signal};
use sim3x_avionics::command::{RadioCommand, TunerId};
use sim3x_avionics::suite::radios::{AudioKey, AudioKnob, Seat};

/// What an aircraft calls the audio panel.
pub(super) const AUDIO_PANEL: &str = "audio_panel";

/// One of them: which it is, how it is moved, what a person calls it and, of a key, which one it is.
pub(super) type Line = (Control, Way, &'static str, Option<AudioKey>);

const fn key(part: Part, label: &'static str, key: AudioKey) -> Line {
    (Control::Key(part), Press, label, Some(key))
}

const fn ring(ring: Ring, way: Way, label: &'static str) -> Line {
    (Control::Knob(TwoRings::Audio, ring), way, label, None)
}

pub(super) const LINES: [Line; 20] = [
    ring(Ring::Large, Turn, "Audio knob, outer"),
    ring(Ring::Small, Turn, "Audio knob, inner"),
    ring(Ring::Small, Press, "Audio knob, push"),
    key(
        Part::MicCom1,
        "COM 1 microphone key",
        AudioKey::Microphone(0),
    ),
    key(
        Part::MicCom2,
        "COM 2 microphone key",
        AudioKey::Microphone(1),
    ),
    key(
        Part::HearCom1,
        "COM 1 key",
        AudioKey::Radio(TunerId::Com(0)),
    ),
    key(
        Part::HearCom2,
        "COM 2 key",
        AudioKey::Radio(TunerId::Com(1)),
    ),
    key(
        Part::HearNav1,
        "NAV 1 key",
        AudioKey::Radio(TunerId::Nav(0)),
    ),
    key(
        Part::HearNav2,
        "NAV 2 key",
        AudioKey::Radio(TunerId::Nav(1)),
    ),
    key(Part::HearAuxiliary, "Auxiliary key", AudioKey::Auxiliary),
    key(Part::Marker, "Marker key", AudioKey::Marker),
    key(Part::Speaker, "Speaker key", AudioKey::Speaker),
    key(
        Part::IntercomPilot,
        "Pilot intercom key",
        AudioKey::Intercom(Seat::Pilot),
    ),
    key(
        Part::IntercomCopilot,
        "Copilot intercom key",
        AudioKey::Intercom(Seat::Copilot),
    ),
    key(
        Part::IntercomPassengers,
        "Passenger intercom key",
        AudioKey::Intercom(Seat::Passengers),
    ),
    key(Part::Telephone, "Telephone key", AudioKey::Telephone),
    key(Part::Music1, "Music 1 key", AudioKey::Music(0)),
    key(Part::Music2, "Music 2 key", AudioKey::Music(1)),
    key(Part::Play, "Play key", AudioKey::Play),
    key(Part::Squelch, "Squelch key", AudioKey::Squelch),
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

    /// What was done with them since the step before, by the `values` of the signals at this one.
    pub(crate) fn moved(&mut self, values: &[Option<f64>]) -> Vec<RadioCommand> {
        let hands = self.0.since_last(values).into_iter();
        let moved = hands.filter_map(|hand| match (hand.control, hand.movement) {
            (Control::Knob(TwoRings::Audio, ring), movement) => {
                let knob = match (ring, movement) {
                    (Ring::Large, Movement::Turn(clicks)) => AudioKnob::Outer(clicks),
                    (Ring::Small, Movement::Turn(clicks)) => AudioKnob::Inner(clicks),
                    (Ring::Small, Movement::Press) => AudioKnob::Press,
                    _ => return None,
                };
                Some(RadioCommand::Knob(knob))
            }
            (control, movement) => {
                let key = LINES.iter().find(|line| line.0 == control)?.3?;
                Some(RadioCommand::Key(key, movement == Movement::Press))
            }
        });
        moved.collect()
    }
}
