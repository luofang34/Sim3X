//! Who is together on the intercom, and who of them hears the radios.

use super::mix::Seat;
use super::panel::{AudioPanel, Isolation};
use crate::aircraft::AudioPanelKind;

/// How the crew has divided the places.
#[derive(Debug, Clone, Copy)]
pub(super) enum Intercom {
    /// At the display it has kept somebody off what everybody shares.
    Isolates(Isolation),
    /// The pilot, the copilot and the passengers are on it or not, each by a key on the panel.
    Keys {
        /// Whose keys are lit.
        on: [bool; 3],
        /// The copilot goes by the key of the passengers.
        copilot_is_passenger: bool,
    },
}

impl Intercom {
    /// As it is set on `panel`, which is worked as `kind` says.
    pub(super) const fn of(panel: &AudioPanel, kind: AudioPanelKind) -> Self {
        match kind {
            AudioPanelKind::OwnKeys => Self::Keys {
                on: panel.on_intercom,
                copilot_is_passenger: panel.copilot_is_passenger,
            },
            AudioPanelKind::Remote | AudioPanelKind::None => Self::Isolates(panel.isolation),
        }
    }

    /// The place that `seat` counts as (190-01134-12, "Copilot Configured as Crew or Passenger").
    pub(super) const fn place(self, seat: Seat) -> Seat {
        match (self, seat) {
            (
                Self::Keys {
                    copilot_is_passenger: true,
                    ..
                },
                Seat::Copilot,
            ) => Seat::Passengers,
            _ => seat,
        }
    }

    /// Whether `seat` hears what is selected for everybody. With keys the pilot always does, and
    /// the others while they are on the intercom (190-01134-12, "Intercom Modes").
    pub(super) const fn has_radios(self, seat: Seat) -> bool {
        match (self, seat) {
            (_, Seat::Pilot) => true,
            (Self::Keys { on, .. }, _) => is_on(on, self.place(seat)),
            (Self::Isolates(who), Seat::Copilot) => !matches!(who, Isolation::Pilot),
            (Self::Isolates(who), Seat::Passengers) => matches!(who, Isolation::None),
        }
    }

    /// The communication radios that the passengers hear. In a split those who share by the keys of
    /// `panel` hear both, as all that is selected (190-02177-03, section 4.5, "Intercom": the
    /// guide of a sister unit, as that of the panel says nothing of them there).
    pub(super) const fn radios_behind(self, panel: &AudioPanel) -> [bool; 2] {
        match self {
            Self::Keys {
                on: [_, _, true], ..
            } => panel.com_selected(),
            Self::Isolates(Isolation::None) if !panel.split => panel.com_heard,
            Self::Keys { .. } | Self::Isolates(_) => [false; 2],
        }
    }

    /// Whether `listener` hears `speaking`. Nobody in front hears themselves, and the passengers
    /// always hear each other.
    pub(super) const fn connects(self, listener: Seat, speaking: Seat) -> bool {
        use Seat::{Copilot, Passengers, Pilot};
        if matches!((listener, speaking), (Pilot, Pilot) | (Copilot, Copilot)) {
            return false;
        }
        match (self.place(listener), self.place(speaking)) {
            (Passengers, Passengers) => true,
            (listener, speaking) => match self {
                Self::Keys { on, .. } => is_on(on, listener) && is_on(on, speaking),
                Self::Isolates(Isolation::None) => true,
                Self::Isolates(Isolation::Pilot) => {
                    !matches!(listener, Pilot) && !matches!(speaking, Pilot)
                }
                Self::Isolates(Isolation::Crew) => {
                    !matches!(listener, Passengers) && !matches!(speaking, Passengers)
                }
            },
        }
    }
}

/// Whether `seat` is one of those that are `on` it.
pub(super) const fn is_on(on: [bool; 3], seat: Seat) -> bool {
    let [pilot, copilot, passengers] = on;
    match seat {
        Seat::Pilot => pilot,
        Seat::Copilot => copilot,
        Seat::Passengers => passengers,
    }
}
